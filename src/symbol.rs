//! Symbols: the names of cells and thunks, and of the spaces they live in.
//!
//! A [`Symbol`] is a small immutable tree, as Fumola's are: a natural number, a piece of text, or one symbol applied to
//! another. Fumola writes them `` `name ``, `3`, `s(t)` and `` s-`tag ``; here [`sym!`](crate::sym), [`Symbol::nat`],
//! [`Symbol::call`] and [`Symbol::tag`]. Each carries a hash computed once, so equality and hashing cost O(1) in the
//! common case, and a [`level`](Symbol::level) drawn from that hash, which is what level trees are built from.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// A name: a natural number, a piece of text, or one symbol applied to another.
///
/// Cheap to clone (a reference count). Equal symbols have equal hashes and equal [levels](Symbol::level).
///
/// A symbol also remembers where the engine last found its name's node, so that a handle reaches its node without a
/// table lookup. That is a cache, no part of a symbol's equality, hash or order, and a symbol is a sound map key; but
/// clippy's `mutable_key_type` sees the cache. A crate that keys maps by `Symbol` and runs clippy lists
/// `"adapton_rs::symbol::Symbol"` under `ignore-interior-mutability` in its `clippy.toml`, as this one does.
#[derive(Clone)]
pub struct Symbol(Rc<Node>);

struct Node {
    kind: Kind,
    hash: u64,
    /// the engine's slot for this name, as last found: a hint, which the engine checks against the slot's own name
    /// (`u32::MAX`: none yet). It fits in the allocation's padding: a symbol's node is no larger for it.
    slot: std::cell::Cell<u32>,
}

/// What a symbol is made of.
#[derive(PartialEq, Eq)]
pub enum Kind {
    /// A natural number, Fumola's `3`.
    Nat(u64),
    /// A piece of text, Fumola's `` `name ``.
    Text(Rc<str>),
    /// One symbol applied to another, Fumola's `s(t)`, and the name a symbol gets inside a space.
    Call(Symbol, Symbol),
    /// One symbol tagged by another, Fumola's `` s-`tag `` (printed `s-tag`): the names a library gives a node's
    /// helpers, as `levelTree.fumola`'s `` symbol-`element ``.
    Tag(Symbol, Symbol),
}

// (as Fumola's Symbol::portable_hash: `DefaultHasher` over the symbol's one-line printed form, "3", "x", "a(b)", so a
// symbol here has exactly the level the same symbol has in Fumola, and a level tree here exactly Fumola's shape. The
// printed form is streamed into the hasher as the tree is walked, never built: hashing is over the byte stream)
fn stream(kind: &Kind, h: &mut std::collections::hash_map::DefaultHasher) {
    match kind {
        Kind::Nat(n) => {
            // (its decimal digits written into a buffer on the stack, not a fresh String)
            let mut buf = [0u8; 20];
            let mut i = buf.len();
            let mut x = *n;
            loop {
                i -= 1;
                buf[i] = b'0' + (x % 10) as u8;
                x /= 10;
                if x == 0 {
                    break;
                }
            }
            h.write(&buf[i..])
        }
        Kind::Text(t) => h.write(t.as_bytes()),
        Kind::Call(a, b) => {
            stream(&a.0.kind, h);
            h.write(b"(");
            stream(&b.0.kind, h);
            h.write(b")");
        }
        Kind::Tag(a, b) => {
            stream(&a.0.kind, h);
            h.write(b"-");
            stream(&b.0.kind, h);
        }
    }
}

impl Symbol {
    fn new(kind: Kind) -> Symbol {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        stream(&kind, &mut h);
        Symbol(Rc::new(Node { kind, hash: h.finish(), slot: std::cell::Cell::new(u32::MAX) }))
    }
    pub(crate) fn slot_hint(&self) -> u32 {
        self.0.slot.get()
    }
    pub(crate) fn set_slot_hint(&self, slot: u32) {
        self.0.slot.set(slot)
    }
    /// A natural number as a symbol (Fumola: `3`).
    pub fn nat(n: u64) -> Symbol {
        Symbol::new(Kind::Nat(n))
    }
    /// A piece of text as a symbol (Fumola: `` `name ``); [`sym!`](crate::sym) is shorter.
    pub fn text(t: &str) -> Symbol {
        Symbol::new(Kind::Text(Rc::from(t)))
    }
    /// This symbol applied to another (Fumola: `s(t)`).
    pub fn call(&self, arg: &Symbol) -> Symbol {
        Symbol::new(Kind::Call(self.clone(), arg.clone()))
    }
    /// This symbol with a tag (Fumola: `` s-`tag ``, printed `s-tag`): a fresh name derived from this one, as a
    /// thunk's helpers are named.
    pub fn tag(&self, tag: &str) -> Symbol {
        Symbol::new(Kind::Tag(self.clone(), tag_text(tag)))
    }
    /// What the symbol is made of.
    pub fn kind(&self) -> &Kind {
        &self.0.kind
    }
    /// The symbol's hash, Fumola's `portable_hash`: `DefaultHasher` over its printed form (`3`, `x`, `a(b)`).
    pub fn hash64(&self) -> u64 {
        self.0.hash
    }
    /// The symbol's level, as Fumola's `prim "symbolLevel"` packs it: four geometric samples, each the trailing zeros
    /// of a 16-bit field of the hash, six bits apart, so that the *whole level* (the last sample) is `level >> 18`,
    /// [`LEVEL_UNIT`] to a whole level. Level 0 has half the symbols, level 1 a quarter, and so on.
    pub fn level(&self) -> u64 {
        geometric_pack(self.0.hash)
    }
    /// The whole level, `level() / LEVEL_UNIT`.
    pub fn whole_level(&self) -> u64 {
        self.level() / LEVEL_UNIT
    }
}

