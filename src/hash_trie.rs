//! Hash tries: finite maps from symbols, as Adapton structures whose lookups are themselves incremental
//! (adapton-ml's `Hash_trie`, with the same names, shapes and order of puts, so that the same program logs the same
//! history here as there).
//!
//! The structure is William Pugh and Tim Teitelbaum's hash trie (*Incremental computation via function caching*, POPL
//! 1989, section 6): each bit of a key's hash says left or right, so a trie's shape is a function of its keys alone,
//! not of the order they were added in. This one differs from the textbook's in three ways, each so that a small edit
//! to a program makes a small change to its maps:
//!
//! - **Its nodes are cells**, named by the map version's name and the path to them (`name(/0110)`), and a branch holds
//!   its children's handles, not their contents. A branch's contents depend only on which keys' paths pass through it
//!   and which version made it, so a change to a value changes one leaf and nothing above it; and since a put compares
//!   a cell's new contents with its old at once, signaling stops at the first unchanged node.
//! - **Every path exists before any lookup follows it**: the empty map is a full tree of the chosen depth, made at once.
//!   A lookup reads the nodes on its own path alone, all the way to its leaf, each by a projected get
//!   ([`get_at`](crate::get_at())): from a branch the child it takes, from the leaf the value under its key. So binding a
//!   key beside it, even in its own leaf, signals it nothing. Nothing is read without recording the read (no
//!   [`peek`](crate::peek)).
//! - **The depth is fixed** for the map, chosen from the number of keys expected ([`depth_for`]), and no operation
//!   shortens a path: removing and filtering leave the path in place, its leaf with fewer keys.
//!
//! Every node keeps its subtree's number of keys first, so that `.0` is the size of a branch and of a leaf alike:
//! [`size`] reads it from the root in one projected get.
//!
//! A map is persistent: [`add`]`(m, name, k, v)` is a new version, named `name`, sharing every node of `m` off `k`'s
//! path. Versions are named by the caller, so that across a re-run the same version gets the same name. A key's path is
//! the low `depth` bits of its symbol's hash ([`Symbol::hash64`], as Fumola, adapton-ml and adapton-lean compute it),
//! bit 0 first. A leaf holds its keys sorted by symbol.

use crate::proj::{apply, Proj, Project, Step};
use crate::{cell, get, get_at, Cell, Data, Symbol};

/// A node: a branch, or a leaf at the full depth. Each holds its subtree's number of keys first.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Node<V> {
    /// The keys below; the subtrees for bit 0 and bit 1, by handle.
    Branch(usize, Cell<Node<V>>, Cell<Node<V>>),
    /// The number of keys here; the keys and their values, sorted by key.
    Leaf(usize, Vec<(Symbol, V)>),
}

/// `.0` the size, `.1` and `.2` a branch's children, `.1` a leaf's bindings (then `{k}`, the value under a key).
impl<V: Project> Project for Node<V> {
    fn project_step(&self, step: &Step, rest: &[Step]) -> Option<crate::proj::Part> {
        match (self, step) {
            (Node::Branch(n, _, _) | Node::Leaf(n, _), Step::Field(0)) => apply(n, rest),
            (Node::Branch(_, l, _), Step::Field(1)) => apply(l, rest),
            (Node::Branch(_, _, r), Step::Field(2)) => apply(r, rest),
            (Node::Leaf(_, kvs), Step::Field(1)) => apply(kvs, rest),
            _ => None,
        }
    }
}

/// A version of a map: its name, its depth and its root's cell.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HashTrie<V> {
    /// The version's name: its nodes are named `name(/path)`.
    pub name: Symbol,
    /// The depth: every key's path has this many bits.
    pub depth: u32,
    /// The root's cell, `name(/)`.
    pub root: Cell<Node<V>>,
}

/// The name of the node at a path (`/` for the root, `/01` for left then right) in the map version `name`.
pub fn node_name(name: &Symbol, path: &str) -> Symbol {
    name.call(&Symbol::text(path))
}

