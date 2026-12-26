//! Loops as level trees (adapton-ml's `Loop`, with the same names, shapes and order of operations).
//!
//! A sequence of steps, each with a symbol, expanded into a balanced tree of thunks whose shape the symbols' levels
//! determine, as a level tree's ([`level_tree`](crate::level_tree)). A change to one step is then repaired along its
//! own path to the root, O(log n) thunks, not by walking every step again.
//!
//! A loop passes a value from each step to the next, as a fold does, by **destination passing**: step `i` reads the
//! value before it from a cell (the previous step's destination, or the initial value's), and puts its own into a cell
//! named by its symbol. It returns nothing, so no edge depends on a step's result: what a later step depends on is its
//! get of that cell, which signals only when the value put really changed (a put of an equal value is matched and
//! signals nothing). The tree's thunks force their left subtree, their own chunk, then their right subtree, so the
//! steps run in order and every value is put before the next step reads it.
//!
//! **Chunks:** with `k`, the steps are grouped into chunks, a new chunk starting at each step whose symbol has whole
//! level `k` or above (as the merge sort's chunks are cut), about `2^k` steps each. A chunk is one thunk that runs its
//! steps in order, each still putting its own destination, and the tree is over the chunks. `k = 0`: every step its
//! own chunk.
//!
//! **Names,** within the loop's name `n`, for a chunk whose first step has symbol `s`: its thunk `n(s-step)`, its tree
//! node `n(s-node)`; for each step with symbol `s`, its destination `n(s-value)`; the initial value's cell `n(init)`.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::{cell, cell_at, force, get, put, thunk, Cell, Data, Symbol, Thunk};

/// A step: from the cell holding the value before it, its symbol and its input, the value after it.
pub type StepFn<X, S> = fn(&Cell<S>, &Symbol, &X) -> S;

/// A step function as a thunk's argument: compared, as a thunk's own function is, by address.
pub struct StepPtr<X, S>(pub StepFn<X, S>);
impl<X, S> Clone for StepPtr<X, S> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<X, S> Copy for StepPtr<X, S> {}
impl<X, S> PartialEq for StepPtr<X, S> {
    fn eq(&self, other: &Self) -> bool {
        (self.0 as *const ()) == (other.0 as *const ())
    }
}
impl<X, S> Eq for StepPtr<X, S> {}
impl<X, S> Hash for StepPtr<X, S> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (self.0 as *const () as usize).hash(state)
    }
}
impl<X, S> fmt::Debug for StepPtr<X, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<step>")
    }
}

/// A loop over steps with inputs `X`, passing values `S`.
pub struct Loop<X, S> {
    name: Symbol,
    symbols: Vec<Symbol>,
    /// (each shared by the loop and its chunk's thunk, not copied into the thunk: an `Rc` prints, compares and hashes
    /// as what it holds, so the thunk is the same thunk as before, and the history the same)
    inputs: Vec<Rc<X>>,
    values: Vec<Cell<S>>,
    init: Cell<S>,
    chunks: Vec<(usize, usize)>,
    chunk_of: Vec<usize>,
    root: Option<Thunk<()>>,
    f: StepPtr<X, S>,
}

/// A chunk's thunk's name, `n(s-step)`.
pub fn step_name(name: &Symbol, s: &Symbol) -> Symbol {
    name.call(&s.tag("step"))
}
/// A step's destination's name, `n(s-value)`.
pub fn value_name(name: &Symbol, s: &Symbol) -> Symbol {
    name.call(&s.tag("value"))
}
/// A tree node's name, `n(s-node)`.
pub fn node_name(name: &Symbol, s: &Symbol) -> Symbol {
    name.call(&s.tag("node"))
}

type ChunkArgs<X, S> = (StepPtr<X, S>, Cell<S>, Vec<(Symbol, Rc<X>, Cell<S>)>);

// a chunk: each of its steps in order, its value from the one before, put in its destination
fn run_chunk<X: Data, S: Data>(args: &ChunkArgs<X, S>) {
    let (f, before, steps) = args;
    let mut before = before.clone();
    for (s, x, dest) in steps {
        let v = (f.0)(&before, s, x);
        put(dest, v);
        before = dest.clone();
    }
}

type NodeArgs = (Option<Thunk<()>>, Thunk<()>, Option<Thunk<()>>);

