//! A list-tree incremental isomorphism (adapton-ml's `List_tree`, Fumola: `collections/listTree.fumola`).
//!
//! A list of named cells ([`list`](crate::list)) becomes a chunked level tree, and the tree becomes a list again, each
//! by a DCG: an edit to the list repairs the tree, and an edit to the tree repairs the list made from it. The tree also
//! has edits of its own, which agree with the analogous edit on the list followed by building the tree again from
//! scratch. So a program can keep its input as a tree and edit the tree directly, knowing it could always get back the
//! list the tree stands for.
//!
//! The chunked level tree of a list, from scratch:
//! - the chunks: the list cut before each element whose symbol has whole level K or above, except the first element.
//!   A chunk's head is its first element; its leaf is the cell `head-leaf` holding `Element { head, chunk }`.
//! - the tree over the chunks: the first chunk's leaf leftmost, and for each later chunk a node `head-binary` holding
//!   `Binary { symbol: head, level, left, right }`, the right side beginning with that chunk. The highest level is at
//!   the root; of equal levels, the earlier node is above (a Cartesian tree on the heads' levels).
//!
//! With K = 0 every element is a chunk of its own, and the tree is [`level_tree::from_list`]'s.
//!
//! The tree's edits ([`remove`] and [`replace`] an element, named by its symbol) put the cells a from-scratch build of
//! the edited list would hold, with the same names, and leave the rest alone. They find their place by descending from
//! the root, comparing positions in the list (`pos`, given by the caller), so no edit walks the list.
//!
//! Every function here is adapton-ml's, with the same names for its cells and thunks, the same reads and puts, in the
//! same order, so the histories agree item for item (the `listtree-*` experiments of adapton-consensus).

use std::rc::Rc;

use crate::level_tree::{self, LevelTree};
use crate::list::{List, ListCell};
use crate::{cell, get, memo, peek, put, within_space, Cell, Data, Symbol, LEVEL_UNIT};

/// A chunk: `(symbol, element)` pairs, in list order.
pub type Chunk<X> = Rc<Vec<(Symbol, X)>>;
/// A chunked level tree in a cell.
pub type Tree<X> = level_tree::Tree<Chunk<X>>;

fn boundary(k: u64, s: &Symbol) -> bool {
    s.level() >= k * LEVEL_UNIT
}
fn leaf_name(s: &Symbol) -> Symbol {
    s.tag("leaf")
}
fn binary_name(s: &Symbol) -> Symbol {
    s.tag("binary")
}
fn level_lte(level: u64, parent: Option<u64>) -> bool {
    match parent {
        None => true,
        Some(p) => level <= p,
    }
}

// ---- list to tree

/// The chunk that begins with the list cell `c`: its elements, read one cell at a time up to the next boundary (that
/// cell read too, to see where the chunk ends), and the cell after the chunk.
fn read_chunk<X: Data>(k: u64, c: &ListCell<X>) -> (Chunk<X>, Cell<List<X>>) {
    let mut acc = vec![(c.symbol.clone(), c.element.clone())];
    let mut next = c.next.clone();
    loop {
        match get(&next) {
            Some(d) if !boundary(k, &d.symbol) => {
                acc.push((d.symbol, d.element));
                next = d.next;
            }
            _ => break,
        }
    }
    (Rc::new(acc), next)
}

#[allow(clippy::type_complexity)]
type RecArgs<X> = (u64, Cell<List<X>>, Tree<X>, Option<u64>, Cell<List<X>>);

