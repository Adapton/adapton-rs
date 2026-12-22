//! Level trees (Fumola's `collections/levelTree.fumola`), and the chunked merge sort and demand of Hazel report 92.
//!
//! A level tree is a sequence as a balanced binary tree whose shape is a function of its contents (Pugh and Teitelbaum,
//! *Incremental computation via function caching*, POPL 1989): each element's symbol has a [level](Symbol::level), and
//! the tree is the one those levels determine, the highest at the root. The elements are the leaves; each internal
//! node is the gap before an element, carrying that element's symbol and level. Because the shape depends on the
//! contents only, the same subsequence has the same subtree however it was reached, which is what lets a computation
//! over it be reused after an edit elsewhere.
//!
//! Every function here is Fumola's, ported to this crate's API with the same names for its thunks, the same shapes,
//! and the same costs: `force (name := thunk { .. })` is [`memo`]`(name, f, args)`, the closure's captured variables
//! its arguments.

use std::rc::Rc;

use crate::list::{self, List, ListCell};
use crate::{cell, counters, force, get, memo, sym, thunk, within_space, Cell, Data, Symbol, Thunk, LEVEL_UNIT};

/// A level tree (Fumola: `LevelTree<X>`): empty, an element, or a gap between two subtrees.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum LevelTree<X> {
    /// No elements.
    Empty,
    /// One element and its symbol.
    Element {
        /// The element's symbol: its name, and through its hash, its level.
        symbol: Symbol,
        /// The element.
        element: X,
    },
    /// A gap between two subtrees: the elements of `left`, then those of `right`, split just before the element named
    /// `symbol`, the first of `right`.
    Binary {
        /// The symbol of the element the tree splits at; it names this node.
        symbol: Symbol,
        /// That element's level (its symbol's): at least the level of every gap below this one.
        level: u64,
        /// The elements before the split.
        left: Tree<X>,
        /// The elements from the split on.
        right: Tree<X>,
    },
}
/// A level tree in a cell (Fumola: `LevelTree_<X>`, a pointer to a tree).
pub type Tree<X> = Cell<LevelTree<X>>;

fn level_lte(level: u64, parent: Option<u64>) -> bool {
    match parent {
        None => true,
        Some(p) => level <= p,
    }
}

// ---- sticky levels (Fumola's setStickyLevel, isSticky, stickySymbol, stickyInput)

thread_local! {
    /// the sticky level's cell's name (Fumola: `` `levelTree(`stickyLevel) ``), made once
    static STICKY_NAME: Symbol = sym!(levelTree).call(&sym!(stickyLevel));
}
fn sticky_cell() -> Cell<u64> {
    // (read by name alone, as Fumola's `A.peek` reads it: `prim "adaptonPointer"` takes the symbol as the pointer)
    Cell { name: STICKY_NAME.with(|s| s.clone()), _t: std::marker::PhantomData }
}
/// Symbols at whole level `l` and above become placeholders (Fumola: `setStickyLevel`): an element with such a symbol
/// gets a new symbol below the level, and its old symbol stays as an empty leaf, so that removing the element never
/// moves the top of a division (report 85's *sticky ancestors*). Report 92 runs at `K + 8`. As Fumola's, the level
/// lives in the cell `levelTree(stickyLevel)` (put here, in the current space), and [`is_sticky`] reads it with a
/// [`peek`](crate::peek), so choosing it records no dependency; [`reset`](crate::reset) clears it with the graph.
pub fn set_sticky_level(l: u64) {
    cell(STICKY_NAME.with(|s| s.clone()), l * LEVEL_UNIT);
}
/// No sticky level (Fumola has none to call: a fresh graph has no level): the cell put at a level no symbol reaches.
pub fn clear_sticky_level() {
    cell(STICKY_NAME.with(|s| s.clone()), u64::MAX);
}
/// Whether `s` is at the sticky level or above (Fumola: `isSticky`).
pub fn is_sticky(s: &Symbol) -> bool {
    crate::peek(&sticky_cell()).is_some_and(|h| s.level() >= h)
}
/// The symbol an element with sticky symbol `s` gets: the first of `s(1)`, `s(2)`, .. below the sticky level (Fumola:
/// `stickySymbol`).
pub fn sticky_symbol(s: &Symbol) -> Symbol {
    if !is_sticky(s) {
        return s.clone();
    }
    let mut k = 1u64;
    loop {
        let d = s.call(&Symbol::nat(k));
        if !is_sticky(&d) {
            return d;
        }
        k += 1;
    }
}
/// Each element with a sticky symbol preceded by its placeholder (Fumola: `stickyInput`). O(n).
pub fn sticky_input<X: Clone>(a: &[(Symbol, X)]) -> Vec<(Symbol, X)> {
    let mut out = Vec::with_capacity(a.len());
    for (s, x) in a {
        out.push((s.clone(), x.clone()));
        if is_sticky(s) {
            out.push((sticky_symbol(s), x.clone()));
        }
    }
    out
}