// a tree node: its left subtree, its chunk, its right subtree, in that order
fn run_node(args: &NodeArgs) {
    let (l, chunk, r) = args;
    if let Some(l) = l {
        force(l);
    }
    force(chunk);
    if let Some(r) = r {
        force(r);
    }
}

impl<X: Data, S: Data> Loop<X, S> {
    fn chunk_thunk(&self, c: usize) -> Thunk<()> {
        let (first, stop) = self.chunks[c];
        let before = if first == 0 { self.init.clone() } else { self.values[first - 1].clone() };
        let steps = (first..stop).map(|j| (self.symbols[j].clone(), self.inputs[j].clone(), self.values[j].clone())).collect();
        thunk(step_name(&self.name, &self.symbols[first]), run_chunk::<X, S>, (self.f, before, steps))
    }

    // in each range of chunks, the chunk whose first symbol has the highest level (the first, on a tie) splits it
    fn tree(&self, thunks: &[Thunk<()>], lo: usize, hi: usize) -> Option<Thunk<()>> {
        if lo >= hi {
            return None;
        }
        let level = |c: usize| self.symbols[self.chunks[c].0].level();
        let mut split = lo;
        for c in lo + 1..hi {
            if level(c) > level(split) {
                split = c;
            }
        }
        let l = self.tree(thunks, lo, split);
        let r = self.tree(thunks, split + 1, hi);
        Some(thunk(node_name(&self.name, &self.symbols[self.chunks[split].0]), run_node, (l, thunks[split].clone(), r)))
    }

    /// The loop named `name` over `items`, each a step's symbol and input, from the initial value `init`, step `i`
    /// computing `f(before, s, x)` from the cell `before` holding the value before it; chunked at whole level `k` (0: a
    /// chunk a step). It puts the initial value's cell and every thunk; nothing runs until [`run`](Loop::run). `f`
    /// should be a plain function, so that its thunks are the same across a re-run.
    pub fn new(name: Symbol, k: u64, items: Vec<(Symbol, X)>, init: S, f: StepFn<X, S>) -> Loop<X, S> {
        let n = items.len();
        let (symbols, inputs): (Vec<Symbol>, Vec<Rc<X>>) = items.into_iter().map(|(s, x)| (s, Rc::new(x))).unzip();
        let values = symbols.iter().map(|s| cell_at(value_name(&name, s))).collect();
        let init = cell(name.call(&Symbol::text("init")), init);
        let starts: Vec<usize> = (0..n).filter(|&i| i == 0 || symbols[i].whole_level() >= k).collect();
        let chunks: Vec<(usize, usize)> = starts.iter().enumerate().map(|(c, &a)| (a, starts.get(c + 1).copied().unwrap_or(n))).collect();
        let mut chunk_of = vec![0; n];
        for (c, &(a, b)) in chunks.iter().enumerate() {
            for x in chunk_of.iter_mut().take(b).skip(a) {
                *x = c;
            }
        }
        let mut lp = Loop { name, symbols, inputs, values, init, chunks, chunk_of, root: None, f: StepPtr(f) };
        let thunks: Vec<Thunk<()>> = (0..lp.chunks.len()).map(|c| lp.chunk_thunk(c)).collect();
        lp.root = lp.tree(&thunks, 0, lp.chunks.len());
        lp
    }

    /// The stable traversal root, absent for an empty loop. Observing this
    /// thunk maintains the step destinations across replacements without
    /// reading the last destination or materializing any client output.
    pub fn root(&self) -> Option<&Thunk<()>> {
        self.root.as_ref()
    }

    /// Bring the loop up to date (the first time, run every step in order; after a change, repair the paths the change
    /// marked) and return the last value.
    pub fn run(&self) -> S {
        if let Some(r) = &self.root {
            force(r);
        }
        get(self.values.last().unwrap_or(&self.init))
    }

    /// Give step `i` a new input; [`run`](Loop::run) then repairs from it (its whole chunk re-runs).
    pub fn replace(&mut self, i: usize, x: X) {
        self.inputs[i] = Rc::new(x);
        self.chunk_thunk(self.chunk_of[i]);
    }

    /// The cell holding the value after step `i`.
    pub fn value_after(&self, i: usize) -> &Cell<S> {
        &self.values[i]
    }

    /// The number of chunks.
    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }
}
