//! # adapton_rs: Adapton as a Rust library
//!
//! Incremental computation with **named cells and thunks** in a **demanded computation graph** (DCG), the model of
//! [Adapton](http://adapton.org) as [Fumola](https://github.com/Adapton/fumola) has it, for programs written in plain
//! Rust, over plain Rust data.
//!
//! A program puts values into named [`Cell`]s and suspends computations as named [`Thunk`]s. Forcing a thunk runs it
//! and records what it read (cells it [`get`]s, thunks it [`force`]s) as edges of the graph. Changing a cell later
//! marks the edges that read it; forcing again *repairs*: it reruns only the thunks whose inputs really changed, and
//! reuses every other result. Names make reuse survive edits: a thunk put again under the same name, with the same
//! function and equal arguments, is the same thunk, and keeps its result.
//!
//! ## Fumola's primitives, in Rust
//!
//! | Fumola | adapton_rs |
//! |---|---|
//! | `` `name ``, `3`, `s(t)`, `` s-`tag `` | [`sym!`]`(name)`, [`Symbol::nat`]`(3)`, [`s.call(&t)`](Symbol::call), [`s.tag("tag")`](Symbol::tag) |
//! | `name := value` (a cell) | [`cell`]`(name, value)` |
//! | `@c` (read a cell) | [`get`]`(&c)` |
//! | `E[@c]`, `E[force t]` (a part: a field, an element, a key's value) | [`get_at`]`(&c, &p)`, [`force_at`]`(&t, &p)`, `p` a [`proj::Proj`] |
//! | `c := value` (a put through a pointer) | [`put`]`(&c, value)` |
//! | `name := thunk { body }` | [`thunk`]`(name, f, args)` |
//! | `force t` | [`force`]`(&t)` |
//! | `force (name := thunk { body })` | [`memo`]`(name, f, args)` |
//! | `do within space s { .. }` | [`within_space`]`(&s, \|\| ..)` |
//! | `A.peek`, `A.poke` (untracked) | [`peek`], [`poke`] |
//! | `A.scratch(thunk { .. })` | [`scratch`]`(\|\| ..)` |
//! | `A.reset()` | [`reset`]`()` |
//! | `prim "symbolLevel" s` | [`s.level()`](Symbol::level) |
//!
//! Two differences from Fumola follow from Rust:
//!
//! - **Rust data instead of Fumola values.** A cell holds, and a thunk returns, any type that is [`Data`]: `Clone +
//!   Debug + Eq + Hash + 'static`. `Eq` is how the graph tells a changed value from an unchanged one.
//! - **A thunk is a function and its arguments**, not a closure: [`thunk`]`(name, f, args)` with `f: fn(&A) -> T`.
//!   Rust closures cannot be compared, and a put must compare the thunk it puts with the one already under the name
//!   (Fumola compares closures, body and captured environment). The arguments play the environment's part, and must
//!   be `Data` too; a function pointer compares by address.
//!
//! ```
//! use adapton_rs::*;
//! fn double(c: &Cell<u64>) -> u64 { 2 * get(c) }
//!
//! reset();
//! let c = cell(sym!(input), 21);
//! let t = thunk(sym!(double), double, c.clone());
//! assert_eq!(force(&t), 42);
//! put(&c, 50);
//! assert_eq!(force(&t), 100);   // repaired: the edge to `input` was marked when it changed
//! assert_eq!(force(&t), 100);   // reused: nothing changed
//! ```
//!
//! ## Semantics
//!
//! The graph keeps, for each name, the newest node only (cell value, or thunk with its cached result and *trace*, the
//! edges it recorded, in order), and for each node the edges that read it. Changing a cell *signals*: every edge that
//! reads it is marked, and so are the edges that read those edges' sources, transitively. Forcing a thunk with a result
//! walks its trace in order (Algorithm 1 of Hammer et al., *Incremental computation with names*, OOPSLA 2015, as
//! Fumola implements it): an unmarked edge is clean; a marked read compares the cell's value now with the value seen;
//! a marked force repairs its target first and compares results. If every edge holds, the cached result is the answer;
//! the first that does not makes the thunk run again, its old trace removed. This is Fumola's *performance mode*:
//! no history is kept, a node's older versions are not, and a replaced thunk's trace leaves the graph with it.
//!
//! **History mode** (`ADAPTON_HISTORY=1`, or [`set_history_mode`]) is Fumola's default mode: the graph keeps a replaced
//! thunk's trace, as Fumola keeps every version; every top-level edge and allocation stays; a put that would use one
//! name for two things within one evaluation panics (Nominal Adapton's double use); and the engine keeps a
//! [`history()`] (module [`history`](mod@history)): every event, node version and edge, with Fumola's meta-times, node ids and edge
//! ids, so that the same program logs the same history here as in Fumola (and in adapton-ml), up to how values and
//! thunk bodies print. [`history::into_json`] writes it in the JSON Fumola's `IntoJSON` writes.
//!
//! The engine is per thread ([`reset`] starts it afresh). Everything is single-threaded, as Fumola's is.
//!
//! ## Collections
//!
//! [`list`] (cells linked by name, with an editor) and [`level_tree`] (Pugh and Teitelbaum's level trees, the chunked
//! merge sort with lazy merges, and demand stopped at a level boundary) are Fumola's `List` and `levelTree`, ported
//! to this API with the same shapes and the same costs: what is constant, linear or logarithmic there is here.
//! [`hash_trie`] (maps from symbols whose lookups are projected gets) and [`loops`] (a level tree of thunks passing a
//! value from step to step by destination) are adapton-ml's `Hash_trie` and `Loop`, ported with the same names, shapes
//! and order of puts, for the consensus's `typecheck` experiment. [`list_tree`] (a list of named cells as a chunked
//! level tree, and that tree as the merge sort's output tree, each a DCG, with edits on the tree itself) is adapton-ml's `List_tree`, ported the
//! same way, for the consensus's `listtree-*` experiments.
#![warn(missing_docs)]   // (every public item documented: CI's clippy -D warnings keeps it at 100%)

use std::any::Any;
use std::cell::RefCell;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::rc::Rc;

mod symbol;
pub use symbol::{geometric_pack, Kind, Symbol, LEVEL_UNIT};

pub mod counters;
pub mod history;
mod checkpoint;
pub use checkpoint::checkpoint;
pub mod level_tree;
pub mod hash_trie;
pub mod list;
pub mod list_tree;
pub mod loops;
pub mod proj;
pub mod random;
pub mod standing;

/// What the graph can hold: a cell's value, a thunk's result, a thunk's arguments. Implemented for every type with
/// these traits. `Eq` decides whether a value changed; `Hash` and `Debug` serve keys and introspection.
pub trait Data: Clone + fmt::Debug + Eq + Hash + 'static {}
impl<T: Clone + fmt::Debug + Eq + Hash + 'static> Data for T {}

// ---- values, type-erased

trait DynVal {
    fn any(&self) -> &dyn Any;
    fn eq_dyn(&self, other: &dyn DynVal) -> bool;
    fn hash_dyn(&self, state: &mut dyn Hasher);
    fn debug(&self) -> String;
}
impl<T: Data> DynVal for T {
    fn any(&self) -> &dyn Any {
        self
    }
    fn eq_dyn(&self, other: &dyn DynVal) -> bool {
        other.any().downcast_ref::<T>().is_some_and(|o| o == self)
    }
    fn hash_dyn(&self, mut state: &mut dyn Hasher) {
        self.hash(&mut state)
    }
    fn debug(&self) -> String {
        format!("{:?}", self)
    }
}
type Val = Rc<dyn DynVal>;

fn downcast<T: Data>(v: &Val, what: &str, name: &Symbol) -> T {
    match v.any().downcast_ref::<T>() {
        Some(x) => x.clone(),
        None => panic!("adapton_rs: {} `{}` holds a {}, not a {}", what, name, v.debug(), std::any::type_name::<T>()),
    }
}

// ---- thunk bodies: a function pointer and its arguments

trait Body {
    fn run(&self) -> Val;
    fn same(&self, other: &dyn Body) -> bool;
    fn any(&self) -> &dyn Any;
    /// (history) the body as text: its arguments, as `Debug` prints them (a function pointer prints no name)
    fn show(&self) -> String;
}
struct FnBody<A: Data, T: Data> {
    f: fn(&A) -> T,
    args: A,
}
impl<A: Data, T: Data> Body for FnBody<A, T> {
    fn run(&self) -> Val {
        Rc::new((self.f)(&self.args))
    }
    fn same(&self, other: &dyn Body) -> bool {
        other
            .any()
            .downcast_ref::<FnBody<A, T>>()
            .is_some_and(|o| (o.f as *const ()) == (self.f as *const ()) && o.args == self.args)
    }
    fn any(&self) -> &dyn Any {
        self
    }
    fn show(&self) -> String {
        format!("{:?}", self.args)
    }
}

// ---- the graph: slots and edges in arenas, pointing at one another by index (adapton-ml's graph by pointer, after
// Jane Street's Incremental). A name is looked up once, to find its slot; from there an edge reaches its target's slot
// and its source's, a slot its readers, a thunk its trace, all by index. No edge is looked up by its id.

