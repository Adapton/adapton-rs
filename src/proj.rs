//! Projections: the part of a value an edge depends on (adapton-ml's `Proj`).
//!
//! A program often reads a cell or forces a thunk only to take one part of what it holds: a field, a tuple component,
//! an element, the value under a key. A projected read, [`get_at`](crate::get_at) or [`force_at`](crate::force_at),
//! records the projection on its edge, with the projected part it saw. When the cell changes, signaling applies the
//! projection to the new value and marks the edge only if that part changed (a more precise eager cutoff); when a
//! repair checks a projected force edge, it compares the projected results. Without a projection an edge depends on the
//! whole value, as before.
//!
//! A projection is data, not a closure, so that the same projection can be written down in each implementation of
//! Adapton and in the standard (Adapton/adapton-consensus): a path of [`Step`]s, applied left to right, each a
//! component by position, an element by index, the value under a key in an association list, or several projections
//! at once.
//!
//! Rust has no reflection over a value's shape, so a type says how its parts are reached by implementing [`Project`].
//! It is implemented here for the primitive types, [`Symbol`], cell and thunk handles (no parts), [`Option`] (`.0`, what
//! `Some` holds), tuples up to four (`.i`), and [`Vec`] (`[i]`, `.i`, and `{k}` on a vector of pairs). A type of one's
//! own implements it by naming its components, as [`hash_trie`](crate::hash_trie)'s nodes do; a type with no parts to
//! project needs only `impl Project for T {}`.
//!
//! What a projection gives is a [`Part`]: the projected value, type-erased, compared by value. `get_at` and `force_at`
//! hand it back at the type asked for. A key's lookup gives an `Option<Part>` (what the first pair with an equal key
//! holds), and several projections at once a `Vec<Part>`, since their types are not known to the vector or tuple
//! projected.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::{Cell, Data, Symbol, Thunk, Val};

/// One step of a projection.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    /// A field, tuple component or variant argument, by position from 0: written `.i`.
    Field(usize),
    /// An element of a vector, by index: written `[i]`.
    Index(usize),
    /// In an association list (a vector of pairs), what the first pair with an equal key holds, as an
    /// `Option<Part>`: written `{k}`.
    Key(Part),
    /// Several projections of the same value, their parts as a `Vec<Part>`: written `(p, q)`.
    Pick(Vec<Proj>),
}

/// A projection: a path of steps, applied left to right. The empty path is the whole value.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Proj(pub Vec<Step>);

impl Proj {
    /// The empty path: the whole value.
    pub fn none() -> Proj {
        Proj(vec![])
    }
    /// Whether this is the empty path.
    pub fn is_none(&self) -> bool {
        self.0.is_empty()
    }
}
/// A component by position.
pub fn field(i: usize) -> Step {
    Step::Field(i)
}
/// An element by index.
pub fn index(i: usize) -> Step {
    Step::Index(i)
}
/// The value under a key, in an association list.
pub fn key<K: Data>(k: K) -> Step {
    Step::Key(Part::new(k))
}
/// Several projections at once.
pub fn pick(ps: Vec<Proj>) -> Step {
    Step::Pick(ps)
}

/// The projection as text, as adapton-ml prints it: `.1`, `[3]`, `{k}`, `(p, q)`, one after another.
impl fmt::Display for Proj {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for s in &self.0 {
            match s {
                Step::Field(i) => write!(f, ".{}", i)?,
                Step::Index(i) => write!(f, "[{}]", i)?,
                Step::Key(k) => write!(f, "{{{:?}}}", k)?,
                Step::Pick(ps) => {
                    write!(f, "(")?;
                    for (j, p) in ps.iter().enumerate() {
                        if j > 0 {
                            write!(f, ", ")?;
                        }
                        write!(f, "{}", p)?;
                    }
                    write!(f, ")")?;
                }
            }
        }
        Ok(())
    }
}

/// A part of a value, type-erased: what a projection gives. Compared, hashed and printed as the value it holds.
#[derive(Clone)]
pub struct Part(pub(crate) Val);

impl Part {
    /// A value as a part.
    pub fn new<T: Data>(v: T) -> Part {
        Part(Rc::new(v))
    }
    /// The value, if it is a `T`.
    pub fn get<T: Data>(&self) -> Option<T> {
        self.0.any().downcast_ref::<T>().cloned()
    }
}
impl PartialEq for Part {
    fn eq(&self, other: &Part) -> bool {
        self.0.eq_dyn(&*other.0)
    }
}
impl Eq for Part {}
impl Hash for Part {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash_dyn(state)
    }
}
impl fmt::Debug for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0.debug())
    }
}

