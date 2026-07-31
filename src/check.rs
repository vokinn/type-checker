use std::rc::Rc;

use crate::{
    context::Context,
    eval::{EvalError, eval, instantiate},
    nbe::{NbeError, quote},
    syntax::{Index, Term, TermRef, UniverseLevel},
    value::{Value, ValueRef},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypeError {
    UnknownVariable { index: Index, context_depth: usize },
    CannotInferLambda,
    ExpectedUniverse { actual: TermRef },
    ExpectedFunction { actual: TermRef },
    TypeMismatch { expected: TermRef, actual: TermRef },
    UniverseOverflow(UniverseLevel),
    Evaluation(EvalError),
    Normalization(NbeError),
}

impl From<EvalError> for TypeError {
    fn from(err: EvalError) -> Self {
        Self::Evaluation(err)
    }
}

impl From<NbeError> for TypeError {
    fn from(err: NbeError) -> Self {
        Self::Normalization(err)
    }
}

fn convertible(context: &Context, left: &ValueRef, right: &ValueRef) -> Result<bool, TypeError> {
    let left = quote(context.depth(), left)?;
    let right = quote(context.depth(), right)?;

    Ok(left == right)
}

fn infer_universe(context: &Context, term: &Term) -> Result<UniverseLevel, TypeError> {
    let term_type = infer(context, term)?;

    match term_type.as_ref() {
        Value::Universe(level) => Ok(*level),

        _ => Err(TypeError::ExpectedUniverse {
            actual: quote(context.depth(), &term_type)?,
        }),
    }
}

pub fn infer(context: &Context, term: &Term) -> Result<ValueRef, TypeError> {
    match term {
        Term::Var(index) => context
            .lookup_type(*index)
            .ok_or(TypeError::UnknownVariable {
                index: *index,
                context_depth: context.depth(),
            }),

        Term::Universe(level) => {
            let next_level = level
                .0
                .checked_add(1)
                .ok_or(TypeError::UniverseOverflow(*level))?;

            Ok(Rc::new(Value::Universe(UniverseLevel(next_level))))
        }

        Term::Pi { domain, codomain } => {
            let domain_level = infer_universe(context, domain)?;
            let domain_value = eval(domain, context.environment())?;

            let (extended_context, _) = context.extend(domain_value);
            let codomain_level = infer_universe(&extended_context, codomain)?;

            let max_level = UniverseLevel(domain_level.0.max(codomain_level.0));
            Ok(Rc::new(Value::Universe(max_level)))
        }

        Term::Lambda { body: _ } => Err(TypeError::CannotInferLambda),

        Term::Application { function, argument } => {
            let func_type = infer(context, function)?;
            match func_type.as_ref() {
                Value::Pi { domain, codomain } => {
                    check(context, argument, domain)?;

                    let arg_value = eval(argument, context.environment())?;
                    let result_type = instantiate(codomain, arg_value)?;

                    Ok(result_type)
                }

                _ => Err(TypeError::ExpectedFunction {
                    actual: quote(context.depth(), &func_type)?,
                }),
            }
        }

        Term::Annotation { term, ty } => {
            infer_universe(context, ty)?;
            let type_value = eval(ty, context.environment())?;

            check(context, term, &type_value)?;
            Ok(type_value)
        }
    }
}

pub fn check(context: &Context, term: &Term, expected: &ValueRef) -> Result<(), TypeError> {
    match (term, expected.as_ref()) {
        (Term::Lambda { body }, Value::Pi { domain, codomain }) => {
            let (extended_context, new_var) = context.extend(domain.clone());
            let target_codomain = instantiate(codomain, new_var)?;
            check(&extended_context, body, &target_codomain)
        }

        (Term::Lambda { .. }, _) => Err(TypeError::ExpectedFunction {
            actual: quote(context.depth(), expected)?,
        }),

        _ => {
            let inferred = infer(context, term)?;
            if !convertible(context, expected, &inferred)? {
                return Err(TypeError::TypeMismatch {
                    expected: quote(context.depth(), expected)?,
                    actual: quote(context.depth(), &inferred)?,
                });
            }

            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn universe_inference() {
        let context = Context::default();

        let type0 = Term::Universe(UniverseLevel(0));
        let type1_val = infer(&context, &type0).unwrap();
        assert!(matches!(*type1_val, Value::Universe(UniverseLevel(1))));

        let type1 = Term::Universe(UniverseLevel(1));
        let type2_val = infer(&context, &type1).unwrap();
        assert!(matches!(*type2_val, Value::Universe(UniverseLevel(2))));
    }

    #[test]
    fn pi_universe() {
        let context = Context::default();

        let pi_term = Term::Pi {
            domain: Rc::new(Term::Universe(UniverseLevel(0))),
            codomain: Rc::new(Term::Var(Index(0))),
        };

        let inferred = infer(&context, &pi_term).unwrap();
        assert!(matches!(*inferred, Value::Universe(UniverseLevel(1))));
    }

    #[test]
    fn lambda_cannot_infer() {
        let context = Context::default();
        let lambda = Term::Lambda {
            body: Rc::new(Term::Var(Index(0))),
        };

        assert!(matches!(
            infer(&context, &lambda),
            Err(TypeError::CannotInferLambda)
        ));
    }

    #[test]
    fn lambda_can_check() {
        let context = Context::default();

        let lambda = Term::Lambda {
            body: Rc::new(Term::Var(Index(0))),
        };

        let pi_term = Term::Pi {
            domain: Rc::new(Term::Universe(UniverseLevel(0))),
            codomain: Rc::new(Term::Universe(UniverseLevel(0))),
        };

        let expected_pi = eval(&pi_term, &context.environment()).unwrap();
        assert!(check(&context, &lambda, &expected_pi).is_ok());
    }

    #[test]
    fn annotation() {
        let context = Context::default();

        let annotation = Term::Annotation {
            term: Rc::new(Term::Lambda {
                body: Rc::new(Term::Var(Index(0))),
            }),

            ty: Rc::new(Term::Pi {
                domain: Rc::new(Term::Universe(UniverseLevel(0))),
                codomain: Rc::new(Term::Universe(UniverseLevel(0))),
            }),
        };

        let inferred = infer(&context, &annotation).unwrap();
        let quoted = quote(context.depth(), &inferred).unwrap();

        let expected_pi = Term::Pi {
            domain: Rc::new(Term::Universe(UniverseLevel(0))),
            codomain: Rc::new(Term::Universe(UniverseLevel(0))),
        };

        assert_eq!(*quoted, expected_pi);
    }

    #[test]
    fn incorrect_annotation() {
        let context = Context::default();

        let annotation = Term::Annotation {
            term: Rc::new(Term::Universe(UniverseLevel(0))),
            ty: Rc::new(Term::Universe(UniverseLevel(0))),
        };

        assert!(
            (matches!(
                infer(&context, &annotation),
                Err(TypeError::TypeMismatch {
                    expected,
                    actual,
                }) if *expected == Term::Universe(UniverseLevel(0))
                    && *actual == Term::Universe(UniverseLevel(1))
            ))
        );
    }

    #[test]
    fn unknown_variable() {
        let context = Context::default();
        let variable = Term::Var(Index(0));

        assert!(matches!(
            infer(&context, &variable),
            Err(TypeError::UnknownVariable {
                index: Index(0),
                context_depth: 0,
            })
        ));
    }

    #[test]
    fn applying_non_function() {
        let context = Context::default();

        let application = Term::Application {
            function: Rc::new(Term::Universe(UniverseLevel(0))),
            argument: Rc::new(Term::Universe(UniverseLevel(1))),
        };

        assert!(matches!(
            infer(&context, &application),
            Err(TypeError::ExpectedFunction { actual })
                if *actual == Term::Universe(UniverseLevel(1))
        ));
    }

    #[test]
    fn dependent_application() {
        let context = Context::default();

        let type0_val = Rc::new(Value::Universe(UniverseLevel(0)));
        let (context, a_var) = context.extend(type0_val); // A is Level(0)

        let (context, _) = context.extend(a_var);

        let pi_type_term = Term::Pi {
            domain: Rc::new(Term::Var(Index(1))),
            codomain: Rc::new(Term::Var(Index(2))),
        };

        let pi_type_val = eval(&pi_type_term, &context.environment()).unwrap();
        let (context, _) = context.extend(pi_type_val);

        let f_x_app = Term::Application {
            function: Rc::new(Term::Var(Index(0))),
            argument: Rc::new(Term::Var(Index(1))),
        };

        let inferred_type = infer(&context, &f_x_app).unwrap();
        let quoted_type = quote(context.depth(), &inferred_type).unwrap();
        assert_eq!(*quoted_type, Term::Var(Index(2)));
    }

    #[test]
    fn conversion_through_computation() {
        let context = Context::default();

        let type0 = Rc::new(Value::Universe(UniverseLevel(0)));

        let redex = Term::Application {
            function: Rc::new(Term::Lambda {
                body: Rc::new(Term::Var(Index(0))),
            }),
            argument: Rc::new(Term::Universe(UniverseLevel(0))),
        };

        let redex_val = eval(&redex, &context.environment()).unwrap();
        assert!(convertible(&context, &type0, &redex_val).unwrap());
    }
}