type EdgeId = u64;
/// The first edge's id, as Fumola's.
const FIRST_EDGE_ID: EdgeId = 1001;

/// A slot's index in the engine's arena of slots.
type SlotId = u32;
/// The top level, as an edge's source: no slot.
const TOP: SlotId = u32::MAX;

/// An edge's place in the engine's arena of edges, and the generation it was made in: a removed edge's place is used
/// again (in performance mode) by a later edge, of a later generation, so a reference kept to the removed edge (in a
/// reader list, a trace, a frame) no longer finds it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct ERef {
    idx: u32,
    gen: u32,
}
/// No edge.
const NO_EDGE: ERef = ERef { idx: u32::MAX, gen: 0 };

/// A projection on an edge (module [`proj`]): the path, and how to apply it to the type-erased value the edge's
/// target holds (a function pointer made where that type was known).
#[derive(Clone)]
struct Projected {
    path: proj::Proj,
    apply: fn(&Val, &proj::Proj) -> Option<Val>,
}
thread_local! {
    /// the projections made so far whose paths are short runs of fields and indices (a hash trie's branch, a tuple's
    /// component), each made once and shared by every edge that projects it: by the type's function and the path packed
    /// in a word
    static PROJECTED: RefCell<ProjectedTable> = RefCell::new(Default::default());
}
/// The projections made so far, by their type's projecting function and their packed path.
type ProjectedTable = std::collections::HashMap<(usize, u64), Rc<Projected>, std::hash::BuildHasherDefault<FxHasher>>;
/// FxHash (rustc's): a multiply and a rotate a word, for the projections' table, whose keys are two words
#[derive(Default)]
struct FxHasher(u64);
impl Hasher for FxHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.write_u64(*b as u64);
        }
    }
}
impl Projected {
    fn of<T: proj::Project>(p: &proj::Proj) -> Option<Rc<Projected>> {
        if p.is_none() {
            return None;
        }
        let apply: fn(&Val, &proj::Proj) -> Option<Val> = proj::apply_val::<T>;
        // (the path packed 16 bits a step, a step's kind in the top bit: up to 4 steps, each a field or index below 2^15)
        let mut key = 0u64;
        let packed = p.0.len() <= 4
            && p.0.iter().all(|s| {
                let (kind, i) = match s {
                    proj::Step::Field(i) => (0u64, *i),
                    proj::Step::Index(i) => (1u64, *i),
                    _ => return false,
                };
                key = (key << 16) | (kind << 15) | (i as u64 + 1);
                i < (1 << 15) - 1
            });
        if !packed {
            return Some(Rc::new(Projected { path: p.clone(), apply }));
        }
        Some(PROJECTED.with(|c| {
            c.borrow_mut().entry((apply as usize, key)).or_insert_with(|| Rc::new(Projected { path: p.clone(), apply })).clone()
        }))
    }
}
/// The part of `v` an edge with this projection sees: all of it without one; `None` when `v` has no such part.
fn projected(p: &Option<Rc<Projected>>, v: &Val) -> Option<Val> {
    match p {
        None => Some(v.clone()),
        Some(p) => (p.apply)(v, &p.path),
    }
}

#[derive(Clone)]
enum Action {
    /// a cell read, with the value seen, projected (no projection: all of it)
    Get(Val, Option<Rc<Projected>>),
    /// a thunk forced, with the result seen, projected (`None` while the force is under way: Fumola's `ForceBegin`)
    Force(Option<Val>, Option<Rc<Projected>>),
    /// an allocation: a put under this name, with what it put (Fumola's `Action::Put`)
    Put(Alloc),
}

/// What a put allocated: a cell's value, or a thunk's body and space.
#[derive(Clone)]
enum Alloc {
    Cell(Val),
    Thunk(Rc<dyn Body>, Option<Symbol>),
}
impl Alloc {
    fn of(node: &Node) -> Alloc {
        match node {
            Node::Cell(v) => Alloc::Cell(v.clone()),
            Node::Thunk(t) => Alloc::Thunk(t.body.clone(), t.space.clone()),
        }
    }
    fn same(&self, node: &Node) -> bool {
        match (self, node) {
            (Alloc::Cell(a), Node::Cell(b)) => a.eq_dyn(&**b),
            (Alloc::Thunk(b, s), Node::Thunk(t)) => s == &t.space && b.same(&*t.body),
            _ => false,
        }
    }
    fn show(&self) -> String {
        match self {
            Alloc::Cell(v) => v.debug(),
            Alloc::Thunk(b, _) => b.show(),
        }
    }
}

thread_local! {
    /// (history mode) set by `set_history_mode`; else ADAPTON_HISTORY=1 says, read once per thread
    static HISTORY: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    /// whether the statistics (and [`counters`]) are counted: in every mode but [`Mode::Timing`]
    static COUNTING: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// The engine's mode (adapton-ml's `Engine.mode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    /// For timing alone: no history, and no counts either (the statistics and [`counters`] stay at zero), so a time
    /// measured in it includes no counting.
    Timing,
    /// No history; the statistics counted (puts, gets, forces, misses, re-evaluations, reuses). The default.
    Performance,
    /// The statistics and the whole history, for the standard (the default when ADAPTON_HISTORY=1).
    History,
}

/// Choose the engine's mode for this thread, and start the engine afresh in it ([`reset`]).
pub fn set_mode(m: Mode) {
    set_history_mode(m == Mode::History);
    COUNTING.with(|c| c.set(m != Mode::Timing));
}

/// Whether the statistics are counted: in every mode but [`Mode::Timing`].
pub fn counting() -> bool {
    COUNTING.with(|c| c.get())
}
fn history_env() -> bool {
    HISTORY.with(|h| match h.get() {
        Some(on) => on,
        None => {
            let on = std::env::var("ADAPTON_HISTORY").is_ok_and(|v| v == "1");
            h.set(Some(on));
            on
        }
    })
}

#[derive(Clone)]
struct Edge {
    /// the generation of the edge in this place of the arena (see [`ERef`])
    gen: u32,
    /// in the graph; false once removed (a `RemoveEdge` event)
    live: bool,
    /// (performance mode) out of the graph but pending reuse: of the previous trace of a thunk now re-evaluating. Kept
    /// in its target's readers (not live), it is taken up again, as it is, if the new evaluation reads the same target
    /// at the same point; else it ends removed.
    pending: bool,
    /// marked by a change upstream; cleared when a repair finds the value seen still holds
    signaled: bool,
    /// the thunk whose trace this edge is in; [`TOP`] for the top level, outside every thunk
    source: SlotId,
    target: SlotId,
    action: Action,
}

/// (history) what only history mode logs of an edge: kept apart (in `Engine::hist`, beside the edge's place), so that
/// an edge in performance mode is 48 bytes
#[derive(Clone)]
struct EdgeHist {
    /// its id, as Fumola numbers edges
    id: EdgeId,
    /// the meta-time of its source thunk's version (0 for the top level)
    source_meta: u64,
    /// the meta-time of the access; for an allocation, of the version it made or matched
    target_meta: u64,
    /// when it began and ended: equal, but for a completed force
    meta_times: (u64, u64),
}

#[derive(Clone)]
struct ThunkNode {
    body: Rc<dyn Body>,
    space: Option<Symbol>,
    result: Option<Val>,
    trace: Rc<[ERef]>,
}

#[derive(Clone)]
enum Node {
    Cell(Val),
    Thunk(ThunkNode),
}

/// The edges that read a slot, in the order made. Most slots have one or two (the put that made the node, and one get
/// or force of it): the first two are held in place, so those slots allocate no vector.
#[derive(Clone)]
struct Readers {
    /// the first two, filled from the front; [`NO_EDGE`] where there is none
    head: [ERef; 2],
    /// the third on (empty unless `head` is full)
    rest: Vec<ERef>,
}
impl Readers {
    fn new() -> Readers {
        Readers { head: [NO_EDGE; 2], rest: vec![] }
    }
    fn len(&self) -> usize {
        self.head.iter().filter(|r| **r != NO_EDGE).count() + self.rest.len()
    }
    /// the `i`th, for `i` below [`len`](Readers::len)
    fn get(&self, i: usize) -> ERef {
        if i < 2 {
            self.head[i]
        } else {
            self.rest[i - 2]
        }
    }
    fn push(&mut self, r: ERef) {
        match self.head.iter_mut().find(|h| **h == NO_EDGE) {
            Some(h) => *h = r,
            None => self.rest.push(r),
        }
    }
    fn iter(&self) -> impl Iterator<Item = ERef> + '_ {
        self.head.iter().chain(self.rest.iter()).copied().filter(|r| *r != NO_EDGE)
    }
    /// only those `keep` says, in the same order
    fn retain(&mut self, mut keep: impl FnMut(ERef) -> bool) {
        let mut kept = 0;
        for i in 0..2 {
            let r = std::mem::replace(&mut self.head[i], NO_EDGE);
            if r != NO_EDGE && keep(r) {
                self.head[kept] = r;
                kept += 1;
            }
        }
        self.rest.retain(|r| keep(*r));
        let up = (2 - kept).min(self.rest.len());
        for r in self.rest.drain(..up) {
            self.head[kept] = r;
            kept += 1;
        }
    }
}