fn leaf_of<X: Data>(symbol: &Symbol, element: &X) -> Tree<X> {
    let t = if is_sticky(symbol) { LevelTree::Empty } else { LevelTree::Element { symbol: symbol.clone(), element: element.clone() } };
    cell(symbol.tag("element"), t)
}

// ---- from a list (Fumola: fromList, fromListRec)

/// The level tree over a list (Fumola: `fromList`), each step a named thunk, so that after an edit to the list only
/// the steps near it run again. O(n) the first time; O(log n) expected steps after an edit.
pub fn from_list<X: Data>(list: &List<X>) -> Option<Tree<X>> {
    let c = list.as_ref()?;
    // (Fumola names its nil sentinels with a quoted symbol, `` `(nilList) ``: here the text it prints as)
    let nil = cell(Symbol::text("(nilList)"), None::<ListCell<X>>);
    let (tree, _) = from_list_rec(&(c.next.clone(), leaf_of(&c.symbol, &c.element), None, nil));
    Some(tree)
}
#[allow(clippy::type_complexity)]
fn from_list_rec<X: Data>(args: &(Cell<List<X>>, Tree<X>, Option<u64>, Cell<List<X>>)) -> (Tree<X>, Cell<List<X>>) {
    let (list, left, parent, nil) = args;
    match get(list) {
        None => (left.clone(), nil.clone()),
        Some(c) => {
            let level = c.symbol.level();
            if level_lte(level, *parent) {
                let right_left = leaf_of(&c.symbol, &c.element);
                let (right, next) = memo(c.symbol.tag("rec1"), from_list_rec::<X>, (c.next.clone(), right_left, Some(level), nil.clone()));
                let left2 = cell(c.symbol.tag("binary"), LevelTree::Binary { symbol: c.symbol.clone(), level, left: left.clone(), right });
                memo(c.symbol.tag("rec2"), from_list_rec::<X>, (next, left2, *parent, nil.clone()))
            } else {
                (left.clone(), list.clone())
            }
        }
    }
}

// ---- reductions (Fumola: reduceUp, reduce_)

/// Reduce a tree bottom-up (Fumola: `reduceUp`): a leaf by `element`, a gap by `binary` of its two sides, each gap a
/// thunk named by its symbol, so that after an edit only the gaps above it run again. O(n) the first time, O(log n)
/// expected after an edit.
pub fn reduce_up<X: Data, Y: Data>(t: &LevelTree<X>, empty: &Y, element: fn(&Symbol, &X) -> Y, binary: fn(&Symbol, &Y, &Y) -> Y) -> Y {
    match t {
        LevelTree::Empty => empty.clone(),
        LevelTree::Element { symbol, element: x } => element(symbol, x),
        LevelTree::Binary { symbol, .. } => memo(symbol.clone(), reduce_up_gap::<X, Y>, (t.clone(), empty.clone(), element, binary)),
    }
}
#[allow(clippy::type_complexity)]
fn reduce_up_gap<X: Data, Y: Data>(args: &(LevelTree<X>, Y, fn(&Symbol, &X) -> Y, fn(&Symbol, &Y, &Y) -> Y)) -> Y {
    let (t, empty, element, binary) = args;
    match t {
        LevelTree::Binary { symbol, left, right, .. } => {
            binary(symbol, &reduce_up(&get(left), empty, *element, *binary), &reduce_up(&get(right), empty, *element, *binary))
        }
        _ => unreachable!(),
    }
}