/// Bit `i` of a key's path.
pub fn bit(k: &Symbol, i: u32) -> usize {
    ((k.hash64() >> i) & 1) as usize
}

/// A key's path to depth `d`, as text: `/` then a `0` or `1` per level, bit 0 first.
pub fn path_of(k: &Symbol, d: u32) -> String {
    let mut s = String::from("/");
    for i in 0..d {
        s.push(if bit(k, i) == 0 { '0' } else { '1' });
    }
    s
}

/// The depth for a map of about `n` keys: each leaf holds between half a key and eight on average. Given the depth in
/// use (`current`), it is kept while the load stays in that band (a few keys more or fewer never change it); otherwise
/// the depth is chosen afresh, for at most two keys a leaf.
pub fn depth_for(current: Option<u32>, n: usize) -> u32 {
    let fits = |d: u32| {
        let leaves = 1usize << d;
        n <= 8 * leaves && (d == 0 || 2 * n >= leaves)
    };
    match current {
        Some(d) if d < 62 && fits(d) => d,
        _ => {
            let mut d = 0;
            while 2 * (1usize << d) < n && d < 61 {
                d += 1;
            }
            d
        }
    }
}

// the empty map's cells at `path` and below, every one, the leaves first (and, as adapton-ml's, which evaluates a
// constructor's arguments right to left, the bit-1 subtree before the bit-0 one)
fn empty_node<V: Data>(name: &Symbol, depth: u32, path: &str) -> Cell<Node<V>> {
    let contents = if path.len() as u32 - 1 == depth {
        Node::Leaf(0, vec![])
    } else {
        let r = empty_node(name, depth, &format!("{}1", path));
        let l = empty_node(name, depth, &format!("{}0", path));
        Node::Branch(0, l, r)
    };
    cell(node_name(name, path), contents)
}

/// The empty map named `name`, of depth `depth` (see [`depth_for`]): all its `2^(depth+1) - 1` cells.
pub fn empty<V: Data>(name: Symbol, depth: u32) -> HashTrie<V> {
    assert!(depth <= 30, "hash_trie::empty: depth {}", depth);
    let root = empty_node(&name, depth, "/");
    HashTrie { name, depth, root }
}

// ---- a new version: the cells on one key's path made anew, the rest shared

enum Op<V> {
    Set(V),
    Remove,
}

fn update<V: Data>(kvs: &[(Symbol, V)], k: &Symbol, op: &Op<V>) -> Vec<(Symbol, V)> {
    let mut out: Vec<(Symbol, V)> = kvs.iter().filter(|(k2, _)| k2 != k).cloned().collect();
    if let Op::Set(v) = op {
        let at = out.partition_point(|(k2, _)| k2 < k);
        out.insert(at, (k.clone(), v.clone()));
    }
    out
}

// the version `name`'s cell at `path` on `k`'s path, from `old`, the previous version's cell there, and the change in
// the number of keys below it; a put of contents equal to what the cell holds already changes nothing and signals
// nothing
fn version_node<V: Data>(name: &Symbol, path: &str, k: &Symbol, op: &Op<V>, old: &Cell<Node<V>>) -> (Cell<Node<V>>, isize) {
    let (contents, delta) = match get(old) {
        Node::Leaf(n, kvs) => {
            let kvs2 = update(&kvs, k, op);
            let d = kvs2.len() as isize - n as isize;
            (Node::Leaf(kvs2.len(), kvs2), d)
        }
        Node::Branch(n, l, r) => {
            let b = bit(k, path.len() as u32 - 1);
            let path2 = format!("{}{}", path, b);
            let (child, d) = version_node(name, &path2, k, op, if b == 0 { &l } else { &r });
            let n2 = (n as isize + d) as usize;
            (if b == 0 { Node::Branch(n2, child, r) } else { Node::Branch(n2, l, child) }, d)
        }
    };
    (cell(node_name(name, path), contents), delta)
}

