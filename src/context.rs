use std::rc::Rc;

use crate::{
    syntax::{Index, Level},
    value::{Environment, Neutral, Value, ValueRef},
};

#[derive(Clone, Debug, Default)]
pub struct Context {
    environment: Environment,
    types: Vec<ValueRef>,
}

impl Context {
    pub fn depth(&self) -> usize {
        self.types.len()
    }

    pub fn environment(&self) -> &Environment {
        &self.environment
    }

    pub fn lookup_type(&self, index: Index) -> Option<ValueRef> {
        let position = self.depth().checked_sub(index.0)?.checked_sub(1)?;
        self.types.get(position).cloned()
    }

    pub fn extend(&self, ty: ValueRef) -> (Self, ValueRef) {
        let new_neutral = Rc::new(Value::Neutral(Rc::new(Neutral::Variable(Level(
            self.depth(),
        )))));

        let mut new_context = self.clone();
        new_context.environment.push(new_neutral.clone());
        new_context.types.push(ty);

        (new_context, new_neutral)
    }
}