/// A name's place in the graph: what it holds now, and every edge that reads it, in the order made (some of them
/// removed, `dead` of them, dropped once they are half).
#[derive(Clone)]
struct Slot {
    name: Symbol,
    /// `None` only before the first put
    node: Option<Node>,
    readers: Readers,
    dead: u32,
}

/// (history) what only history mode logs of a slot: kept apart (in `Engine::shist`, beside the slot's index)
#[derive(Clone, Default)]
struct SlotHist {
    /// the meta-time of the name's newest version (0 before one)
    version: u64,
    /// the meta-time its thunk's result was made at
    result_meta: u64,
}

#[derive(Clone)]
struct Frame {
    node: SlotId,
    /// (history) the meta-time of the version being evaluated
    version: u64,
    /// (history) the meta-time the evaluation began at
    meta_begin: u64,
    /// where its edges begin in `Engine::trace_buf`: they are `trace_buf[fstart..]`
    fstart: usize,
    saved_space: Option<Symbol>,
    /// (performance mode) its previous trace, its edges pending reuse
    old: Rc<[ERef]>,
    /// the next of `old` to try
    opos: usize,
}

/// The hasher of the table from names to slots: a symbol carries its hash (SipHash over its printed form, made once),
/// which `Symbol`'s `Hash` writes as one `u64`; that is the table's hash, with no second SipHash over it.
#[derive(Default)]
struct SymHasher(u64);
impl Hasher for SymHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = n;
    }
    fn write(&mut self, bytes: &[u8]) {
        // (not used by `Symbol`; FxHash's step, should anything else ever be hashed here)
        for b in bytes {
            self.0 = (self.0.rotate_left(5) ^ *b as u64).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
        }
    }
}
type SlotIndex = std::collections::HashMap<Symbol, SlotId, std::hash::BuildHasherDefault<SymHasher>>;

/// The engine's state. [`scratch`] copies it, and puts the copy back after.
#[derive(Clone)]
struct Engine {
    session: Rc<()>,
    slots: Vec<Slot>,
    /// (history) each slot's history-only fields, by its index
    shist: Vec<SlotHist>,
    /// each name's slot
    index: SlotIndex,
    edges: Vec<Edge>,
    /// (history) each edge's history-only fields, by its place (history mode uses no place twice)
    hist: Vec<EdgeHist>,
    /// (performance mode) the places of removed edges, to be used again
    free: Vec<u32>,
    /// slots holding a node
    nodes: usize,
    /// live edges
    live_edges: usize,
    next_edge: EdgeId,
    stack: Vec<Frame>,
    /// the running thunks' edges so far, as a stack: each frame's from its `fstart` on, the innermost frame's last (a
    /// thunk's trace is copied out of it when its evaluation ends: no vector per evaluation, grown and dropped)
    trace_buf: Vec<ERef>,
    space: Option<Symbol>,
    /// the trace of a thunk not yet run: one, shared by every such thunk (a thunk put allocates none)
    no_trace: Rc<[ERef]>,
    /// the meta-time: one more at each put, poke, get, force, end of an evaluation and re-evaluation, as Fumola's
    meta: u64,
    /// history mode, fixed at [`reset`]
    history_on: bool,
    /// (history) the log
    history: history::History,
    baselines: std::collections::HashMap<SlotId, checkpoint::Baseline>,
}
impl Default for Engine {
    fn default() -> Engine {
        Engine {
            session: Rc::new(()),
            slots: vec![],
            shist: vec![],
            index: SlotIndex::default(),
            edges: vec![],
            hist: vec![],
            free: vec![],
            nodes: 0,
            live_edges: 0,
            next_edge: FIRST_EDGE_ID,
            stack: vec![],
            trace_buf: vec![],
            space: None,
            no_trace: Rc::new([]),
            meta: 0,
            history_on: history_env(),
            history: history::History::default(),
            baselines: Default::default(),
        }
    }
}

thread_local! {
    static ENGINE: RefCell<Engine> = RefCell::new(Engine::default());
    static STATS: std::cell::Cell<Stats> = std::cell::Cell::new(Stats::default());
}
/// (debugging) every thunk with a cached result
#[doc(hidden)]
pub fn debug_cached_thunks() -> Vec<Symbol> {
    with(|e| e.slots.iter().filter(|s| matches!(&s.node, Some(Node::Thunk(t)) if t.result.is_some())).map(|s| s.name.clone()).collect())
}
/// (debugging) whether the thunk's trace holds a signaled edge (a force would repair it), and the trace's length
#[doc(hidden)]
pub fn debug_dirty(name: &Symbol) -> Option<(bool, usize)> {
    with(|e| match e.slot_find(name).and_then(|s| e.node(s)) {
        Some(Node::Thunk(t)) => Some((t.trace.iter().any(|r| e.edge(*r).is_none_or(|x| x.signaled)), t.trace.len())),
        _ => None,
    })
}
/// (debugging) a thunk's cached result, and what evaluating it again now gives, in a scratch copy of the graph (the
/// thunk's own cache dropped; everything else as it stands): their `Debug` forms, if it has a cached result
#[doc(hidden)]
pub fn debug_recompute(name: &Symbol) -> Option<(String, String)> {
    let cached = with(|e| match e.slot_find(name).and_then(|s| e.node(s)) {
        Some(Node::Thunk(t)) => t.result.as_ref().map(|r| r.debug()),
        _ => None,
    })?;
    let again = scratch(|| {
        with(|e| {
            if let Some(s) = e.slot_find(name) {
                if let Some(Node::Thunk(t)) = &mut e.slots[s as usize].node {
                    t.result = None;
                }
            }
        });
        force_named(name, None).debug()
    });
    Some((cached, again))
}
/// (debugging) ADAPTON_LOG=1 prints each put, cache decision, re-evaluation and signaled edge to stderr
fn log_on() -> bool {
    thread_local!(static ON: bool = std::env::var("ADAPTON_LOG").is_ok_and(|v| v == "1"));
    ON.with(|o| *o)
}
fn with<R>(f: impl FnOnce(&mut Engine) -> R) -> R {
    ENGINE.with(|e| f(&mut e.borrow_mut()))
}
fn stat(f: impl FnOnce(&mut Stats)) {
    if !COUNTING.with(|c| c.get()) {
        return;
    }
    STATS.with(|s| {
        let mut x = s.get();
        f(&mut x);
        s.set(x)
    })
}

impl Engine {
    fn resolve(&self, name: &Symbol) -> Symbol {
        match &self.space {
            None => name.clone(),
            Some(space) => space.call(name),
        }
    }

    // ---- slots and edges

    /// The name's slot, if it has one. A name remembers the slot it was last found in, so only a name not looked up
    /// before (or looked up in an engine since reset) goes through the table: a handle's get or force reaches its slot
    /// directly.
    fn slot_find(&self, name: &Symbol) -> Option<SlotId> {
        let hint = name.slot_hint();
        if self.slots.get(hint as usize).is_some_and(|slot| slot.name == *name) {
            return Some(hint);
        }
        let s = self.index.get(name).copied()?;
        name.set_slot_hint(s);
        Some(s)
    }
    /// the name's slot, made empty if it has none
    fn slot_of(&mut self, name: &Symbol) -> SlotId {
        if let Some(s) = self.slot_find(name) {
            return s;
        }
        let s = self.slots.len() as SlotId;
        self.slots.push(Slot { name: name.clone(), node: None, readers: Readers::new(), dead: 0 });
        if self.history_on {
            self.shist.push(SlotHist::default());
        }
        name.set_slot_hint(s);
        self.index.insert(name.clone(), s);
        s
    }
    /// (history) the meta-time of the name's newest version (0 before one, and in performance mode)
    fn version(&self, s: SlotId) -> u64 {
        if self.history_on {
            self.shist[s as usize].version
        } else {
            0
        }
    }
    fn result_meta(&self, s: SlotId) -> u64 {
        if self.history_on {
            self.shist[s as usize].result_meta
        } else {
            0
        }
    }
    fn node(&self, s: SlotId) -> Option<&Node> {
        self.slots[s as usize].node.as_ref()
    }
    fn name(&self, s: SlotId) -> &Symbol {
        &self.slots[s as usize].name
    }
    /// the edge, if it is still in the graph
    fn edge(&self, r: ERef) -> Option<&Edge> {
        self.edges.get(r.idx as usize).filter(|e| e.gen == r.gen && e.live)
    }
    fn edge_mut(&mut self, r: ERef) -> Option<&mut Edge> {
        self.edges.get_mut(r.idx as usize).filter(|e| e.gen == r.gen && e.live)
    }
    /// (history) the edge's id (in history mode no place is used again, so a removed edge's id is still there)
    fn eid(&self, r: ERef) -> EdgeId {
        if self.history_on {
            self.hist[r.idx as usize].id
        } else {
            0
        }
    }
    fn signaled(&self, r: ERef) -> bool {
        self.edge(r).is_some_and(|e| e.signaled)
    }