fn change<V: Data>(m: &HashTrie<V>, name: Symbol, k: &Symbol, op: Op<V>) -> HashTrie<V> {
    let root = version_node(&name, "/", k, &op, &m.root).0;
    HashTrie { name, depth: m.depth, root }
}

/// `m` with `k` bound to `v`, a new version named `name`: the cells on `k`'s path, `depth + 1` of them, the rest shared
/// with `m`. Made again with the same name and an equal value, it changes nothing; with a new value, only its leaf
/// changes.
pub fn add<V: Data>(m: &HashTrie<V>, name: Symbol, k: &Symbol, v: V) -> HashTrie<V> {
    change(m, name, k, Op::Set(v))
}

/// `m` without `k`, a new version named `name`; `k`'s path stays, its leaf without `k`.
pub fn remove<V: Data>(m: &HashTrie<V>, name: Symbol, k: &Symbol) -> HashTrie<V> {
    change(m, name, k, Op::Remove)
}

// ---- lookups

/// The value bound to `k`, if any. It reads the cells on `k`'s path, from the root to its leaf, each by a projected
/// get: from a branch the child taken (`.1` or `.2`), from the leaf the value under `k` (`.1{k}`).
pub fn find<V: Project>(m: &HashTrie<V>, k: &Symbol) -> Option<V> {
    let mut node = m.root.clone();
    for i in 0..m.depth {
        node = get_at(&node, &Proj(vec![Step::Field(1 + bit(k, i))]));
    }
    let found: Option<crate::proj::Part> = get_at(&node, &Proj(vec![Step::Field(1), Step::Key(crate::proj::Part::new(k.clone()))]));
    found.map(|p| p.get::<V>().expect("hash_trie::find: a value of the map's type"))
}

/// The number of keys bound in `m`, read from its root's stored count by one projected get (`.0`), so a reader of the
/// size is signaled only when the count changes, not when a value does.
pub fn size<V: Project>(m: &HashTrie<V>) -> usize {
    get_at(&m.root, &Proj(vec![Step::Field(0)]))
}

/// Every binding, in path order (bit 0 first) and within a leaf by key: it reads every cell.
pub fn bindings<V: Data>(m: &HashTrie<V>) -> Vec<(Symbol, V)> {
    fn go<V: Data>(node: &Cell<Node<V>>, out: &mut Vec<(Symbol, V)>) {
        match get(node) {
            Node::Leaf(_, kvs) => out.extend(kvs),
            Node::Branch(_, l, r) => {
                // (as adapton-ml's: the bit-1 subtree read first, its bindings placed after the bit-0 one's)
                let mut right = vec![];
                go(&r, &mut right);
                go(&l, out);
                out.extend(right);
            }
        }
    }
    let mut out = vec![];
    go(&m.root, &mut out);
    out
}

/// The bindings of `m` that `keep` keeps, a new version named `name`, every path as in `m` (none shortened): a cell for
/// each of `m`'s.
pub fn filter<V: Data>(m: &HashTrie<V>, name: Symbol, keep: impl Fn(&Symbol, &V) -> bool) -> HashTrie<V> {
    fn go<V: Data>(name: &Symbol, old: &Cell<Node<V>>, path: &str, keep: &dyn Fn(&Symbol, &V) -> bool) -> (Cell<Node<V>>, usize) {
        let (contents, n) = match get(old) {
            Node::Leaf(_, kvs) => {
                let kvs2: Vec<(Symbol, V)> = kvs.into_iter().filter(|(k, v)| keep(k, v)).collect();
                let n = kvs2.len();
                (Node::Leaf(n, kvs2), n)
            }
            Node::Branch(_, l, r) => {
                let (l2, nl) = go(name, &l, &format!("{}0", path), keep);
                let (r2, nr) = go(name, &r, &format!("{}1", path), keep);
                (Node::Branch(nl + nr, l2, r2), nl + nr)
            }
        };
        (cell(node_name(name, path), contents), n)
    }
    let root = go(&name, &m.root, "/", &keep).0;
    HashTrie { name, depth: m.depth, root }
}