/// `level_tree::from_list_rec`, a chunk where it took an element: `left` the tree so far, the rest of the list in the
/// cell `list`; the chunks whose heads are at `parent`'s level or below join `left`, and the first above it stops.
fn from_list_rec<X: Data>(args: &RecArgs<X>) -> (Tree<X>, Cell<List<X>>) {
    let (k, list, left, parent, nil) = args;
    match get(list) {
        None => (left.clone(), nil.clone()),
        Some(c) => {
            let level = c.symbol.level();
            if level_lte(level, *parent) {
                let (chunk, rest) = read_chunk(*k, &c);
                let right_left = cell(leaf_name(&c.symbol), LevelTree::Element { symbol: c.symbol.clone(), element: chunk });
                let (right, next) = memo(c.symbol.tag("rec1"), from_list_rec::<X>, (*k, rest, right_left, Some(level), nil.clone()));
                let left2 = cell(binary_name(&c.symbol), LevelTree::Binary { symbol: c.symbol.clone(), level, left: left.clone(), right });
                memo(c.symbol.tag("rec2"), from_list_rec::<X>, (*k, next, left2, *parent, nil.clone()))
            } else {
                (left.clone(), list.clone())
            }
        }
    }
}

/// The chunked level tree of the list in the cell `head`, chunked at whole level `k` (Fumola: `fromList`).
pub fn from_list<X: Data>(k: u64, head: &Cell<List<X>>) -> Option<Tree<X>> {
    let c = get(head)?;
    // (Fumola names its nil sentinels with a quoted symbol, `` `(nilList) ``: here the text it prints as)
    let nil = cell(Symbol::text("(nilList)"), None::<ListCell<X>>);
    let (chunk, rest) = read_chunk(k, &c);
    let leaf = cell(leaf_name(&c.symbol), LevelTree::Element { symbol: c.symbol.clone(), element: chunk });
    Some(from_list_rec(&(k, rest, leaf, None, nil)).0)
}

// ---- tree to list

/// The elements of `t`, in order, followed by `rest`: a leaf's elements each get the cell after them, `symbol-out`;
/// a node's right side is made first (`symbol-toListR`), then its left side before it (`symbol-toListL`).
fn to_list_rec<X: Data>(args: &(Tree<X>, List<X>)) -> List<X> {
    let (t, rest) = args;
    match get(t) {
        LevelTree::Empty => rest.clone(),
        LevelTree::Element { element: chunk, .. } => {
            let mut acc = rest.clone();
            for (s, x) in chunk.iter().rev() {
                let next = cell(s.tag("out"), acc);
                acc = Some(ListCell { element: x.clone(), symbol: s.clone(), next });
            }
            acc
        }
        LevelTree::Binary { symbol, left, right, .. } => {
            let r = memo(symbol.tag("toListR"), to_list_rec::<X>, (right, rest.clone()));
            memo(symbol.tag("toListL"), to_list_rec::<X>, (left, r))
        }
    }
}

/// The list of a chunked level tree (Fumola: `toList`).
pub fn to_list<X: Data>(t: &Option<Tree<X>>) -> List<X> {
    match t {
        None => None,
        Some(t) => to_list_rec(&(t.clone(), None)),
    }
}

/// The elements of a list, in order, read with [`peek`] (Fumola: `List.peekVals`): for checking an output, outside the
/// semantics, so reading it records no edge and demands nothing.
pub fn peek_vals<X: Data>(l: &List<X>) -> Vec<X> {
    let mut acc = vec![];
    let mut cur = l.clone();
    while let Some(c) = cur {
        acc.push(c.element);
        cur = peek(&c.next).flatten();
    }
    acc
}

// ---- the tree's edits

/// a step down from a node: the node's cell, what it held, and the side taken
struct Step<X> {
    at: Tree<X>,
    node: LevelTree<Chunk<X>>,
    went_left: bool,
}

/// put `sub` where the last step of `path` (the nearest last) led, or in `root` when the path is empty
fn replace_child<X: Data>(root: &Cell<Option<Tree<X>>>, path: &[Step<X>], sub: Option<Tree<X>>) {
    match path.last() {
        None => put(root, sub),
        Some(Step { at, node: LevelTree::Binary { symbol, level, left, right }, went_left }) => {
            let sub = sub.expect("a node's side");
            let (left, right) = if *went_left { (sub, right.clone()) } else { (left.clone(), sub) };
            put(at, LevelTree::Binary { symbol: symbol.clone(), level: *level, left, right })
        }
        Some(_) => unreachable!(),
    }
}