    // ---- the history (each a no-op in performance mode)

    fn ev(&mut self, event: history::Event) {
        if self.history_on {
            self.history.events.push_back(history::EventItem { meta_time: self.meta, event });
        }
    }
    fn node_id(&self, s: SlotId) -> history::NodeId {
        history::NodeId { space: Some(self.name(s).clone()), meta_time: self.version(s) }
    }
    fn show_body(&self, s: SlotId) -> String {
        match self.node(s) {
            Some(Node::Thunk(t)) => t.body.show(),
            _ => String::new(),
        }
    }
    fn edge_record(&self, e: &Edge, h: &EdgeHist) -> history::Edge {
        let text = |p: &Option<Rc<Projected>>| p.as_ref().map(|p| p.path.to_string());
        let action = match &e.action {
            Action::Get(v, p) => history::Action::Get { value: v.debug(), projection: text(p) },
            Action::Force(None, p) => history::Action::ForceBegin { thunk: self.show_body(e.target), projection: text(p) },
            Action::Force(Some(v), p) => history::Action::Force { thunk: self.show_body(e.target), value: v.debug(), projection: text(p) },
            Action::Put(a) => history::Action::Put { value: a.show() },
        };
        let source = if e.source == TOP { None } else { Some(self.name(e.source).clone()) };
        history::Edge {
            source: history::NodeId { space: source, meta_time: h.source_meta },
            target: history::NodeId { space: Some(self.name(e.target).clone()), meta_time: h.target_meta },
            action,
            meta_times: h.meta_times,
            status: if e.signaled { history::Align::Signaled } else { history::Align::Aligned },
        }
    }
    fn log_edge(&mut self, r: ERef) {
        if self.history_on {
            if let Some(e) = self.edge(r) {
                let h = &self.hist[r.idx as usize];
                let edge = self.edge_record(e, h);
                let edge_id = h.id;
                self.history.edges.push_back(history::EdgeItem { meta_time: self.meta, edge_id, edge });
            }
        }
    }
    fn log_node(&mut self, s: SlotId, version: u64) {
        if self.history_on {
            let node = match self.node(s) {
                Some(Node::Cell(v)) => history::Node::NonThunk { value: v.debug() },
                Some(Node::Thunk(t)) => history::Node::Thunk {
                    body: t.body.show(),
                    trace: t.trace.iter().map(|r| self.hist[r.idx as usize].id).collect(),
                    space: t.space.clone(),
                    result: t.result.as_ref().map(|r| (self.result_meta(s), r.debug())),
                },
                None => return,
            };
            let node_id = history::NodeId { space: Some(self.name(s).clone()), meta_time: version };
            self.history.nodes.push_back(history::NodeItem { meta_time: self.meta, node_id, node });
        }
    }

    // ---- edges

    /// a new edge from the running thunk (or the top level) to `target`, recorded in the history as made
    fn new_edge(&mut self, target: SlotId, target_meta: u64, action: Action, meta_begin: Option<u64>) -> ERef {
        if let Some(r) = self.reusable(target) {
            let e = &mut self.edges[r.idx as usize];
            e.live = true;
            e.pending = false;
            e.action = action;
            e.signaled = false;
            self.live_edges += 1;
            let t = &mut self.slots[target as usize];
            t.dead = t.dead.saturating_sub(1);
            self.trace_buf.push(r);
            return r;
        }
        let (source, source_meta) = match self.stack.last() {
            Some(f) => (f.node, f.version),
            None => (TOP, 0),
        };
        if self.history_on {
            let id = self.next_edge;
            self.next_edge += 1;
            let meta_times = (meta_begin.unwrap_or(self.meta), self.meta);
            self.hist.push(EdgeHist { id, source_meta, target_meta, meta_times });
        }
        let edge = Edge { gen: 0, live: true, pending: false, signaled: false, source, target, action };
        let r = match self.free.pop() {
            Some(idx) => {
                let gen = self.edges[idx as usize].gen;
                self.edges[idx as usize] = Edge { gen, ..edge };
                ERef { idx, gen }
            }
            None => {
                let idx = self.edges.len() as u32;
                self.edges.push(edge);
                ERef { idx, gen: 0 }
            }
        };
        self.live_edges += 1;
        // (history mode: every top-level edge kept, as Fumola's; performance mode makes none, see `observing`)
        if !self.stack.is_empty() {
            self.trace_buf.push(r);
        }
        self.slots[target as usize].readers.push(r);
        self.log_edge(r);
        r
    }
    /// (performance mode) a pending edge of the running frame, taken up again by a new access to
    /// the same target: the next one, or the one after it (one access dropped)
    fn reusable(&mut self, target: SlotId) -> Option<ERef> {
        let f = self.stack.last_mut()?;
        let n = f.old.len();
        let i = f.opos;
        if i >= n {
            return None;
        }
        let edges = &self.edges;
        let ok = |r: ERef| {
            let e = &edges[r.idx as usize];
            e.gen == r.gen && e.pending && e.target == target
        };
        let j = if ok(f.old[i]) {
            i
        } else if i + 1 < n && ok(f.old[i + 1]) {
            i + 1
        } else {
            return None;
        };
        f.opos = j + 1;
        Some(f.old[j])
    }
    /// (performance mode) a live edge of a thunk about to re-evaluate made pending: out of the graph, but kept where it
    /// is in its target's readers
    fn pend(&mut self, r: ERef) {
        if let Some(e) = self.edge_mut(r) {
            e.live = false;
            e.pending = true;
            let target = e.target;
            self.live_edges -= 1;
            self.slots[target as usize].dead += 1;
        }
    }
    /// a pending edge's place freed, if it is still pending (not taken up again)
    fn unpend(&mut self, r: ERef) {
        let e = &mut self.edges[r.idx as usize];
        if e.gen == r.gen && e.pending {
            self.free_edge(r.idx);
        }
    }
    fn free_edge(&mut self, idx: u32) {
        let e = &mut self.edges[idx as usize];
        e.gen = e.gen.wrapping_add(1);
        e.pending = false;
        e.action = Action::Force(None, None);
        self.free.push(idx);
    }
    /// (performance mode) The top level reads as Incremental's observers do (adapton-ml's `observing`): a get or force
    /// there records no edge. Its edges could only be signaled, never repaired (no thunk holds them), and performance
    /// mode keeps no history to show them in. A force there runs on [`NO_EDGE`], in no trace and no reader list.
    /// History mode keeps every top-level edge, as Fumola's does.
    fn observing(&self) -> bool {
        self.stack.is_empty() && !self.history_on
    }
    /// whether the thunk in slot `s` has a signaled edge in its trace
    fn thunk_dirty(&self, s: SlotId) -> bool {
        match self.node(s) {
            Some(Node::Thunk(t)) => t.trace.iter().any(|r| self.signaled(*r)),
            _ => false,
        }
    }
    /// an edge out of the live graph (its target's readers too, lazily); a `RemoveEdge` event. In performance mode its
    /// place is used again.
    fn remove_edge(&mut self, r: ERef) {
        let target = match self.edge_mut(r) {
            Some(e) => {
                e.live = false;
                e.target
            }
            // (a pending edge removed: no longer to be taken up again)
            None => return self.unpend(r),
        };
        self.live_edges -= 1;
        let t = &mut self.slots[target as usize];
        t.dead += 1;
        if t.dead > 8 && 2 * t.dead as usize > t.readers.len() {
            self.compact_readers(target);
        }
        let id = self.eid(r);
        self.ev(history::Event::RemoveEdge(id));
        if !self.history_on {
            self.free_edge(r.idx);
        }
    }
    /// a slot's removed readers dropped (what is left stays in the order made)
    fn compact_readers(&mut self, s: SlotId) {
        let edges = &self.edges;
        let slot = &mut self.slots[s as usize];
        slot.readers.retain(|r| {
            let e = &edges[r.idx as usize];
            e.gen == r.gen && (e.live || e.pending)
        });
        slot.dead = 0;
    }
    /// an edge's status set, with an `EdgeSignaled` or `EdgeAligned` event and the edge as it now stands
    fn set_signaled(&mut self, r: ERef, signaled: bool) {
        if let Some(edge) = self.edge_mut(r) {
            if edge.source != TOP {
                if signaled {
                    stat(|s| s.edge_signals += 1);
                } else {
                    stat(|s| s.edge_alignments += 1);
                }
            }
            edge.signaled = signaled;
            let id = self.eid(r);
            self.ev(if signaled { history::Event::EdgeSignaled(id) } else { history::Event::EdgeAligned(id) });
            self.log_edge(r);
        }
    }

