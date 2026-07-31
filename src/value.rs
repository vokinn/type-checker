use crate::syntax::{Index, Level, TermRef, UniverseLevel};
use std::rc::Rc;

pub type ValueRef = Rc<Value>;
pub type NeutralRef = Rc<Neutral>;

#[derive(Clone, Debug, Default)]
pub struct Environment {
    values: Vec<ValueRef>,
}

#[derive(Clone, Debug)]
pub struct Closure {
    pub(crate) environment: Environment,
    pub(crate) body: TermRef,
}

impl Closure {
    pub fn new(environment: Environment, body: TermRef) -> Self {
        Self { environment, body }
    }
}

#[derive(Clone, Debug)]
pub enum Neutral {
    Variable(Level),

    Application {
        function: NeutralRef,
        argument: ValueRef,
    },
}

#[derive(Clone, Debug)]
pub enum Value {
    Universe(UniverseLevel),
    Pi { domain: ValueRef, codomain: Closure },
    Lambda(Closure),
    Neutral(NeutralRef),
}

impl Environment {
    pub fn depth(&self) -> usize {
        self.values.len()
    }

    pub fn lookup(&self, index: Index) -> Option<ValueRef> {
        let position = self.values.len().checked_sub(index.0)?.checked_sub(1)?;
        self.values.get(position).cloned()
    }

    pub fn push(&mut self, value: ValueRef) {
        self.values.push(value);
    }
}