/// Reduce a tree in a cell (Fumola: `reduce_`): each side of a gap a thunk, `` `recLeft(s) `` and `` `recRight(s) ``.
pub fn reduce<X: Data, Y: Data>(t: &Tree<X>, empty: &Y, element: fn(&Symbol, &X) -> Y, binary: fn(&Symbol, &Y, &Y) -> Y) -> Y {
    match get(t) {
        LevelTree::Empty => empty.clone(),
        LevelTree::Element { symbol, element: x } => element(&symbol, &x),
        LevelTree::Binary { symbol, left, right, .. } => {
            let l = memo(sym!(recLeft).call(&symbol), reduce_side::<X, Y>, (left, empty.clone(), element, binary));
            let r = memo(sym!(recRight).call(&symbol), reduce_side::<X, Y>, (right, empty.clone(), element, binary));
            binary(&symbol, &l, &r)
        }
    }
}
#[allow(clippy::type_complexity)]
fn reduce_side<X: Data, Y: Data>(args: &(Tree<X>, Y, fn(&Symbol, &X) -> Y, fn(&Symbol, &Y, &Y) -> Y)) -> Y {
    reduce(&args.0, &args.1, args.2, args.3)
}

/// A tree's (leaves, depth, leaves left of the root) (Fumola: `treeShape`).
pub fn tree_shape<X: Data>(t: &Option<Tree<X>>) -> (u64, u64, u64) {
    fn one<X>(_: &Symbol, _: &X) -> (u64, u64, u64) {
        (1, 1, 0)
    }
    fn add(_: &Symbol, a: &(u64, u64, u64), b: &(u64, u64, u64)) -> (u64, u64, u64) {
        (a.0 + b.0, 1 + a.1.max(b.1), a.0)
    }
    match t {
        None => (0, 0, 0),
        Some(r) => reduce(r, &(0, 0, 0), one::<X>, add),
    }
}

// ---- chunks: the input cut at level K, each chunk sorted at a leaf, merged lazily a chunk at a time

/// A chunk of the input: `(symbol, element)` pairs, the cut between chunks falling at symbols of whole level K or above.
pub type InChunk<X> = Rc<Vec<(Symbol, X)>>;
/// A chunk of sorted output: `(element, symbol)` pairs.
pub type OutChunk<X> = Rc<Vec<(X, Symbol)>>;
/// A comparator: `le(a, b)` when `a` may come before `b` (equal elements keep their order: the sort is stable).
pub type Le<X> = fn(&X, &X) -> bool;

/// One cell of a sorted chunk stream (Fumola: `ChunkCell<X>`): a chunk, its name (its first element's symbol), and the
/// thunk that makes the rest only when forced.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ChunkCell<X> {
    /// The chunk's elements, sorted, each with its symbol.
    pub chunk: OutChunk<X>,
    /// The chunk's name: the symbol of its first element.
    pub name: Symbol,
    /// The rest of the stream, computed only when forced.
    pub next: Thunk<ChunkList<X>>,
}
/// A sorted chunk stream (Fumola: `ChunkList<X>`).
pub type ChunkList<X> = Option<ChunkCell<X>>;

fn chunk_boundary(s: &Symbol, k: u64) -> bool {
    s.level() >= k * LEVEL_UNIT
}

/// The input cut into chunks at whole level `k` (Fumola: `chunkInput`); a placeholder's chunk is empty. O(n).
pub fn chunk_input<X: Clone>(a: &[(Symbol, X)], k: u64) -> Vec<(Symbol, InChunk<X>)> {
    let mut out: Vec<(Symbol, InChunk<X>)> = Vec::new();
    let mut i = 0;
    while i < a.len() {
        if is_sticky(&a[i].0) {
            out.push((a[i].0.clone(), Rc::new(vec![])));
            i += 1;
            continue;
        }
        let first = a[i].0.clone();
        let mut cur = vec![a[i].clone()];
        i += 1;
        while i < a.len() && !chunk_boundary(&a[i].0, k) && !is_sticky(&a[i].0) {
            cur.push(a[i].clone());
            i += 1;
        }
        out.push((first, Rc::new(cur)));
    }
    out
}