    /// Signaling, as Fumola's (`graphical::signal`; Algorithm 1 lines 1-5 with the recipe's refinements): nothing unless
    /// the node has a reader that could be marked (a get, a force, or a thunk's allocation); else, between `SignalingBegin` and `SignalingEnd`,
    /// from the node a put changed, mark each reader edge that is not already marked and whose recorded action is
    /// misaligned with the new contents, then go on through each marked edge's source. A `Get` is misaligned only when
    /// the value it saw differs from the new one; a force always is; an allocation (Nominal Adapton's dirtied
    /// allocation edges) when what it allocated is not what the name holds now, unless the top level
    /// made it. Past the first hop only forces are followed: a marked edge's source is a thunk whose *result* may now
    /// differ, and only its forcers observed that. An edge already marked stops the walk.
    fn signal(&mut self, target: SlotId, new: Option<&Val>, from: history::NodeId) {
        // (a reader that could be marked: a get, a force, or an allocation made by a thunk. Fumola's first rule, a get or
        // a force only, left a thunk's allocation edge unmarked when nothing yet read the name it allocated, and the
        // sort lost an element: tests/repair_after_reallocation.rs, n 500, K 1, 42 kept removals)
        let observed = self.slots[target as usize].readers.iter().any(|r| {
            self.edge(r).is_some_and(|e| match e.action {
                Action::Get(..) | Action::Force(..) => true,
                Action::Put(_) => e.source != TOP,
            })
        });
        if !observed {
            return;
        }
        self.ev(history::Event::SignalingBegin(from.clone()));
        let mut work: Vec<(SlotId, bool)> = vec![(target, false)];
        while let Some((t, forces_only)) = work.pop() {
            let n = self.slots[t as usize].readers.len();
            for i in 0..n {
                let r = self.slots[t as usize].readers.get(i);
                let (misaligned, source) = match self.edge(r) {
                    Some(edge) if !edge.signaled => (
                        match &edge.action {
                            // (a projected get compares only the part it projects, the projection applied to the new value)
                            Action::Get(seen, p) => !forces_only && new.and_then(|n| projected(p, n)).is_none_or(|n| !seen.eq_dyn(&*n)),
                            Action::Force(..) => true,
                            Action::Put(a) => !forces_only && edge.source != TOP && self.node(target).is_some_and(|n| !a.same(n)),
                        },
                        edge.source,
                    ),
                    _ => continue,
                };
                if !misaligned {
                    continue;
                }
                self.set_signaled(r, true);
                if log_on() {
                    let src = if source == TOP { None } else { Some(self.name(source).to_string()) };
                    eprintln!("signal edge {} -> {} from {:?}", r.idx, self.name(t), src);
                }
                if source != TOP {
                    work.push((source, true));
                }
            }
        }
        self.ev(history::Event::SignalingEnd(from));
    }

    /// Put `node` under `id`, as Fumola's `put_pointer`: the meta-time ticks; if the same is there already (a matched
    /// put), only an allocation edge; else a new version (the old thunk's trace leaves the graph with it in performance
    /// mode, and stays, as Fumola's history keeps it, in history mode), its `AddNode` event and allocation edge, and its
    /// readers signaled. A poke is the same with no allocation edge, and a `PokeNode` event for its version.
    fn put(&mut self, id: &Symbol, node: Node, poke: bool) {
        self.meta += 1;
        // (an allocation edge for every put in history mode, as Fumola's; in performance mode only for a thunk's)
        let records_alloc = !poke && (self.history_on || !self.stack.is_empty());
        let s = self.slot_of(id);
        let (existed, same, old_trace) = match self.node(s) {
            None => (false, false, None),
            Some(old) => {
                let same = match (old, &node) {
                    (Node::Cell(a), Node::Cell(b)) => a.eq_dyn(&**b),
                    (Node::Thunk(a), Node::Thunk(b)) => a.space == b.space && a.body.same(&*b.body),
                    _ => false,
                };
                let trace = match old {
                    Node::Thunk(t) if !same => Some(t.trace.clone()),
                    _ => None,
                };
                (true, same, trace)
            }
        };
        if same {
            if log_on() {
                eprintln!("put {id}: same, kept");
            }
            if records_alloc {
                let v = self.version(s);
                let e = self.new_edge(s, v, Action::Put(Alloc::of(&node)), None);
                let eid = self.eid(e);
                self.ev(history::Event::AddEdge(eid));
            }
            return;
        }
        if existed {
            if self.history_on {
                self.check_double_use(s, &node);
            }
            if log_on() {
                eprintln!("put {id}: replaced, by {:?}", self.stack.last().map(|f| self.name(f.node).to_string()));
            }
            if !self.history_on {
                if let Some(trace) = old_trace {
                    for r in trace.iter() {
                        self.remove_edge(*r);
                    }
                }
            }
        } else if log_on() {
            eprintln!("put {id}: new, by {:?}", self.stack.last().map(|f| self.name(f.node).to_string()));
        }
        let new = match &node {
            Node::Cell(v) => Some(v.clone()),
            Node::Thunk(_) => None,
        };
        let alloc = if records_alloc { Some(Alloc::of(&node)) } else { None };
        if !existed {
            self.nodes += 1;
        }
        self.slots[s as usize].node = Some(node);
        if self.history_on {
            self.shist[s as usize].version = self.meta;
        }
        self.log_node(s, self.meta);
        let node_id = history::NodeId { space: Some(id.clone()), meta_time: self.meta };
        if poke {
            self.ev(history::Event::PokeNode(node_id.clone()));
        } else {
            self.ev(history::Event::AddNode(node_id.clone()));
            if let Some(alloc) = alloc {
                let e = self.new_edge(s, self.meta, Action::Put(alloc), None);
                let eid = self.eid(e);
                self.ev(history::Event::AddEdge(eid));
            }
        }
        if existed {
            self.signal(s, new.as_ref(), node_id);
        }
    }
    /// (history mode) Nominal Adapton's double use of one name, asked at the put, as Fumola's `check_double_use`: a
    /// thunk whose body is running holds an allocation edge to this name recording something else. Then one evaluation
    /// has used the name for two different things. Panics, naming the put and the thunk.
    fn check_double_use(&self, s: SlotId, node: &Node) {
        if self.stack.is_empty() {
            return; // an editor's put
        }
        for r in self.slots[s as usize].readers.iter() {
            if let Some(edge) = self.edge(r) {
                if let Action::Put(a) = &edge.action {
                    if !a.same(node) && edge.source != TOP {
                        let src = edge.source;
                        // (the version too, as Fumola compares node ids: a replaced thunk's old trace stays in history
                        // mode, and an allocation by its old version is no double use by the new one)
                        let h = &self.hist[r.idx as usize];
                        if self.stack.iter().any(|f| f.node == src && f.version == h.source_meta) {
                            panic!(
                                "adapton_rs: double use of `{}`: `{}`, still running, allocated something else under it (edge {}); now `{}` puts another",
                                self.name(s),
                                self.name(src),
                                h.id,
                                self.name(self.stack.last().unwrap().node)
                            );
                        }
                    }
                }
            }
        }
    }
}

// ---- handles

/// A named cell holding a `T`: Fumola's pointer to a value, made by [`cell`] (`name := value`).
pub struct Cell<T> {
    name: Symbol,
    _t: PhantomData<fn() -> T>,
}
/// A named thunk returning a `T`: Fumola's pointer to a thunk, made by [`thunk`] (`name := thunk { .. }`).
pub struct Thunk<T> {
    name: Symbol,
    _t: PhantomData<fn() -> T>,
}
macro_rules! handle {
    ($h:ident, $what:literal) => {
        impl<T> $h<T> {
            /// The node's full name: its name within the space it was made in.
            pub fn name(&self) -> &Symbol {
                &self.name
            }
        }
        impl<T> Clone for $h<T> {
            fn clone(&self) -> Self {
                $h { name: self.name.clone(), _t: PhantomData }
            }
        }
        impl<T> PartialEq for $h<T> {
            fn eq(&self, other: &Self) -> bool {
                self.name == other.name
            }
        }
        impl<T> Eq for $h<T> {}
        impl<T> Hash for $h<T> {
            fn hash<H: Hasher>(&self, state: &mut H) {
                self.name.hash(state)
            }
        }
        impl<T> fmt::Debug for $h<T> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({})", $what, self.name)
            }
        }
    };
}
handle!(Cell, "Cell");
handle!(Thunk, "Thunk");

// ---- the API

/// Put `value` in the cell named `name` in the current space (Fumola: `name := value`). If the cell already holds an
/// equal value nothing changes; otherwise it is overwritten, and everything that read it is marked for repair.
pub fn cell<T: Data>(name: Symbol, value: T) -> Cell<T> {
    let id = with(|e| {
        let id = e.resolve(&name);
        e.put(&id, Node::Cell(Rc::new(value)), false);
        id
    });
    stat(|s| s.puts += 1);
    Cell { name: id, _t: PhantomData }
}

/// The thunk named `name` alone, its full name (not taken within the current space), without a put (adapton-ml's
/// `thunk_at`): for a thunk made once outside any space and referred to by name, as a stream's end `(nilChunks)` is.
pub fn thunk_at<T>(name: Symbol) -> Thunk<T> {
    Thunk { name, _t: PhantomData }
}

/// Put a new value in a cell through its handle (Fumola: `c := value`, with `c` a pointer): nothing changes if the
/// value is equal to the one there; otherwise everything that read the cell is marked for repair.
pub fn put<T: Data>(c: &Cell<T>, value: T) {
    with(|e| e.put(&c.name, Node::Cell(Rc::new(value)), false));
    stat(|s| s.puts += 1);
}

