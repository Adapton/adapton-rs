//! The program in salsa: report 92's chunked merge sort and demanded tree, written to keep adapton-rs's shape.
//!
//! - **The input list** is a linked list of salsa inputs ([`LCell`]), one per chunk, as adapton-rs's is a list of
//!   cells; a removal sets fields of those inputs ([`remove`]), as `chunk_remove` puts to cells.
//! - **Each run of the sort** is a tracked function of its first list cell and its length ([`run`]), as
//!   `balanced_chunk_run` is a thunk; the cut reads the same cells.
//! - **The lazy merge**: a run's output is a stream of sorted chunks ([`SCell`]); the rest of a merge after a chunk is
//!   an interned key ([`Rest`]) and a tracked function of it ([`merge`]), run only when the consumer reaches it. In
//!   adapton-rs the rest is a thunk *named* by the element that starts the next chunk, its arguments compared for
//!   reuse; here the key is the arguments themselves, so equal arguments find the same memo.
//! - **The demanded tree** is built by a tracked function of a stream cell and the level that bounds it ([`subtree`]),
//!   as `chunk_tree_rec`, with a loop over the siblings in place of its right recursion.
//!
//! Elements are `(value, symbol hash, symbol level)`, computed by adapton-rs's own symbols, so both programs cut,
//! sort and stop at the same places.
use std::sync::Arc;

use salsa::Setter as _;

/// An element: its value, its symbol's hash, and its symbol's level (in `Symbol::level`'s units).
pub type El = (u64, u64, u64);

#[salsa::db]
#[derive(Default, Clone)]
pub struct Db {
    storage: salsa::Storage<Self>,
}
#[salsa::db]
impl salsa::Database for Db {}

/// One cell of the input list: a chunk of elements, the symbol (and level) that names it, and the next cell.
#[salsa::input]
pub struct LCell {
    #[returns(clone)]
    pub elems: Arc<Vec<El>>,
    #[returns(copy)]
    pub sym: u64,
    #[returns(copy)]
    pub lvl: u64,
    #[returns(copy)]
    pub next: Option<LCell>,
}

/// The input list's head.
#[salsa::input]
pub struct Head {
    #[returns(copy)]
    pub first: Option<LCell>,
}

/// One cell of a sorted chunk stream: a chunk, its name and level (its first element's symbol), and the rest.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct SCell {
    pub chunk: Arc<Vec<El>>,
    pub name: u64,
    pub lvl: u64,
    pub next: Option<Rest>,
}
pub type Stream = Option<SCell>;

/// The rest of a merge: the two streams and the positions in their current chunks, and K.
#[salsa::interned(unsafe(no_lifetime), revisions = usize::MAX)]
pub struct Rest {
    #[returns(clone)]
    pub x: Stream,
    #[returns(copy)]
    pub i: u32,
    #[returns(clone)]
    pub y: Stream,
    #[returns(copy)]
    pub j: u32,
    #[returns(copy)]
    pub k: u64,
}

/// A level tree over sorted chunks.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Tree {
    Leaf(Arc<Vec<El>>),
    Binary(Arc<Tree>, Arc<Tree>),
}

const LEVEL_UNIT: u64 = adapton_rs::LEVEL_UNIT;

fn rest(db: &dyn salsa::Database, r: &Option<Rest>) -> Stream {
    match r {
        None => None,
        Some(r) => merge(db, *r),
    }
}

/// The rest of a merge, run when something forces it (adapton-rs: the thunk named by the next chunk's first symbol).
#[salsa::tracked(returns(clone))]
pub fn merge(db: &dyn salsa::Database, r: Rest) -> Stream {
    merge_from(db, r.x(db), r.i(db), r.y(db), r.j(db), r.k(db))
}

