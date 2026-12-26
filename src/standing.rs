//! Experimental standing demands for ordinary named thunks.
//!
//! Use one group per editor batch domain. Registration and value reads force
//! immediately. A group retains each registration until explicit release or
//! group destruction, even if the caller drops its handle. Discard the session
//! after an engine panic. No rollback or retry is provided.

pub mod region;

use crate::{force, with, Data, Thunk};
use std::rc::Rc;

/// A standing registration, distinct even for duplicate roots.
pub struct Observer<T> {
    key: Rc<()>,
    root: Thunk<T>,
}

struct Entry {
    key: Rc<()>,
    demand: Box<dyn Fn()>,
}

/// Editor operations are scoped to a single engine session.
pub struct Group {
    session: Rc<()>,
    entries: Vec<Entry>,
}

/// Recoverable errors checked before any demand runs.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// Called from a thunk or outside the group's original editor session.
    OutsideEditor,
    /// No live registration for this handle in this group.
    Inactive,
}

fn editor() -> Result<Rc<()>, Error> {
    with(|e| {
        if e.stack.is_empty() {
            Ok(e.session.clone())
        } else {
            Err(Error::OutsideEditor)
        }
    })
}

impl Group {
    /// Open an empty group in the current editor.
    pub fn new() -> Result<Self, Error> {
        Ok(Self { session: editor()?, entries: Vec::new() })
    }

    fn check(&self) -> Result<(), Error> {
        if Rc::ptr_eq(&self.session, &editor()?) {
            Ok(())
        } else {
            Err(Error::OutsideEditor)
        }
    }

    /// Force now, then register the demand at the end of the group.
    pub fn observe<T: Data>(&mut self, root: &Thunk<T>) -> Result<Observer<T>, Error> {
        self.check()?;
        force(root);
        let key = Rc::new(());
        let t = root.clone();
        self.entries.push(Entry {
            key: key.clone(),
            demand: Box::new(move || {
                force(&t);
            }),
        });
        Ok(Observer { key, root: root.clone() })
    }

    /// Force every live registration in insertion order.
    pub fn stabilize(&self) -> Result<(), Error> {
        self.check()?;
        for entry in &self.entries {
            (entry.demand)();
        }
        Ok(())
    }

    /// Read the current value, including before stabilization.
    pub fn value<T: Data>(&self, handle: &Observer<T>) -> Result<T, Error> {
        self.check()?;
        if !self.entries.iter().any(|e| Rc::ptr_eq(&e.key, &handle.key)) {
            return Err(Error::Inactive);
        }
        Ok(force(&handle.root))
    }

    /// Remove only this registration. Missing registrations are harmless.
    pub fn release<T>(&mut self, handle: &Observer<T>) -> Result<(), Error> {
        self.check()?;
        self.entries.retain(|e| !Rc::ptr_eq(&e.key, &handle.key));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{reset, scratch, thunk, Symbol};

    #[test]
    fn editor_lifetime_and_duplicate_roots() {
        reset();
        let a = thunk(Symbol::text("a"), |n: &u64| *n, 3);
        let b = thunk(Symbol::text("b"), |_: &()| Group::new().is_err(), ());
        let mut g = Group::new().unwrap();
        let h = Group::new().unwrap();
        let first = g.observe(&a).unwrap();
        let second = g.observe(&a).unwrap();
        let inside = g.observe(&b).unwrap();
        assert!(g.value(&inside).unwrap());
        assert_eq!(h.value(&first), Err(Error::Inactive));
        g.release(&first).unwrap();
        g.release(&first).unwrap();
        assert_eq!(g.value(&first), Err(Error::Inactive));
        scratch(|| assert_eq!(g.stabilize(), Err(Error::OutsideEditor)));
        assert_eq!(g.value(&second), Ok(3));
        reset();
        assert_eq!(g.release(&second), Err(Error::OutsideEditor));
        assert_eq!(g.value(&second), Err(Error::OutsideEditor));
        assert_eq!(g.stabilize(), Err(Error::OutsideEditor));
    }
}
