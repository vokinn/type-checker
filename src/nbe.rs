use std::rc::Rc;

use crate::{
    eval::{EvalError, eval, instantiate},
    syntax::{Index, Level, Term, TermRef},
    value::{Environment, Neutral, NeutralRef, Value, ValueRef},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NbeError {
    Evaluation(EvalError),
    EscapedVariable { level: Level, depth: usize },
}

impl From<EvalError> for NbeError {
    fn from(error: EvalError) -> Self {
        Self::Evaluation(error)
    }
}

pub fn quote_neutral(depth: usize, neutral: &NeutralRef) -> Result<TermRef, NbeError> {
    match neutral.as_ref() {
        Neutral::Variable(level) => {
            let index = Index::from_level(depth, *level).ok_or(NbeError::EscapedVariable {
                level: *level,
                depth,
            })?;

            Ok(Rc::new(Term::Var(index)))
        }

        Neutral::Application { function, argument } => Ok(Rc::new(Term::Application {
            function: quote_neutral(depth, function)?,
            argument: quote(depth, argument)?,
        })),
    }
}

pub fn quote(depth: usize, value: &ValueRef) -> Result<TermRef, NbeError> {
    match value.as_ref() {
        Value::Universe(level) => Ok(Rc::new(Term::Universe(*level))),
        Value::Neutral(neutral) => quote_neutral(depth, &neutral),

        Value::Lambda(closure) => {
            let new_neutral = Rc::new(Value::Neutral(Rc::new(Neutral::Variable(Level(depth)))));
            let body_value = instantiate(closure, new_neutral)?;
            let body_term = quote(depth + 1, &body_value)?;

            Ok(Rc::new(Term::Lambda { body: body_term }))
        }

        Value::Pi { domain, codomain } => {
            let domain_term = quote(depth, domain)?;
            let new_neutral = Rc::new(Value::Neutral(Rc::new(Neutral::Variable(Level(depth)))));

            let codomain_value = instantiate(codomain, new_neutral)?;
            let codomain_term = quote(depth + 1, &codomain_value)?;

            Ok(Rc::new(Term::Pi {
                domain: domain_term,
                codomain: codomain_term,
            }))
        }
    }
}

pub fn normalize(term: &Term) -> Result<TermRef, NbeError> {
    // only closed terms for now
    let value = eval(term, &Environment::default())?;
    quote(0, &value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::UniverseLevel;

    #[test]
    fn universe() {
        let term = Term::Universe(UniverseLevel(0));
        let normalized = normalize(&term).unwrap();
        assert_eq!(*normalized, Term::Universe(UniverseLevel(0)));
    }

    #[test]
    fn beta_reduction() {
        // (\x. x) Type0
        let id_lambda = Term::Lambda {
            body: Rc::new(Term::Var(Index(0))),
        };

        let app = Term::Application {
            function: Rc::new(id_lambda),
            argument: Rc::new(Term::Universe(UniverseLevel(0))),
        };

        let normalized = normalize(&app).unwrap();
        assert_eq!(*normalized, Term::Universe(UniverseLevel(0)));
    }

    #[test]
    fn normalization_underneath_lambda() {
        // \x. ((\y. y) x)
        let inner_lambda = Term::Lambda {
            body: Rc::new(Term::Var(Index(0))),
        };
        let inner_app = Term::Application {
            function: Rc::new(inner_lambda),
            argument: Rc::new(Term::Var(Index(0))),
        };
        let outer_lambda = Term::Lambda {
            body: Rc::new(inner_app),
        };

        let normalized = normalize(&outer_lambda).unwrap();
        let expected = Term::Lambda {
            body: Rc::new(Term::Var(Index(0))),
        };

        assert_eq!(*normalized, expected);
    }

    #[test]
    fn closure_capture() {
        // ((\x. \y. x) Type0) Type1 => Type0
        let lambda = Term::Lambda {
            body: Rc::new(Term::Lambda {
                body: Rc::new(Term::Var(Index(1))),
            }),
        };
        let app1 = Term::Application {
            function: Rc::new(lambda),
            argument: Rc::new(Term::Universe(UniverseLevel(0))),
        };
        let app2 = Term::Application {
            function: Rc::new(app1),
            argument: Rc::new(Term::Universe(UniverseLevel(1))),
        };

        let normalized = normalize(&app2).unwrap();
        assert_eq!(*normalized, Term::Universe(UniverseLevel(0)));
    }

    #[test]
    fn partial_application() {
        // (\x. \y. x) Type0 => \y. Type0
        let lambda = Term::Lambda {
            body: Rc::new(Term::Lambda {
                body: Rc::new(Term::Var(Index(1))),
            }),
        };
        let app = Term::Application {
            function: Rc::new(lambda),
            argument: Rc::new(Term::Universe(UniverseLevel(0))),
        };

        let normalized = normalize(&app).unwrap();
        let expected = Term::Lambda {
            body: Rc::new(Term::Universe(UniverseLevel(0))),
        };

        assert_eq!(*normalized, expected);
    }

    #[test]
    fn pi_round_trip() {
        // (A : Type0) -> A => Pi { domain: Universe(0), codomain: Var(0) }
        let pi_term = Term::Pi {
            domain: Rc::new(Term::Universe(UniverseLevel(0))),
            codomain: Rc::new(Term::Var(Index(0))),
        };

        let normalized = normalize(&pi_term).unwrap();
        assert_eq!(*normalized, pi_term);
    }

    #[test]
    fn annotation_removal() {
        // (Type0 : Type1) => Type0
        let annotation = Term::Annotation {
            term: Rc::new(Term::Universe(UniverseLevel(0))),
            ty: Rc::new(Term::Universe(UniverseLevel(1))),
        };

        let normalized = normalize(&annotation).unwrap();
        assert_eq!(*normalized, Term::Universe(UniverseLevel(0)));
    }

    #[test]
    fn neutral_quotation() {
        let neutral_var = Rc::new(Neutral::Variable(Level(0)));
        let quoted = quote_neutral(1, &neutral_var).unwrap();
        assert_eq!(*quoted, Term::Var(Index(0)));

        let err = quote_neutral(0, &neutral_var);
        assert_eq!(
            err,
            Err(NbeError::EscapedVariable {
                level: Level(0),
                depth: 0,
            })
        );
    }

    #[test]
    fn idempotence() {
        let terms = vec![
            Term::Universe(UniverseLevel(0)),
            // (\x. x) Type0
            Term::Application {
                function: Rc::new(Term::Lambda {
                    body: Rc::new(Term::Var(Index(0))),
                }),
                argument: Rc::new(Term::Universe(UniverseLevel(0))),
            },
            // \x. ((\y. y) x)
            Term::Lambda {
                body: Rc::new(Term::Application {
                    function: Rc::new(Term::Lambda {
                        body: Rc::new(Term::Var(Index(0))),
                    }),
                    argument: Rc::new(Term::Var(Index(0))),
                }),
            },
            // (A : Type0) -> A
            Term::Pi {
                domain: Rc::new(Term::Universe(UniverseLevel(0))),
                codomain: Rc::new(Term::Var(Index(0))),
            },
        ];

        for t in terms {
            let norm1 = normalize(&t).unwrap();
            let norm2 = normalize(&norm1).unwrap();
            assert_eq!(norm1, norm2, "idempotence failed for {:?}", t);
        }
    }
}