/// Two sorted streams merged a chunk at a time: when the next element starts a chunk (its level K or above), the chunk
/// so far goes out and the rest becomes a [`Rest`] (adapton-rs: `chunk_merge_by`).
fn merge_from(db: &dyn salsa::Database, mut xc: Stream, mut i: u32, mut yc: Stream, mut j: u32, k: u64) -> Stream {
    let mut acc: Vec<El> = Vec::new();
    loop {
        let take_x = match (&xc, &yc) {
            (None, None) => {
                if acc.is_empty() {
                    return None;
                }
                let (name, lvl) = (acc[0].1, acc[0].2);
                return Some(SCell { chunk: Arc::new(acc), name, lvl, next: None });
            }
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (Some(x), Some(y)) => x.chunk[i as usize].0 <= y.chunk[j as usize].0,
        };
        let e = if take_x { xc.as_ref().unwrap().chunk[i as usize] } else { yc.as_ref().unwrap().chunk[j as usize] };
        if !acc.is_empty() && e.2 >= k * LEVEL_UNIT {
            let (name, lvl) = (acc[0].1, acc[0].2);
            let next = Rest::new(db, xc, i, yc, j, k);
            return Some(SCell { chunk: Arc::new(acc), name, lvl, next: Some(next) });
        }
        acc.push(e);
        if take_x {
            let c = xc.clone().unwrap();
            if (i as usize) + 1 < c.chunk.len() {
                i += 1;
            } else {
                xc = rest(db, &c.next);
                i = 0;
            }
        } else {
            let c = yc.clone().unwrap();
            if (j as usize) + 1 < c.chunk.len() {
                j += 1;
            } else {
                yc = rest(db, &c.next);
                j = 0;
            }
        }
    }
}

/// A leaf chunk sorted, as one stream cell (adapton-rs: the thunk `chunkSort(name)`).
#[salsa::tracked(returns(clone))]
pub fn leaf_sorted(db: &dyn salsa::Database, c: LCell) -> Stream {
    let mut v: Vec<El> = (*c.elems(db)).clone();
    if v.is_empty() {
        return None;
    }
    v.sort_by_key(|e| e.0);
    let (name, lvl) = (v[0].1, v[0].2);
    Some(SCell { chunk: Arc::new(v), name, lvl, next: None })
}

/// A run of `n` list cells from `start`, sorted: cut at the highest level in its middle third (ties to the later),
/// both sides sorted, merged lazily (adapton-rs: `balanced_chunk_run`).
#[salsa::tracked(returns(clone))]
pub fn run(db: &dyn salsa::Database, start: LCell, n: u32, k: u64) -> Stream {
    if n <= 1 {
        return leaf_sorted(db, start);
    }
    let t = n / 3;
    let lo = if t < 1 { 1 } else { t };
    let hi = if t < 1 { n - 1 } else { n - t };
    let mut best: Option<(u32, LCell, u64)> = None;
    let mut cur = start.next(db);
    let mut i = 1;
    while i <= hi {
        let Some(d) = cur else { break };
        if i >= lo {
            let l = d.lvl(db);
            if best.is_none_or(|b| l >= b.2) {
                best = Some((i, d, l));
            }
        }
        if i + 1 > hi {
            break;
        }
        cur = d.next(db);
        i += 1;
    }
    let (b, bc, _) = best.expect("a run of two or more cells has a cut");
    let left = run(db, start, b, k);
    let right = run(db, bc, n - b, k);
    merge_from(db, left, 0, right, 0, k)
}

/// The number of cells in the input list.
#[salsa::tracked(returns(copy))]
pub fn count(db: &dyn salsa::Database, head: Head) -> u32 {
    let mut n = 0;
    let mut cur = head.first(db);
    while let Some(c) = cur {
        n += 1;
        cur = c.next(db);
    }
    n
}

/// The whole input sorted, as a lazy stream (adapton-rs: `balanced_chunk_sort_by`).
#[salsa::tracked(returns(clone))]
pub fn sorted(db: &dyn salsa::Database, head: Head, k: u64) -> Stream {
    let n = count(db, head);
    head.first(db).and_then(|c| run(db, c, n, k))
}

/// The level tree from stream cell `c` over the cells after it whose levels are at most `parent` (all, for `None`),
/// and the stream after them (adapton-rs: `chunk_tree_rec`).
#[salsa::tracked(returns(clone))]
pub fn subtree(db: &dyn salsa::Database, c: SCell, parent: Option<u64>) -> (Arc<Tree>, Stream) {
    let mut left = Arc::new(Tree::Leaf(c.chunk.clone()));
    let mut cur = rest(db, &c.next);
    loop {
        match cur.clone() {
            Some(cl) if parent.is_none_or(|p| cl.lvl <= p) => {
                let l = cl.lvl;
                let (right, next) = subtree(db, cl, Some(l));
                left = Arc::new(Tree::Binary(left, right));
                cur = next;
            }
            _ => return (left, cur),
        }
    }
}