pub(crate) fn nil_chunks<X: Data>(_: &()) -> ChunkList<X> {
    None
}

fn sort_by_le<X: Clone>(a: &mut [(X, Symbol)], le: Le<X>) {
    // (a stable merge sort by `le`, as Fumola's sortByLe: equal elements keep their order)
    a.sort_by(|x, y| {
        if le(&x.0, &y.0) {
            if le(&y.0, &x.0) {
                std::cmp::Ordering::Equal
            } else {
                std::cmp::Ordering::Less
            }
        } else {
            std::cmp::Ordering::Greater
        }
    });
}

fn leaf_sorted_by<X: Data>(name: &Symbol, elems: &InChunk<X>, nil: &Thunk<ChunkList<X>>, le: Le<X>) -> ChunkList<X> {
    memo(sym!(chunkSort).call(name), leaf_sort::<X>, (name.clone(), elems.clone(), nil.clone(), le))
}
#[allow(clippy::type_complexity)]
fn leaf_sort<X: Data>(args: &(Symbol, InChunk<X>, Thunk<ChunkList<X>>, Le<X>)) -> ChunkList<X> {
    let (name, elems, nil, le) = args;
    counters::add("chunkElements", elems.len() as u64);
    counters::inc("chunks");
    let mut keyed: Vec<(X, Symbol)> = elems.iter().map(|(s, x)| (x.clone(), s.clone())).collect();
    sort_by_le(&mut keyed, *le);
    Some(ChunkCell { chunk: Rc::new(keyed), name: name.clone(), next: nil.clone() })
}

/// Two sorted chunk streams merged a chunk at a time (Fumola: `chunkMergeBy`): when the next element starts a chunk
/// (its symbol at level K or above), the chunk so far goes out and the rest of the merge becomes a thunk named by that
/// element's symbol, run only when something forces it.
#[allow(clippy::type_complexity)]
fn chunk_merge_by<X: Data>(args: &(ChunkList<X>, usize, ChunkList<X>, usize, u64, Thunk<ChunkList<X>>, Le<X>)) -> ChunkList<X> {
    let (xc0, i0, yc0, j0, k, nil, le) = args;
    let (mut xc, mut i, mut yc, mut j) = (xc0.clone(), *i0, yc0.clone(), *j0);
    // (room for a chunk of the expected length, 2^K, from the start; what is left over is given back when the chunk
    // goes out, so a chunk's vector is as long as the chunk)
    let mut acc: Vec<(X, Symbol)> = Vec::with_capacity(1 << (*k).min(10));
    loop {
        let take_x = match (&xc, &yc) {
            (None, None) => {
                if acc.is_empty() {
                    return None;
                }
                counters::add("chunkMerged", acc.len() as u64);
                let name = acc[0].1.clone();
                acc.shrink_to_fit();
                return Some(ChunkCell { chunk: Rc::new(acc), name, next: nil.clone() });
            }
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (Some(x), Some(y)) => le(&x.chunk[i].0, &y.chunk[j].0),
        };
        let e = if take_x { xc.as_ref().unwrap().chunk[i].clone() } else { yc.as_ref().unwrap().chunk[j].clone() };
        if !acc.is_empty() && chunk_boundary(&e.1, *k) {
            counters::add("chunkMerged", acc.len() as u64);
            let next = thunk(e.1.clone(), chunk_merge_by::<X>, (xc, i, yc, j, *k, nil.clone(), *le));
            let name = acc[0].1.clone();
            acc.shrink_to_fit();
            return Some(ChunkCell { chunk: Rc::new(acc), name, next });
        }
        acc.push(e);
        // (Fumola's chunkAdvance: the next element of a chunk, or the next cell, forced)
        if take_x {
            let c = xc.as_ref().unwrap();
            if i + 1 < c.chunk.len() {
                i += 1;
            } else {
                xc = force(&c.next);
                i = 0;
            }
        } else {
            let c = yc.as_ref().unwrap();
            if j + 1 < c.chunk.len() {
                j += 1;
            } else {
                yc = force(&c.next);
                j = 0;
            }
        }
    }
}