/// the two sides joined, the first chunk of `r` dropped and `tail` (what remains of it) appended to the last chunk of
/// `l`; of two nodes the higher level is above, the earlier (in `l`) of equal levels; the cell of the result
fn join<X: Data>(l: &Tree<X>, r: &Tree<X>, tail: &[(Symbol, X)]) -> Tree<X> {
    // (adapton-ml matches on the pair `(get l, get r)`, which ocamlopt compiles without a tuple, reading `l` first:
    // its history, the standard's, shows that order, unlike a tuple built for its own sake, whose parts OCaml
    // evaluates right to left)
    let ln = get(l);
    let rn = get(r);
    match (ln, rn) {
        (LevelTree::Element { symbol: h, element: a }, LevelTree::Element { .. }) => {
            let mut a = (*a).clone();
            a.extend_from_slice(tail);
            put(l, LevelTree::Element { symbol: h, element: Rc::new(a) });
            l.clone()
        }
        (LevelTree::Binary { symbol, level, left, right: xr }, rn)
            if match rn {
                LevelTree::Binary { level: yl, .. } => level >= yl,
                _ => true,
            } =>
        {
            let right = join(&xr, r, tail);
            put(l, LevelTree::Binary { symbol, level, left, right });
            l.clone()
        }
        (_, LevelTree::Binary { symbol, level, left: yl, right }) => {
            let left = join(l, &yl, tail);
            put(r, LevelTree::Binary { symbol, level, left, right });
            r.clone()
        }
        _ => unreachable!(),
    }
}

/// the cells of the first chunk of `t`
fn first_chunk<X: Data>(t: &Tree<X>) -> Chunk<X> {
    match get(t) {
        LevelTree::Element { element: c, .. } => c,
        LevelTree::Binary { left, .. } => first_chunk(&left),
        LevelTree::Empty => Rc::new(vec![]),
    }
}

/// Remove the element named `s` from the tree in `root` (Fumola: `ListTree.remove`), as removing it from the list and
/// building the tree again would leave it. `pos` gives each symbol's position in the list; a new leaf (when `s` heads
/// the first chunk) is made within `space`, the space the tree was built in.
pub fn remove<X: Data>(pos: &dyn Fn(&Symbol) -> usize, space: &Symbol, root: &Cell<Option<Tree<X>>>, s: &Symbol) {
    let ps = pos(s);
    let mut t = match get(root) {
        None => return,
        Some(t) => t,
    };
    let mut path: Vec<Step<X>> = vec![];
    loop {
        let node = get(&t);
        match &node {
            LevelTree::Binary { symbol, left, right, .. } if symbol == s => {
                // s heads a chunk after the first: its node goes, and the rest of its chunk joins the chunk before
                let tail = first_chunk(right);
                let joined = join(left, right, &tail[1..]);
                return replace_child(root, &path, Some(joined));
            }
            LevelTree::Binary { symbol, left, right, .. } => {
                let went_left = ps < pos(symbol);
                let next = if went_left { left.clone() } else { right.clone() };
                path.push(Step { at: t, node: node.clone(), went_left });
                t = next;
            }
            LevelTree::Element { symbol: h, element: chunk } => {
                if h != s {
                    let kept: Vec<(Symbol, X)> = chunk.iter().filter(|(t, _)| t != s).cloned().collect();
                    put(&t, LevelTree::Element { symbol: h.clone(), element: Rc::new(kept) });
                } else if chunk.len() > 1 {
                    // s heads the first chunk: the chunk is named for its next element now
                    let e = chunk[1].0.clone();
                    let rest = Rc::new(chunk[1..].to_vec());
                    let leaf = within_space(space, || cell(leaf_name(&e), LevelTree::Element { symbol: e.clone(), element: rest }));
                    replace_child(root, &path, Some(leaf));
                } else {
                    // s was the first chunk, alone: the next chunk is first now, and its node goes
                    match path.split_last() {
                        None => put(root, None),
                        Some((Step { node: LevelTree::Binary { right, .. }, .. }, up)) => replace_child(root, up, Some(right.clone())),
                        Some(_) => unreachable!(),
                    }
                }
                return;
            }
            LevelTree::Empty => return,
        }
    }
}