thread_local! {
    /// the tags' text symbols made so far (a program names helpers with a few fixed tags, "rec1", "leaf", "value"):
    /// each made once and shared by every symbol tagged with it, not a text and a symbol allocated per tagged name
    static TAGS: std::cell::RefCell<Vec<Symbol>> = const { std::cell::RefCell::new(Vec::new()) };
}
/// The text symbol for a tag: one of the tags made so far, or a new one (kept, up to 64 tags).
fn tag_text(tag: &str) -> Symbol {
    TAGS.with(|t| {
        let mut t = t.borrow_mut();
        if let Some(s) = t.iter().find(|s| matches!(&s.0.kind, Kind::Text(x) if &**x == tag)) {
            return s.clone();
        }
        let s = Symbol::text(tag);
        if t.len() < 64 {
            t.push(s.clone());
        }
        s
    })
}

/// One whole level in [`Symbol::level`]'s units (Fumola: `262144`).
pub const LEVEL_UNIT: u64 = 262144;

/// Fumola's `geometric_pack`: four 16-bit fields of the hash, each's trailing zeros a sample, six bits apart.
pub fn geometric_pack(hash: u64) -> u64 {
    let mut out = 0u64;
    for i in 0..4 {
        let chunk = ((hash >> (i * 16)) & 0xFFFF) as u16;
        let trial = chunk.trailing_zeros().min(16) as u64;
        out |= trial << (i * 6);
    }
    out
}

impl PartialEq for Symbol {
    fn eq(&self, other: &Symbol) -> bool {
        Rc::ptr_eq(&self.0, &other.0) || (self.0.hash == other.0.hash && self.0.kind == other.0.kind)
    }
}
impl Eq for Symbol {}
impl Hash for Symbol {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.0.hash)
    }
}
impl PartialOrd for Symbol {
    fn partial_cmp(&self, other: &Symbol) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
/// An order by hash, then structure: arbitrary but total and stable, for maps keyed by symbols.
impl Ord for Symbol {
    fn cmp(&self, other: &Symbol) -> std::cmp::Ordering {
        self.0.hash.cmp(&other.0.hash).then_with(|| format!("{}", self).cmp(&format!("{}", other)))
    }
}
impl fmt::Display for Symbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0.kind {
            Kind::Nat(n) => write!(f, "{}", n),
            Kind::Text(t) => write!(f, "{}", t),
            Kind::Call(a, b) => write!(f, "{}({})", a, b),
            Kind::Tag(a, b) => write!(f, "{}-{}", a, b),
        }
    }
}
impl fmt::Debug for Symbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
impl From<u64> for Symbol {
    fn from(n: u64) -> Symbol {
        Symbol::nat(n)
    }
}
impl From<&str> for Symbol {
    fn from(t: &str) -> Symbol {
        Symbol::text(t)
    }
}

/// A text symbol, Fumola's `` `name ``: `sym!(name)` or `sym!("name")`; `sym!(a, b)` applies `a` to `b`, Fumola's
/// `` `a(`b) ``.
#[macro_export]
macro_rules! sym {
    ($name:ident) => {
        $crate::Symbol::text(stringify!($name))
    };
    ($name:literal) => {
        $crate::Symbol::text($name)
    };
    ($f:tt, $($arg:tt),+) => {
        $crate::sym!($f)$(.call(&$crate::sym!($arg)))+
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn equal_symbols_agree() {
        let a = Symbol::text("x").call(&Symbol::nat(3));
        let b = sym!(x).call(&3u64.into());
        assert_eq!(a, b);
        assert_eq!(a.hash64(), b.hash64());
        assert_eq!(a.level(), b.level());
        assert_eq!(format!("{}", a), "x(3)");
    }
    #[test]
    fn a_number_hashes_as_its_printed_form() {
        for n in [0u64, 7, 10, 99, 12345, u64::MAX] {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            h.write(n.to_string().as_bytes());
            assert_eq!(Symbol::nat(n).hash64(), h.finish(), "{n}");
        }
    }
    #[test]
    fn levels_are_geometric() {
        // about half of all symbols are at whole level 0, a quarter at 1, ...
        let n = 1 << 16;
        let mut counts = [0u32; 8];
        for i in 0..n {
            let l = Symbol::nat(i).whole_level() as usize;
            if l < 8 {
                counts[l] += 1;
            }
        }
        for (l, c) in counts.iter().enumerate().take(5) {
            let want = n as f64 / (2u64 << l) as f64;
            assert!((*c as f64 - want).abs() < want * 0.1, "level {}: {} not near {}", l, c, want);
        }
    }
}