/// How a type's parts are reached by a projection's steps.
///
/// [`project_step`](Project::project_step) takes the first step and the rest of the path: it finds the component the
/// step names and applies the rest to it with [`apply`]. The default has no components: every step gives `None`.
pub trait Project: Data {
    /// The part `step` then `rest` names, or `None` when this value has no such part (a field past the end, a variant
    /// without it).
    fn project_step(&self, step: &Step, rest: &[Step]) -> Option<Part> {
        let _ = (step, rest);
        None
    }
}

/// The part of `v` that `path` names, or `None` when `v` does not have the shape the path expects: then, to a read
/// that recorded the path, the part counts as changed.
pub fn apply<T: Project>(v: &T, path: &[Step]) -> Option<Part> {
    match path {
        [] => Some(match (v as &dyn std::any::Any).downcast_ref::<Part>() {
            Some(p) => p.clone(),
            None => Part::new(v.clone()),
        }),
        [Step::Pick(ps), rest @ ..] => {
            let parts: Option<Vec<Part>> = ps.iter().map(|p| apply(v, &p.0)).collect();
            apply(&parts?, rest)
        }
        [s, rest @ ..] => v.project_step(s, rest),
    }
}

/// [`apply`] to a type-erased value known to be a `T` (the engine keeps this, a function pointer, on a projected edge).
pub(crate) fn apply_val<T: Project>(v: &Val, p: &Proj) -> Option<Val> {
    v.any().downcast_ref::<T>().and_then(|t| apply(t, &p.0)).map(|part| part.0)
}

macro_rules! no_parts {
    ($($t:ty),*) => { $(impl Project for $t {})* };
}
no_parts!(bool, char, u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, String, &'static str, (), Symbol);
impl<T: 'static> Project for Cell<T> {}
impl<T: 'static> Project for Thunk<T> {}
impl Project for Part {}

/// `.0`: what `Some` holds (`None` has no part).
impl<T: Project> Project for Option<T> {
    fn project_step(&self, step: &Step, rest: &[Step]) -> Option<Part> {
        match (step, self) {
            (Step::Field(0), Some(x)) => apply(x, rest),
            _ => None,
        }
    }
}

macro_rules! tuple_parts {
    ($($i:tt $t:ident),*) => {
        /// `.i`: the component at position `i`.
        impl<$($t: Project),*> Project for ($($t,)*) {
            fn project_step(&self, step: &Step, rest: &[Step]) -> Option<Part> {
                match step {
                    $(Step::Field($i) => apply(&self.$i, rest),)*
                    _ => None,
                }
            }
        }
    };
}
tuple_parts!(0 A, 1 B);
tuple_parts!(0 A, 1 B, 2 C);
tuple_parts!(0 A, 1 B, 2 C, 3 D);

/// `[i]` and `.i`: the element at `i`; `{k}`: in a vector of pairs, what the first pair whose component `.0` equals `k`
/// holds at `.1`, as an `Option<Part>`.
impl<T: Project> Project for Vec<T> {
    fn project_step(&self, step: &Step, rest: &[Step]) -> Option<Part> {
        match step {
            Step::Field(i) | Step::Index(i) => apply(self.get(*i)?, rest),
            Step::Key(k) => {
                let mut found: Option<Part> = None;
                for x in self {
                    if apply(x, &[Step::Field(0)])? == *k {
                        found = Some(apply(x, &[Step::Field(1)])?);
                        break;
                    }
                }
                apply(&found, rest)
            }
            Step::Pick(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_apply_left_to_right() {
        let v = (1u64, (2u64, 3u64), vec!["p".to_string(), "q".to_string()]);
        assert_eq!(apply(&v, &[field(1), field(0)]), Some(Part::new(2u64)));
        assert_eq!(apply(&v, &[field(2), index(1)]), Some(Part::new("q".to_string())));
        assert_eq!(apply(&v, &[field(2), index(5)]), None);
        assert_eq!(apply(&v, &[field(3)]), None);
        let both = apply(&v, &[pick(vec![Proj(vec![field(0)]), Proj(vec![field(1), field(1)])])]).unwrap();
        assert_eq!(both.get::<Vec<Part>>(), Some(vec![Part::new(1u64), Part::new(3u64)]));
    }

    #[test]
    fn a_key_looks_up_an_association_list() {
        let l = vec![("a".to_string(), 1i64), ("b".to_string(), 2i64)];
        assert_eq!(apply(&l, &[key("b".to_string())]).unwrap().get::<Option<Part>>(), Some(Some(Part::new(2i64))));
        assert_eq!(apply(&l, &[key("z".to_string())]).unwrap().get::<Option<Part>>(), Some(None));
        assert_eq!(apply(&l, &[key("b".to_string()), field(0)]), Some(Part::new(2i64)));
    }

    #[test]
    fn projections_print_as_adapton_mls() {
        let p = Proj(vec![field(1), index(3), key(Symbol::text("k")), pick(vec![Proj(vec![field(0)]), Proj(vec![field(2)])])]);
        assert_eq!(p.to_string(), ".1[3]{k}(.0, .2)");
    }
}