/// Replace the element named `s` in the tree in `root` with `x` (Fumola: `ListTree.replace`).
pub fn replace<X: Data>(pos: &dyn Fn(&Symbol) -> usize, root: &Cell<Option<Tree<X>>>, s: &Symbol, x: X) {
    let ps = pos(s);
    let mut t = match get(root) {
        None => return,
        Some(t) => t,
    };
    loop {
        match get(&t) {
            LevelTree::Binary { symbol, left, right, .. } => t = if ps < pos(&symbol) { left } else { right },
            LevelTree::Element { symbol: h, element: chunk } => {
                let c: Vec<(Symbol, X)> = chunk.iter().map(|(t, y)| (t.clone(), if t == s { x.clone() } else { y.clone() })).collect();
                return put(&t, LevelTree::Element { symbol: h, element: Rc::new(c) });
            }
            LevelTree::Empty => return,
        }
    }
}

// ---- from scratch, for checks: no graph

fn leaf_text<X>(show: &dyn Fn(&X) -> String, c: &[(Symbol, X)]) -> String {
    let items: Vec<String> = c.iter().map(|(s, x)| format!("{}={}", s, show(x))).collect();
    format!("{{{}}}", items.join(","))
}

/// The tree's shape and contents as text, read with [`peek`] (no edges): `(left head right)`, a leaf `{s=x,..}`. For
/// tests: comparing it with [`scratch_text`] checks the incremental tree against a build from scratch.
pub fn peek_text<X: Data>(show: &dyn Fn(&X) -> String, t: &Tree<X>) -> String {
    match peek(t) {
        Some(LevelTree::Element { element: c, .. }) => leaf_text(show, &c),
        Some(LevelTree::Binary { symbol, left, right, .. }) => format!("({} {} {})", peek_text(show, &left), symbol, peek_text(show, &right)),
        Some(LevelTree::Empty) => "{}".into(),
        None => "?".into(),
    }
}

/// The same text for the chunked level tree of `items` at whole level `k`, computed directly from the definition.
pub fn scratch_text<X>(show: &dyn Fn(&X) -> String, k: u64, items: &[(Symbol, X)]) -> String {
    if items.is_empty() {
        return "-".into();
    }
    // the chunks
    let mut starts = vec![0];
    for (i, (s, _)) in items.iter().enumerate().skip(1) {
        if boundary(k, s) {
            starts.push(i);
        }
    }
    let chunks: Vec<&[(Symbol, X)]> = (0..starts.len()).map(|j| &items[starts[j]..*starts.get(j + 1).unwrap_or(&items.len())]).collect();
    // the tree over chunks lo..=hi: the highest head among lo+1..=hi at the root, the earliest of equal levels
    fn tree<X>(show: &dyn Fn(&X) -> String, chunks: &[&[(Symbol, X)]], lo: usize, hi: usize) -> String {
        if lo == hi {
            return leaf_text(show, chunks[lo]);
        }
        let mut best = lo + 1;
        for j in lo + 2..=hi {
            if chunks[j][0].0.level() > chunks[best][0].0.level() {
                best = j;
            }
        }
        format!("({} {} {})", tree(show, chunks, lo, best - 1), chunks[best][0].0, tree(show, chunks, best, hi))
    }
    tree(show, &chunks, 0, chunks.len() - 1)
}