/// A handle to the cell named `name`, its full name (not taken within the current space), without a put: for a cell
/// whose name is known before anything is put in it, as a destination is (adapton-ml's `cell_at`).
pub fn cell_at<T>(name: Symbol) -> Cell<T> {
    Cell { name, _t: PhantomData }
}

/// Read a cell (Fumola: `@c`), recording the read as an edge of the current thunk (or of the top level).
pub fn get<T: Data>(c: &Cell<T>) -> T {
    let v = get_val(&c.name, None);
    downcast(&v, "cell", &c.name)
}

/// The part `p` of what a cell holds (module [`proj`]): Fumola's `E[@c]` for the projection `E`. The read's edge
/// depends on that part alone, so a put that leaves it unchanged signals nothing through this edge. The part is handed
/// back as a `U`, the part's own type (or a [`proj::Part`]); a key's lookup gives an `Option<proj::Part>`. Panics if
/// the value has no such part.
pub fn get_at<T: proj::Project, U: Data>(c: &Cell<T>, p: &proj::Proj) -> U {
    let v = get_val(&c.name, Projected::of::<T>(p));
    downcast_part(&v, "cell", &c.name)
}

fn get_val(name: &Symbol, p: Option<Rc<Projected>>) -> Val {
    let v = with(|e| {
        e.meta += 1;
        let s = e.slot_find(name);
        let v = match s.and_then(|s| e.node(s)) {
            Some(Node::Cell(v)) => v.clone(),
            Some(Node::Thunk(_)) => panic!("adapton_rs: get of `{}`, a thunk; force it", name),
            None => panic!("adapton_rs: get of `{}`, which no cell is named", name),
        };
        let part = match projected(&p, &v) {
            Some(x) => x,
            None => panic!("adapton_rs: get of `{}`: no part {}", name, p.as_ref().map(|p| p.path.to_string()).unwrap_or_default()),
        };
        if !e.observing() {
            let m = e.meta;
            let r = e.new_edge(s.unwrap(), m, Action::Get(part.clone(), p), None);
            let eid = e.eid(r);
            e.ev(history::Event::AddEdge(eid));
        }
        part
    });
    stat(|s| s.gets += 1);
    v
}

/// A projected part as a `U`: the part's own type, or a [`proj::Part`] holding it.
fn downcast_part<U: Data>(v: &Val, what: &str, name: &Symbol) -> U {
    if let Some(x) = v.any().downcast_ref::<U>() {
        return x.clone();
    }
    let part = proj::Part(v.clone());
    match (&part as &dyn Any).downcast_ref::<U>() {
        Some(x) => x.clone(),
        None => downcast(v, what, name),
    }
}

/// Put a thunk named `name` in the current space (Fumola: `name := thunk { body }`): forcing it runs `f(&args)` within
/// this space. If the name already holds a thunk with the same function and equal arguments, that thunk is kept, with
/// its result; otherwise it is replaced, and everything that forced it is marked for repair.
pub fn thunk<A: Data, T: Data>(name: Symbol, f: fn(&A) -> T, args: A) -> Thunk<T> {
    let id = with(|e| {
        let id = e.resolve(&name);
        let node = ThunkNode { body: Rc::new(FnBody { f, args }), space: e.space.clone(), result: None, trace: e.no_trace.clone() };
        e.put(&id, Node::Thunk(node), false);
        id
    });
    stat(|s| s.puts += 1);
    Thunk { name: id, _t: PhantomData }
}

/// Force a thunk (Fumola: `force t`): its result, computed now, repaired, or reused, and the force recorded as an edge.
pub fn force<T: Data>(t: &Thunk<T>) -> T {
    let v = force_named(&t.name, None);
    stat(|s| s.forces += 1);
    downcast(&v, "thunk", &t.name)
}

/// The part `p` of a thunk's result (module [`proj`]): Fumola's `E[force t]` for the projection `E`. The result is
/// computed, repaired or reused as by [`force`], but the edge depends on that part alone, so a repair that finds the
/// part unchanged stops here. The part is handed back as a `U`, as [`get_at`] does. Panics if the result has no such
/// part.
pub fn force_at<T: proj::Project, U: Data>(t: &Thunk<T>, p: &proj::Proj) -> U {
    let pr = Projected::of::<T>(p);
    let v = force_named(&t.name, pr.clone());
    stat(|s| s.forces += 1);
    match projected(&pr, &v) {
        Some(x) => downcast_part(&x, "thunk", &t.name),
        None => panic!("adapton_rs: force of `{}`: no part {}", t.name, p),
    }
}

/// Put a thunk and force it (Fumola: `force (name := thunk { body })`), the common case of a named, memoized call.
pub fn memo<A: Data, T: Data>(name: Symbol, f: fn(&A) -> T, args: A) -> T {
    force(&thunk(name, f, args))
}

/// Run `f` with the current space extended by `space` (Fumola: `do within space s { .. }`): every name put inside is
/// taken within it, `space(name)`, so the same names in different spaces are different nodes.
pub fn within_space<R>(space: &Symbol, f: impl FnOnce() -> R) -> R {
    let saved = with(|e| {
        let saved = e.space.clone();
        e.space = Some(match &saved {
            None => space.clone(),
            Some(outer) => outer.call(space),
        });
        saved
    });
    let r = f();
    with(|e| e.space = saved);
    r
}

/// The current space (Fumola: `A.here()`); `None` at the top.
pub fn here() -> Option<Symbol> {
    with(|e| e.space.clone())
}

/// Read a cell without recording an edge (Fumola: `A.peek`); `None` if it is not a cell holding a `T`. No meta-time
/// passes and nothing is logged.
pub fn peek<T: Data>(c: &Cell<T>) -> Option<T> {
    with(|e| match e.slot_find(&c.name).and_then(|s| e.node(s)) {
        Some(Node::Cell(v)) => v.any().downcast_ref::<T>().cloned(),
        _ => None,
    })
}

/// A thunk's cached result, if it has one, without forcing it or recording an edge.
pub fn peek_thunk<T: Data>(t: &Thunk<T>) -> Option<T> {
    with(|e| match e.slot_find(&t.name).and_then(|s| e.node(s)) {
        Some(Node::Thunk(n)) => n.result.as_ref().and_then(|v| v.any().downcast_ref::<T>().cloned()),
        _ => None,
    })
}

/// Write a cell without an allocation edge (Fumola: `A.poke`), as a counter is written: the meta-time ticks; a value
/// equal to the one there changes nothing; else a new version (a `PokeNode` event in history mode), and the cell's
/// readers signaled, as a put does.
pub fn poke<T: Data>(c: &Cell<T>, value: T) {
    with(|e| e.put(&c.name, Node::Cell(Rc::new(value)), true))
}

/// Run `f`, then put the graph back as it was before (Fumola: `A.scratch(thunk { .. })`): for trying an edit and its
/// repair, and measuring them, without keeping either. `f` runs on a copy of the engine (made in time linear in the
/// graph: slots and edges refer to one another by index, so the copy needs no pointer fixed), and the original is
/// put back after, as adapton-ml's `scratch` does; the history's vectors are persistent.
pub fn scratch<R>(f: impl FnOnce() -> R) -> R {
    let saved = with(|e| {
        let saved = e.clone();
        e.session = Rc::new(());
        saved
    });
    let r = f();
    with(|e| *e = saved);
    r
}

// ---- timed spans: where the clock starts and stops, part of the standard's histories

thread_local! {
    /// the open spans, the innermost last, each with its start and the counts at its start
    static SPAN_OPEN: RefCell<Vec<(String, std::time::Instant, [u64; 6])>> = const { RefCell::new(Vec::new()) };
    /// the spans ended since [`take_spans`] last ran, in order, each with its time
    static SPAN_DONE: RefCell<Vec<(String, std::time::Duration)>> = const { RefCell::new(Vec::new()) };
}

/// A timed span begins (adapton-ml's `Engine.time_begin`, Fumola: `A.timeBegin`). In history mode, a `timeBegin`
/// event at this place in the history, taking no meta-time, so that the standard holds where each span begins; in
/// performance mode only the clock is read.
pub fn time_begin(label: &str) {
    with(|e| e.ev(history::Event::TimeBegin(label.to_string())));
    let c = count_vector();
    SPAN_OPEN.with(|o| o.borrow_mut().push((label.to_string(), std::time::Instant::now(), c)));
}

/// the counts so far, in the order a span's end logs them: puts, gets, forces, misses, re-evaluations, reuses
fn count_vector() -> [u64; 6] {
    let s = stats();
    [s.puts, s.gets, s.forces, s.misses, s.reevaluations, s.reuses]
}

/// The span named `label`, the innermost open one, ends (adapton-ml's `Engine.time_end`, Fumola: `A.timeEnd`). Its
/// `timeEnd` event carries what the engine counted within the span (zeros in Timing mode, which counts nothing).
/// Panics if it is not the innermost open span.
pub fn time_end(label: &str) {
    let t = std::time::Instant::now();
    let (l, t0, c0) = SPAN_OPEN.with(|o| o.borrow_mut().pop()).unwrap_or_else(|| panic!("time_end {}: no open span", label));
    assert_eq!(l, label, "time_end {}: not the innermost open span", label);
    let c = count_vector();
    let d: [u64; 6] = std::array::from_fn(|i| c[i] - c0[i]);
    with(|e| e.ev(history::Event::TimeEnd(label.to_string(), d)));
    SPAN_DONE.with(|d| d.borrow_mut().push((l, t - t0)));
}

