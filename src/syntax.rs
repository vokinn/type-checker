use std::rc::Rc;

#[derive(Copy, Clone, Debug, Hash, Eq, PartialEq)]
pub struct Index(pub usize);

#[derive(Copy, Clone, Debug, Hash, Eq, PartialEq)]
pub struct Level(pub usize);

#[derive(Copy, Clone, Debug, Hash, Eq, PartialEq)]
pub struct UniverseLevel(pub u32);

impl Index {
    pub fn from_level(depth: usize, level: Level) -> Option<Self> {
        let index = depth.checked_sub(level.0)?.checked_sub(1)?;
        Some(Self(index))
    }
}

pub type TermRef = Rc<Term>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Term {
    Var(Index),
    Universe(UniverseLevel),

    Pi {
        domain: TermRef,
        codomain: TermRef,
    },

    Lambda {
        body: TermRef,
    },

    Application {
        function: TermRef,
        argument: TermRef,
    },

    Annotation {
        term: TermRef,
        ty: TermRef,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_to_index() {
        assert_eq!(Index::from_level(2, Level(1)), Some(Index(0)));
        assert_eq!(Index::from_level(2, Level(0)), Some(Index(1)));
        assert_eq!(Index::from_level(2, Level(2)), None);
    }
}