/// The chunked merge sort with the balanced cut (Fumola: `balancedChunkSortBy_`, report 88's best practice): a list of
/// input chunks divided at the highest-level gap in the middle third of each run, leaves sorted, sides merged lazily.
pub fn balanced_chunk_sort_by<X: Data>(head: &Cell<List<InChunk<X>>>, k: u64, le: Le<X>) -> Thunk<ChunkList<X>> {
    // (Fumola: `` `(nilChunks) ``, a quoted symbol; here the text it prints as)
    let nil = thunk(Symbol::text("(nilChunks)"), nil_chunks::<X>, ());
    thunk(sym!(balancedChunkResult), balanced_result::<X>, (head.clone(), k, le, nil))
}
#[allow(clippy::type_complexity)]
fn balanced_result<X: Data>(args: &(Cell<List<InChunk<X>>>, u64, Le<X>, Thunk<ChunkList<X>>)) -> ChunkList<X> {
    let (head, k, le, nil) = args;
    let xs = get(head);
    let n = chunk_count(&xs);
    balanced_chunk_run(&(xs, n, *k, *le, nil.clone()))
}
fn chunk_count<X: Data>(xs: &List<X>) -> usize {
    let mut n = 0;
    let mut cur = xs.clone();
    while let Some(c) = cur {
        n += 1;
        cur = get(&c.next);
    }
    n
}
/// (the cut of a run of n >= 2 cells: the highest symbol level among positions n/3 to n - n/3, ties to the later; it
/// reads no cell past that window)
fn balanced_cut<X: Data>(next: &Cell<List<X>>, first: &Symbol, n: usize) -> (usize, List<X>, Symbol) {
    let t = n / 3;
    let lo = if t < 1 { 1 } else { t };
    let hi = if t < 1 { n - 1 } else { n - t };
    let mut best: Option<(usize, List<X>, Symbol, u64)> = None;
    let mut cur = get(next);
    let mut i = 1;
    while i <= hi {
        let d = match &cur {
            None => break,
            Some(d) => d.clone(),
        };
        if i >= lo {
            let l = d.symbol.level();
            if best.as_ref().is_none_or(|b| l >= b.3) {
                best = Some((i, cur.clone(), d.symbol.clone(), l));
            }
        }
        if i + 1 > hi {
            break;
        }
        cur = get(&d.next);
        i += 1;
    }
    match best {
        Some((b, c, s, _)) => (b, c, s),
        None => (lo, get(next), first.clone()),
    }
}
#[allow(clippy::type_complexity)]
fn balanced_chunk_run_right<X: Data>(args: &(List<InChunk<X>>, usize, usize, u64, Le<X>, Thunk<ChunkList<X>>)) -> ChunkList<X> {
    let (cell, n, best, k, le, nil) = args;
    balanced_chunk_run(&(cell.clone(), *n - *best, *k, *le, nil.clone()))
}
#[allow(clippy::type_complexity)]
fn balanced_chunk_run<X: Data>(args: &(List<InChunk<X>>, usize, u64, Le<X>, Thunk<ChunkList<X>>)) -> ChunkList<X> {
    let (xs, n, k, le, nil) = args;
    let c = xs.as_ref()?;
    if *n <= 1 {
        return if c.element.is_empty() { None } else { leaf_sorted_by(&c.symbol, &c.element, nil, *le) };
    }
    let (best, best_cell, cut) = balanced_cut(&c.next, &c.symbol, *n);
    let left = memo(cut.call(&Symbol::text("CL")), balanced_chunk_run::<X>, (xs.clone(), best, *k, *le, nil.clone()));
    // (the thunk holds n and best, as Fumola's closure does: its body computes n - best)
    let right = memo(cut.call(&Symbol::text("CR")), balanced_chunk_run_right::<X>, (best_cell, *n, best, *k, *le, nil.clone()));
    within_space(&sym!(cmerge).call(&cut), || chunk_merge_by(&(left, 0, right, 0, *k, nil.clone(), *le)))
}