/// `f()` as a timed span named `label`.
pub fn timed<R>(label: &str, f: impl FnOnce() -> R) -> R {
    time_begin(label);
    let r = f();
    time_end(label);
    r
}

/// The spans ended since the last call, in order, each with its time; then forgotten.
pub fn take_spans() -> Vec<(String, std::time::Duration)> {
    SPAN_DONE.with(|d| std::mem::take(&mut *d.borrow_mut()))
}

/// Start the engine afresh: no nodes, no edges, no history (Fumola: `A.reset()`). Statistics are kept;
/// [`reset_stats`] clears them.
pub fn reset() {
    with(|e| *e = Engine::default());
}

/// Choose history mode (`true`) or performance mode (`false`) for this thread, and start the engine afresh in it
/// ([`reset`]). Without a call, ADAPTON_HISTORY=1 says.
pub fn set_history_mode(on: bool) {
    HISTORY.with(|h| h.set(Some(on)));
    COUNTING.with(|c| c.set(true));
    reset();
}

/// Whether this thread's engine keeps a history.
pub fn history_mode() -> bool {
    with(|e| e.history_on)
}

/// The history so far (empty in performance mode): every event, node version and edge, as Fumola's. O(1): a copy of
/// persistent vectors. [`history::into_json`] writes it as Fumola's `IntoJSON` does.
pub fn history() -> history::History {
    with(|e| e.history.clone())
}

/// What the engine has done since [`reset_stats`]: counts that measure a repair.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// cells and thunks put (matched or not)
    pub puts: u64,
    /// cell reads
    pub gets: u64,
    /// thunk forces
    pub forces: u64,
    /// thunk bodies run because the thunk had no result (new, or put again with new arguments) (Fumola's
    /// `forceBeginCacheMiss`)
    pub misses: u64,
    /// thunk bodies run because a repair found an input changed (Fumola's `reevaluations`)
    pub reevaluations: u64,
    /// forces answered from a cached result, after a repair found every input unchanged
    pub reuses: u64,
    /// Live dependencies explicitly signaled, excluding the outer caller.
    pub edge_signals: u64,
    /// Successful explicit alignment decisions during repair.
    pub edge_alignments: u64,
    /// Repairs that retained the cached result.
    pub aligned_repairs: u64,
    /// Attempts to validate signaled dependencies, including failed checks.
    pub repair_checks: u64,
}
/// The engine's statistics.
pub fn stats() -> Stats {
    STATS.with(|s| s.get())
}
/// Snapshot the ten v8 counts without changing the six-field timeEnd encoding.
pub fn count_vector_v8() -> [u64; 10] {
    let s = stats();
    [s.puts, s.gets, s.forces, s.misses, s.reevaluations, s.reuses,
     s.edge_signals, s.edge_alignments, s.aligned_repairs, s.repair_checks]
}
/// Clear the statistics.
pub fn reset_stats() {
    STATS.with(|s| s.set(Stats::default()))
}

/// The graph's size: what [`reset`] clears and what kept edits grow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GraphSize {
    /// cells and thunks, one per name
    pub nodes: usize,
    /// edges, in thunks' traces (and, in history mode, the top level's)
    pub edges: usize,
    /// live entries of the slots' reader lists (one per edge)
    pub readers: usize,
}
/// The graph's size now.
pub fn graph_size() -> GraphSize {
    with(|e| GraphSize {
        nodes: e.nodes,
        edges: e.live_edges,
        readers: e.slots.iter().map(|s| s.readers.iter().filter(|r| e.edge(*r).is_some()).count()).sum(),
    })
}

// ---- force, repair, evaluate (Fumola's force_begin, repair_step, repair_resume and force_end)

enum Start {
    Hit(Val),
    Repair(history::NodeId, ERef, Rc<[ERef]>),
    Miss(ERef),
}

/// Force the thunk named `id` by a new edge from the running thunk (or the top level).
fn force_named(id: &Symbol, proj: Option<Rc<Projected>>) -> Val {
    let s = with(|e| e.slot_find(id));
    match s {
        Some(s) => force_slot(s, None, proj),
        None => panic!("adapton_rs: force of `{}`, which no thunk is named", id),
    }
}

/// Force the thunk in slot `s`: by a new edge from the running thunk (or the top level), or, for a repair checking one
/// of its edges, by that edge (`repairing`), as Fumola's `force_begin`. The meta-time ticks. A cached result whose
/// trace holds no signaled edge is the answer (`ForceBegin` with its meta-time, then `ForceEnd`); one whose trace does
/// is repaired first (`RepairBegin`); no result, the thunk is evaluated (`ForceBegin` as a miss).
fn force_slot(s: SlotId, repairing: Option<ERef>, proj: Option<Rc<Projected>>) -> Val {
    let start = with(|e| {
        e.meta += 1;
        let (result, result_meta) = match e.node(s) {
            Some(Node::Thunk(t)) => (t.result.clone(), e.result_meta(s)),
            Some(Node::Cell(_)) => panic!("adapton_rs: force of `{}`, a cell; get it", e.name(s)),
            None => panic!("adapton_rs: force of `{}`, which no thunk is named", e.name(s)),
        };
        let m = e.meta;
        match result {
            Some(r) => {
                let eid = match repairing {
                    Some(x) => x,
                    None if e.observing() => NO_EDGE,
                    // (as Fumola's: the edge of a force that finds a result is made with no AddEdge event)
                    None => {
                        let seen = projected(&proj, &r).unwrap_or_else(|| r.clone());
                        e.new_edge(s, m, Action::Force(Some(seen), proj), None)
                    }
                };
                let id = e.eid(eid);
                e.ev(history::Event::ForceBegin(id, Some(result_meta)));
                if !e.thunk_dirty(s) {
                    e.ev(history::Event::ForceEnd(id));
                    if log_on() {
                        eprintln!("force {}: cached, clean", e.name(s));
                    }
                    Start::Hit(r)
                } else {
                    let nid = e.node_id(s);
                    e.ev(history::Event::RepairBegin(nid.clone()));
                    let trace = match e.node(s) {
                        Some(Node::Thunk(t)) => t.trace.clone(),
                        _ => unreachable!(),
                    };
                    Start::Repair(nid, eid, trace)
                }
            }
            None => {
                let eid = match repairing {
                    Some(x) => x,
                    None if e.observing() => NO_EDGE,
                    None => {
                        let x = e.new_edge(s, m, Action::Force(None, proj), None);
                        let id = e.eid(x);
                        e.ev(history::Event::AddEdge(id));
                        x
                    }
                };
                let id = e.eid(eid);
                e.ev(history::Event::ForceBegin(id, None));
                if log_on() {
                    eprintln!("force {}: fresh", e.name(s));
                }
                Start::Miss(eid)
            }
        }
    });
    match start {
        Start::Hit(v) => {
            stat(|s| s.reuses += 1);
            v
        }
        Start::Repair(nid, eid, trace) => repair(s, nid, eid, trace),
        Start::Miss(eid) => {
            stat(|s| s.misses += 1);
            evaluate(s, eid)
        }
    }
}

/// What a repair finds of one edge of the trace it walks.
enum Check {
    /// removed from the graph
    Gone,
    /// not signaled
    Clean,
    /// signaled, and holds or not
    Holds(bool),
    /// a signaled force: its target to force on the edge's behalf, and the part of the result seen
    Force(SlotId, Val, Option<Rc<Projected>>),
}

