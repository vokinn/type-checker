use std::rc::Rc;

use crate::{
    syntax::{Index, Term},
    value::{Closure, Environment, Neutral, Value, ValueRef},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EvalError {
    UnboundVariable {
        index: Index,
        environment_depth: usize,
    },

    AppliedNonFunction,
}

pub fn apply(function: &ValueRef, argument: ValueRef) -> Result<ValueRef, EvalError> {
    match function.as_ref() {
        Value::Lambda(closure) => instantiate(closure, argument),

        Value::Neutral(neutral_func) => {
            Ok(Rc::new(Value::Neutral(Rc::new(Neutral::Application {
                function: neutral_func.clone(),
                argument,
            }))))
        }

        _ => Err(EvalError::AppliedNonFunction),
    }
}

pub fn eval(term: &Term, environment: &Environment) -> Result<ValueRef, EvalError> {
    match term {
        Term::Var(index) => environment
            .lookup(*index)
            .ok_or(EvalError::UnboundVariable {
                index: *index,
                environment_depth: environment.depth(),
            }),

        Term::Universe(level) => Ok(Rc::new(Value::Universe(*level))),

        Term::Lambda { body } => Ok(Rc::new(Value::Lambda(Closure::new(
            environment.clone(),
            body.clone(),
        )))),

        Term::Pi { domain, codomain } => Ok(Rc::new(Value::Pi {
            domain: eval(domain, environment)?,
            codomain: Closure::new(environment.clone(), codomain.clone()),
        })),

        Term::Application { function, argument } => {
            let func_value = eval(function, environment)?;
            let arg_value = eval(argument, environment)?;
            apply(&func_value, arg_value)
        }

        Term::Annotation { term, ty: _ } => eval(term, environment),
    }
}

pub fn instantiate(closure: &Closure, argument: ValueRef) -> Result<ValueRef, EvalError> {
    let mut extended_env = closure.environment.clone();
    extended_env.push(argument);
    eval(&closure.body, &extended_env)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::{Level, UniverseLevel};

    #[test]
    fn universe_eval() {
        let env = Environment::default();
        let term = Term::Universe(UniverseLevel(0));
        let value = eval(&term, &env).unwrap();

        assert!(matches!(*value, Value::Universe(UniverseLevel(0))));
    }

    #[test]
    fn identity_reduction() {
        // (\x. x) Type0
        let env = Environment::default();
        let id_lambda = Term::Lambda {
            body: Rc::new(Term::Var(Index(0))),
        };

        let func_app = Term::Application {
            function: Rc::new(id_lambda),
            argument: Rc::new(Term::Universe(UniverseLevel(0))),
        };

        let result = eval(&func_app, &env).unwrap();
        assert!(matches!(*result, Value::Universe(UniverseLevel(0))))
    }

    #[test]
    fn closure_capture() {
        // ((\x. \y. x) Type0) Type1 => Type0
        let env = Environment::default();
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

        let result = eval(&app2, &env).unwrap();
        assert!(matches!(*result, Value::Universe(UniverseLevel(0))));
    }

    #[test]
    fn nearest_binder() {
        // ((\x. \y. y) Type0) Type1 => Type1
        let env = Environment::default();
        let lambda = Term::Lambda {
            body: Rc::new(Term::Lambda {
                body: Rc::new(Term::Var(Index(0))),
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

        let result = eval(&app2, &env).unwrap();
        assert!(matches!(*result, Value::Universe(UniverseLevel(1))));
    }

    #[test]
    fn annotation_erasure() {
        // (Type0 : Type1) => Type0
        let env = Environment::default();
        let annotation = Term::Annotation {
            term: Rc::new(Term::Universe(UniverseLevel(0))),
            ty: Rc::new(Term::Universe(UniverseLevel(1))),
        };

        let result = eval(&annotation, &env).unwrap();
        assert!(matches!(*result, Value::Universe(UniverseLevel(0))));
    }

    #[test]
    fn unbound_variable() {
        let env = Environment::default();
        let term = Term::Var(Index(0));

        assert!(matches!(
            eval(&term, &env),
            Err(EvalError::UnboundVariable {
                index: Index(0),
                environment_depth: 0
            })
        ));
    }

    #[test]
    fn applied_non_function() {
        // Type0 Type1 => Error
        let env = Environment::default();
        let application = Term::Application {
            function: Rc::new(Term::Universe(UniverseLevel(0))),
            argument: Rc::new(Term::Universe(UniverseLevel(1))),
        };

        assert!(matches!(
            eval(&application, &env),
            Err(EvalError::AppliedNonFunction)
        ));
    }

    #[test]
    fn neutral_application() {
        // Var(0) Type0 where Var(0) = Neutral(Variable(Level(0)))
        let mut env = Environment::default();
        let neutral_var = Rc::new(Value::Neutral(Rc::new(Neutral::Variable(Level(0)))));
        env.push(neutral_var);

        let app = Term::Application {
            function: Rc::new(Term::Var(Index(0))),
            argument: Rc::new(Term::Universe(UniverseLevel(0))),
        };

        let res = eval(&app, &env).unwrap();
        if let Value::Neutral(neu) = res.as_ref() {
            assert!(matches!(neu.as_ref(), Neutral::Application { .. }));
        } else {
            panic!("Expected neutral application");
        }
    }
}