// (list_tree's merge sort uses the sort's leaf and merge as they are; these name them for it, leaving the definitions
// where report 92's code page finds them)
pub(crate) fn leaf_sorted_by_for<X: Data>(name: &Symbol, elems: &InChunk<X>, nil: &Thunk<ChunkList<X>>, le: Le<X>) -> ChunkList<X> {
    leaf_sorted_by(name, elems, nil, le)
}
#[allow(clippy::type_complexity)]
#[doc(hidden)]
pub fn chunk_merge_by_for<X: Data>(args: &(ChunkList<X>, usize, ChunkList<X>, usize, u64, Thunk<ChunkList<X>>, Le<X>)) -> ChunkList<X> {
    chunk_merge_by(args)
}

// ---- the output as a level tree, and the demand (report 92, section 2.2)

fn out_leaf<X: Data>(symbol: &Symbol, chunk: &OutChunk<X>) -> Tree<OutChunk<X>> {
    cell(symbol.tag("oelement"), LevelTree::Element { symbol: symbol.clone(), element: chunk.clone() })
}

/// The level tree over a whole sorted chunk stream (Fumola: `chunkStreamTree`).
pub fn chunk_stream_tree<X: Data>(c: &ChunkList<X>) -> Option<Tree<OutChunk<X>>> {
    let cell0 = c.as_ref()?;
    let (tree, _) = chunk_tree_rec(&(force(&cell0.next), out_leaf(&cell0.name, &cell0.chunk), None));
    Some(tree)
}
#[allow(clippy::type_complexity)]
fn chunk_tree_rec<X: Data>(args: &(ChunkList<X>, Tree<OutChunk<X>>, Option<u64>)) -> (Tree<OutChunk<X>>, ChunkList<X>) {
    let (c, left, parent) = args;
    match c {
        None => (left.clone(), None),
        Some(cl) => {
            let level = cl.name.level();
            if level_lte(level, *parent) {
                let right_left = out_leaf(&cl.name, &cl.chunk);
                // (the rest forced inside the thunk, as Fumola's `force (symbol-`orec1 := thunk { chunkTreeRec(force(cell.next), ..) })`)
                let (right, next) = memo(cl.name.tag("orec1"), chunk_tree_rec_rest::<X>, (cl.clone(), right_left, Some(level)));
                let left2 = cell(cl.name.tag("obinary"), LevelTree::Binary { symbol: cl.name.clone(), level, left: left.clone(), right });
                memo(cl.name.tag("orec2"), chunk_tree_rec::<X>, (next, left2, *parent))
            } else {
                (left.clone(), c.clone())
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn chunk_tree_rec_rest<X: Data>(args: &(ChunkCell<X>, Tree<OutChunk<X>>, Option<u64>)) -> (Tree<OutChunk<X>>, ChunkList<X>) {
    // (the whole cell, as Fumola's closure holds `cell`: its body forces cell.next)
    chunk_tree_rec(&(force(&args.0.next), args.1.clone(), args.2))
}

/// How much of the sorted output a program asks for (Fumola: `Demand`), said as what it means.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Demand {
    /// the first chunk alone
    One,
    /// all of it
    All,
    /// about this fraction of the chunks
    Fraction(f64),
    /// about this many chunks
    Count(u64),
}

/// The whole level a demand stops above (Fumola: `demandLevel`): about `2^(L - k + 1)` chunks come before the first
/// above level L, so a count or a fraction (of `total` chunks) takes the L that makes that about the number asked for,
/// rounded up to a power of two. `None` for [`Demand::One`] and [`Demand::All`], which need no level.
pub fn demand_level(d: Demand, total: u64, k: u64) -> Option<u64> {
    let bound_for = |m: u64| {
        let m = m.max(1);
        let mut j = 0u64;
        let mut p = 1u64;
        while p < m {
            p *= 2;
            j += 1;
        }
        (k + j).saturating_sub(1)
    };
    match d {
        Demand::One | Demand::All => None,
        Demand::Count(m) => Some(bound_for(m)),
        Demand::Fraction(f) => Some(bound_for((f * total as f64).floor() as u64)),
    }
}

/// The level tree over what a demand asks for (Fumola: `chunkStreamTreeDemand`): the first chunk alone, the whole
/// stream, or the stream up to its first chunk above the demand's level. Where it stops depends only on the chunks'
/// own symbols, so no step carries a count an edit could change.
pub fn chunk_stream_tree_demand<X: Data>(c: &ChunkList<X>, d: Demand, total: u64, k: u64) -> Option<Tree<OutChunk<X>>> {
    match d {
        Demand::One => c.as_ref().map(|cl| out_leaf(&cl.name, &cl.chunk)),
        _ => match demand_level(d, total, k) {
            None => chunk_stream_tree(c),
            Some(l) => chunk_stream_tree_up_to_level(c, (l + 1) * LEVEL_UNIT - 1),
        },
    }
}

/// The level tree over a sorted chunk stream up to its first chunk (after the first) whose symbol's level, raw, is
/// above `l` (Fumola: `chunkStreamTreeUpToLevel`).
pub fn chunk_stream_tree_up_to_level<X: Data>(c: &ChunkList<X>, l: u64) -> Option<Tree<OutChunk<X>>> {
    let cell0 = c.as_ref()?;
    let (tree, _) = chunk_tree_rec(&(force(&cell0.next), out_leaf(&cell0.name, &cell0.chunk), Some(l)));
    Some(tree)
}

/// The elements of an output tree, in order (Fumola: `chunkTreeVals`), each cell read.
pub fn chunk_tree_vals<X: Data>(t: &Option<Tree<OutChunk<X>>>) -> Vec<X> {
    fn walk<X: Data>(t: &Tree<OutChunk<X>>, acc: &mut Vec<X>) {
        match get(t) {
            LevelTree::Empty => {}
            LevelTree::Element { element, .. } => acc.extend(element.iter().map(|(x, _)| x.clone())),
            LevelTree::Binary { left, right, .. } => {
                walk(&left, acc);
                walk(&right, acc);
            }
        }
    }
    let mut acc = Vec::new();
    if let Some(t) = t {
        walk(t, &mut acc);
    }
    acc
}

// ---- the edit (Fumola: chunkRemove)

/// Remove the element with symbol `s` from a list of input chunks (Fumola: `chunkRemove`): from its chunk; if it began
/// the chunk, the rest joins the chunk before (unless that is a placeholder's), or the chunk is renamed for its next
/// element. O(position) cells read.
pub fn chunk_remove<X: Data>(head: &Cell<List<InChunk<X>>>, s: &Symbol) {
    let mut ed = list::cursor(head.clone());
    let mut prev: Option<list::Editor<InChunk<X>>> = None;
    loop {
        let c = match get(&ed.cursor) {
            None => return,
            Some(c) => c,
        };
        if &c.symbol == s {
            let rest: Vec<(Symbol, X)> = c.element[1.min(c.element.len())..].to_vec();
            let join = match &prev {
                Some(p) => !is_sticky(&get(&p.cursor).unwrap().symbol),
                None => false,
            };
            if join {
                let p = prev.unwrap();
                let pc = get(&p.cursor).unwrap();
                let mut joined = (*pc.element).clone();
                joined.extend(rest);
                list::replace(&p, Rc::new(joined));
                list::remove(&ed);
            } else if rest.is_empty() {
                list::remove(&ed);
            } else {
                let symbol = rest[0].0.clone();
                crate::put(&ed.cursor, Some(ListCell { element: Rc::new(rest), symbol, next: c.next.clone() }));
            }
            return;
        } else if c.element.iter().any(|(t, _)| t == s) {
            let without: Vec<(Symbol, X)> = c.element.iter().filter(|(t, _)| t != s).cloned().collect();
            list::replace(&ed, Rc::new(without));
            return;
        } else {
            let n = list::next(&ed).unwrap();
            prev = Some(ed);
            ed = n;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{reset, scratch};

    fn nat_le(a: &u64, b: &u64) -> bool {
        a <= b
    }

    #[allow(clippy::type_complexity)]
    fn setup(n: u32, k: u64) -> (Vec<(Symbol, u64)>, Cell<List<InChunk<u64>>>, Thunk<ChunkList<u64>>) {
        reset();
        set_sticky_level(k + 8);
        let raw: Vec<(Symbol, u64)> = crate::random::generate_random_input(10, n).into_iter().map(|(i, x)| (Symbol::nat(i), x)).collect();
        let input = sticky_input(&raw);
        let chunks = chunk_input(&input, k);
        let head = within_space(&sym!(inputList), || cell(sym!(inputHead), list::from_iter(chunks)));
        let sorted = within_space(&sym!(mergeSort), || balanced_chunk_sort_by(&head, k, nat_le));
        (raw, head, sorted)
    }

    #[test]
    fn the_sort_sorts_and_repairs_correctly() {
        let (raw, head, sorted) = setup(3000, 4);
        let all = |s: &Thunk<ChunkList<u64>>| chunk_tree_vals(&chunk_stream_tree(&force(s)));
        let mut want: Vec<u64> = raw.iter().map(|(_, x)| *x).collect();
        want.sort();
        assert_eq!(all(&sorted), want);
        // remove some elements, each kept, and compare the repaired output with a sort from scratch
        let mut cur: Vec<(Symbol, u64)> = raw.clone();
        for p in [5usize, 777, 1500, 2999, 1] {
            let s = sticky_symbol(&raw[p].0);
            chunk_remove(&head, &s);
            cur.retain(|(t, _)| t != &raw[p].0);
            let mut w: Vec<u64> = cur.iter().map(|(_, x)| *x).collect();
            w.sort();
            assert_eq!(all(&sorted), w, "after removing position {}", p);
        }
    }

    #[test]
    fn a_demand_reaches_a_prefix() {
        let (raw, _, sorted) = setup(3000, 4);
        let mut want: Vec<u64> = raw.iter().map(|(_, x)| *x).collect();
        want.sort();
        let total = 3000 / 16;
        for d in [Demand::One, Demand::Fraction(0.1), Demand::Fraction(0.5), Demand::All] {
            let got = chunk_tree_vals(&chunk_stream_tree_demand(&force(&sorted), d, total, 4));
            assert!(!got.is_empty());
            assert_eq!(got[..], want[..got.len()], "{:?}: the prefix is the sorted output's", d);
        }
    }

    #[test]
    fn a_repair_after_a_removal_reuses_most_of_the_sort() {
        let (raw, head, sorted) = setup(3000, 4);
        let _ = chunk_tree_vals(&chunk_stream_tree(&force(&sorted)));
        let first = crate::stats();
        scratch(|| {
            crate::reset_stats();
            chunk_remove(&head, &sticky_symbol(&raw[1234].0));
            let _ = force(&sorted);
            let s = crate::stats();
            assert!(s.misses + s.reevaluations < first.misses / 4, "{:?} against a first run of {:?}", s, first);
        });
    }

    #[test]
    fn reduce_up_finds_the_minimum() {
        fn chunk_min(_: &Symbol, c: &InChunk<u64>) -> Option<u64> {
            c.iter().map(|(_, x)| *x).min()
        }
        fn min2(_: &Symbol, a: &Option<u64>, b: &Option<u64>) -> Option<u64> {
            match (a, b) {
                (None, _) => *b,
                (_, None) => *a,
                (Some(x), Some(y)) => Some(*x.min(y)),
            }
        }
        let (raw, head, _) = setup(3000, 4);
        let tree = within_space(&sym!(inputTree), || from_list(&get(&head))).unwrap();
        let got = reduce_up(&get(&tree), &None, chunk_min, min2);
        assert_eq!(got, raw.iter().map(|(_, x)| *x).min());
    }
}