/// Algorithm 1's repair of a thunk with a signaled edge in its trace, as Fumola's `repair_step` and `repair_resume`:
/// each signaled edge checked in order (a get or an allocation against what the name holds now; a force by forcing its
/// target on the edge's behalf and comparing results, the target all clean) and, if it holds, aligned again
/// (`EdgeAligned`). A walk overtaken by a re-allocation further along it that signals an edge it already passed walks
/// again (Nominal Adapton's all-clean-out). All aligned: the cached result stands (`RepairEnd` aligned, `ForceEnd`).
/// One not: the old trace leaves the graph (`RemoveEdge`), the meta-time ticks, and a new version is evaluated
/// (`AddNode`, `RepairEnd` re-evaluated) on the same demand edge.
fn repair(s: SlotId, nid: history::NodeId, demand: ERef, trace: Rc<[ERef]>) -> Val {
    loop {
        let mut misaligned = false;
        for r in trace.iter().copied() {
            let check = with(|e| match e.edge(r) {
                None => Check::Gone,
                Some(edge) if !edge.signaled => Check::Clean,
                Some(edge) => {
                    stat(|s| s.repair_checks += 1);
                    match &edge.action {
                        Action::Put(a) => Check::Holds(e.node(edge.target).is_some_and(|n| a.same(n))),
                        Action::Get(seen, p) => Check::Holds(match e.node(edge.target) {
                            Some(Node::Cell(now)) => projected(p, now).is_some_and(|x| x.eq_dyn(&**seen)),
                            _ => false,
                        }),
                        Action::Force(Some(seen), p) => match e.node(edge.target) {
                            Some(Node::Thunk(_)) => Check::Force(edge.target, seen.clone(), p.clone()),
                            _ => Check::Holds(false),
                        },
                        Action::Force(None, _) => Check::Holds(false),
                    }
                }
            });
            let holds = match check {
                Check::Gone => {
                    misaligned = true;
                    break;
                }
                Check::Clean => continue,
                Check::Holds(h) => h,
                Check::Force(target, seen, p) => {
                    let v = force_slot(target, Some(r), None);
                    // (a target reused hands back the very value this edge saw: no need to compare it with itself)
                    projected(&p, &v).is_some_and(|x| Rc::ptr_eq(&x, &seen) || x.eq_dyn(&*seen)) && !with(|e| e.thunk_dirty(target))
                }
            };
            if !holds {
                misaligned = true;
                break;
            }
            with(|e| e.set_signaled(r, false));
        }
        if misaligned {
            break;
        }
        if !with(|e| trace.iter().any(|r| e.signaled(*r))) {
            let r = with(|e| {
                stat(|s| s.aligned_repairs += 1);
                e.ev(history::Event::RepairEnd(nid.clone(), history::RepairOutcome::Aligned));
                let id = e.eid(demand);
                e.ev(history::Event::ForceEnd(id));
                if log_on() {
                    eprintln!("force {}: cached, repaired", e.name(s));
                }
                match e.node(s) {
                    Some(Node::Thunk(t)) => t.result.clone().expect("adapton_rs: a repaired thunk's result"),
                    _ => unreachable!(),
                }
            });
            stat(|s| s.reuses += 1);
            return r;
        }
    }
    with(|e| {
        // (performance mode: the old trace left for the evaluation to take up again)
        let h = e.history_on;
        if h {
            for r in trace.iter() {
                e.remove_edge(*r);
            }
        }
        e.meta += 1;
        if let Some(Node::Thunk(t)) = &mut e.slots[s as usize].node {
            if h {
                t.trace = e.no_trace.clone();
            }
            t.result = None;
        }
        let m = e.meta;
        if e.history_on {
            e.shist[s as usize].version = m;
        }
        e.log_node(s, m);
        let name = e.name(s).clone();
        e.ev(history::Event::AddNode(history::NodeId { space: Some(name), meta_time: m }));
        e.ev(history::Event::RepairEnd(nid, history::RepairOutcome::Reevaluated));
        if log_on() {
            eprintln!("force {}: re-evaluated", e.name(s));
        }
    });
    stat(|s| s.reevaluations += 1);
    evaluate(s, demand)
}

/// Run a thunk's body, as Fumola's cache miss and `force_end`: its edges are its trace; at the end the meta-time
/// ticks, the result is cached (the version logged again, with its result and trace), and the demand edge completed
/// (`ForceEnd`; its action now the result, its meta-times the evaluation's, aligned, unless the thunk ends with a
/// signaled edge in its trace -- a later re-evaluation re-allocated a name it had used -- then signaled: Nominal
/// Adapton's all-clean-out; `UpdateEdge`).
fn evaluate(s: SlotId, demand: ERef) -> Val {
    let body = with(|e| {
        let (body, space, old) = match e.node(s) {
            Some(Node::Thunk(t)) => (t.body.clone(), t.space.clone(), t.trace.clone()),
            _ => unreachable!(),
        };
        if e.stack.iter().any(|f| f.node == s) {
            panic!("adapton_rs: `{}` forces itself", e.name(s));
        }
        let old = if e.history_on {
            for r in old.iter() {
                e.remove_edge(*r);
            }
            e.no_trace.clone()
        } else {
            for r in old.iter() {
                e.pend(*r);
            }
            old
        };
        let saved_space = std::mem::replace(&mut e.space, space);
        let version = e.version(s);
        let meta_begin = e.meta;
        let fstart = e.trace_buf.len();
        e.stack.push(Frame { node: s, version, meta_begin, fstart, saved_space, old, opos: 0 });
        body
    });
    let v = body.run();
    with(|e| {
        e.meta += 1;
        let frame = e.stack.pop().expect("adapton_rs: the stack");
        e.space = frame.saved_space;
        let m = e.meta;
        for r in frame.old.iter() {
            e.unpend(*r);
        }
        let trace: Rc<[ERef]> = Rc::from(&e.trace_buf[frame.fstart..]);
        e.trace_buf.truncate(frame.fstart);
        if let Some(Node::Thunk(t)) = &mut e.slots[s as usize].node {
            t.result = Some(v.clone());
            t.trace = trace.clone();
        }
        if e.history_on {
            e.shist[s as usize].result_meta = m;
        }
        e.log_node(s, frame.version);
        let id = e.eid(demand);
        e.ev(history::Event::ForceEnd(id));
        if let Some(edge) = e.edge_mut(demand) {
            let p = match &edge.action {
                Action::Force(_, p) => p.clone(),
                _ => None,
            };
            edge.action = Action::Force(Some(projected(&p, &v).unwrap_or_else(|| v.clone())), p);
            edge.signaled = false;
            if e.history_on {
                e.hist[demand.idx as usize].meta_times = (frame.meta_begin, m);
            }
        }
        if trace.iter().any(|r| e.signaled(*r)) {
            e.set_signaled(demand, true);
        }
        e.ev(history::Event::UpdateEdge(id));
        e.log_edge(demand);
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(args: &(Cell<u64>, Cell<u64>)) -> u64 {
        get(&args.0) + get(&args.1)
    }
    fn twice(t: &Thunk<u64>) -> u64 {
        2 * force(t)
    }

    #[test]
    fn quiet_sibling_has_a_bounded_reader_list() {
        set_mode(Mode::Performance);
        let x = cell(sym!(x), 0u64);
        let y = cell(sym!(y), 0u64);
        let total = thunk(sym!(sum), add, (x.clone(), y.clone()));
        let root = thunk(sym!(root), twice, total);
        assert_eq!(force(&root), 0);
        for i in 1..=100 {
            put(&x, i % 2);
            assert_eq!(force(&root), 2 * (i % 2));
            let size = graph_size();
            assert_eq!((size.nodes, size.edges, size.readers), (4, 3, 3));
            // Compaction allows a small number of inactive slots.
            with(|e| assert!(e.slots.iter().all(|s| s.readers.len() <= 10)));
        }
        put(&y, 7);
        assert_eq!(force(&root), 14);
    }

    #[test]
    fn repair_reruns_what_changed_only() {
        reset();
        reset_stats();
        let a = cell(sym!(a), 1u64);
        let b = cell(sym!(b), 2u64);
        let s = thunk(sym!(sum), add, (a.clone(), b.clone()));
        let d = thunk(sym!(double), twice, s.clone());
        assert_eq!(force(&d), 6);
        assert_eq!(stats().misses, 2);
        put(&a, 10);
        assert_eq!(force(&d), 24);
        assert_eq!(stats().reevaluations, 2);
        let before = stats();
        assert_eq!(force(&d), 24);
        assert_eq!(stats().reevaluations, before.reevaluations, "nothing changed: nothing reruns");
    }

    #[test]
    fn an_unchanged_result_stops_the_repair() {
        fn parity(c: &Cell<u64>) -> bool {
            (get(c) & 1) == 0
        }
        fn say(t: &Thunk<bool>) -> String {
            if force(t) { "even".into() } else { "odd".into() }
        }
        reset();
        reset_stats();
        let c = cell(sym!(n), 2u64);
        let p = thunk(sym!(parity), parity, c.clone());
        let s = thunk(sym!(say), say, p.clone());
        assert_eq!(force(&s), "even");
        put(&c, 4);
        assert_eq!(force(&s), "even");
        assert_eq!(stats().reevaluations, 1, "parity reran; say was reused, its input unchanged");
    }

    #[test]
    fn names_within_spaces_are_distinct() {
        reset();
        let x = within_space(&sym!(left), || cell(sym!(x), 1u64));
        let y = within_space(&sym!(right), || cell(sym!(x), 2u64));
        assert_ne!(x, y);
        assert_eq!(get(&x) + get(&y), 3);
        assert_eq!(x.name().to_string(), "left(x)");
    }

    #[test]
    fn scratch_puts_the_graph_back() {
        reset();
        let c = cell(sym!(c), 1u64);
        scratch(|| put(&c, 2));
        assert_eq!(peek(&c), Some(1));
    }

    #[test]
    fn a_thunk_put_again_with_equal_arguments_keeps_its_result() {
        fn id(x: &u64) -> u64 {
            *x
        }
        reset();
        reset_stats();
        assert_eq!(memo(sym!(t), id, 7u64), 7);
        assert_eq!(memo(sym!(t), id, 7u64), 7);
        assert_eq!(stats().misses, 1);
        assert_eq!(memo(sym!(t), id, 8u64), 8);
        assert_eq!(stats().misses, 2);
    }
}