/// The demanded tree: the first chunk alone (`one`), or the stream's tree up to its first chunk past the first above
/// `bound` (`None`: all of it).
#[salsa::tracked(returns(clone))]
pub fn out_tree(db: &dyn salsa::Database, head: Head, k: u64, one: bool, bound: Option<u64>) -> Option<Arc<Tree>> {
    let s = sorted(db, head, k)?;
    if one {
        return Some(Arc::new(Tree::Leaf(s.chunk.clone())));
    }
    Some(subtree(db, s, bound).0)
}

pub fn tree_vals(t: &Option<Arc<Tree>>) -> Vec<u64> {
    fn walk(t: &Tree, acc: &mut Vec<u64>) {
        match t {
            Tree::Leaf(c) => acc.extend(c.iter().map(|e| e.0)),
            Tree::Binary(l, r) => {
                walk(l, acc);
                walk(r, acc);
            }
        }
    }
    let mut acc = Vec::new();
    if let Some(t) = t {
        walk(t, &mut acc);
    }
    acc
}

/// Remove the element with symbol hash `s` (adapton-rs: `chunk_remove`): from its chunk; if it began the chunk, the
/// rest joins the chunk before (unless that is a sticky placeholder's), or the chunk is renamed for its next element.
pub fn remove(db: &mut Db, head: Head, s: u64, sticky: u64) {
    let mut prev: Option<LCell> = None;
    let mut cur = head.first(db);
    while let Some(c) = cur {
        let elems = c.elems(db);
        if c.sym(db) == s {
            let rest: Vec<El> = elems[1.min(elems.len())..].to_vec();
            let join = prev.is_some_and(|p| p.lvl(db) < sticky);
            let next = c.next(db);
            if join {
                let p = prev.unwrap();
                let mut joined = (*p.elems(db)).clone();
                joined.extend(rest);
                p.set_elems(db).to(Arc::new(joined));
                p.set_next(db).to(next);
            } else if rest.is_empty() {
                match prev {
                    Some(p) => {
                        p.set_next(db).to(next);
                    }
                    None => {
                        head.set_first(db).to(next);
                    }
                }
            } else {
                let (sym, lvl) = (rest[0].1, rest[0].2);
                c.set_elems(db).to(Arc::new(rest));
                c.set_sym(db).to(sym);
                c.set_lvl(db).to(lvl);
            }
            return;
        } else if elems.iter().any(|e| e.1 == s) {
            let without: Vec<El> = elems.iter().filter(|e| e.1 != s).copied().collect();
            c.set_elems(db).to(Arc::new(without));
            return;
        }
        prev = Some(c);
        cur = c.next(db);
    }
}

/// The program after its first run: the database, the list's head, and what the demand asks for.
pub struct Program {
    pub db: Db,
    head: Head,
    k: u64,
    one: bool,
    bound: Option<u64>,
    sticky: u64,
}

impl Program {
    /// The first run: the input list built as salsa inputs (as adapton-rs's first run builds its list of cells), then
    /// the demanded tree computed; its values.
    pub fn first_run(inp: &crate::common::Input, one: bool, bound: Option<u64>) -> (Program, Vec<u64>) {
        let db = Db::default();
        let mut next: Option<LCell> = None;
        for (s, c) in inp.chunks.iter().rev() {
            let elems: Vec<El> = c.iter().map(|(t, x)| (*x, t.hash64(), t.level())).collect();
            next = Some(LCell::new(&db, Arc::new(elems), s.hash64(), s.level(), next));
        }
        let head = Head::new(&db, next);
        let p = Program { db, head, k: inp.k, one, bound, sticky: inp.sticky };
        let v = p.values();
        (p, v)
    }
    /// One removal, kept, then the demanded tree computed again; its values.
    pub fn remove(&mut self, s: &adapton_rs::Symbol) -> Vec<u64> {
        remove(&mut self.db, self.head, s.hash64(), self.sticky);
        self.values()
    }
    fn values(&self) -> Vec<u64> {
        tree_vals(&out_tree(&self.db, self.head, self.k, self.one, self.bound))
    }
}
