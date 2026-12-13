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
//! The engine is per thread ([`reset`] starts it afresh). Everything is single-threaded, as Fumola's is.
//!
//! ## Collections
//!
//! [`list`] (cells linked by name, with an editor) and [`level_tree`] (Pugh and Teitelbaum's level trees, the chunked
//! merge sort with lazy merges, and demand stopped at a level boundary) are Fumola's `List` and `levelTree`, ported
//! to this API with the same shapes and the same costs: what is constant, linear or logarithmic there is here.
#![warn(missing_docs)]   // (every public item documented: CI's clippy -D warnings keeps it at 100%)

use std::any::Any;
use std::cell::RefCell;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::rc::Rc;

use im_rc::{HashMap, OrdSet};

mod symbol;
pub use symbol::{geometric_pack, Kind, Symbol, LEVEL_UNIT};

pub mod counters;
pub mod level_tree;
pub mod list;
pub mod random;

/// What the graph can hold: a cell's value, a thunk's result, a thunk's arguments. Implemented for every type with
/// these traits. `Eq` decides whether a value changed; `Hash` and `Debug` serve keys and introspection.
pub trait Data: Clone + fmt::Debug + Eq + Hash + 'static {}
impl<T: Clone + fmt::Debug + Eq + Hash + 'static> Data for T {}

// ---- values, type-erased

trait DynVal {
    fn any(&self) -> &dyn Any;
    fn eq_dyn(&self, other: &dyn DynVal) -> bool;
    fn debug(&self) -> String;
}
impl<T: Data> DynVal for T {
    fn any(&self) -> &dyn Any {
        self
    }
    fn eq_dyn(&self, other: &dyn DynVal) -> bool {
        other.any().downcast_ref::<T>().is_some_and(|o| o == self)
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
}

// ---- the graph

type EdgeId = u64;

#[derive(Clone)]
enum Action {
    /// a cell read, with the value seen
    Get(Val),
    /// a thunk forced, with the result seen (`None` while the force is under way)
    Force(Option<Val>),
    /// (history mode) an allocation: a put under this name, with what it put (Fumola's `Action::Put`). Never signaled
    /// and never misaligned: an allocation is no observation of what the name later holds.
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
}

/// (history mode) on when ADAPTON_HISTORY=1, read once per thread
fn history_on() -> bool {
    thread_local!(static ON: bool = std::env::var("ADAPTON_HISTORY").is_ok_and(|v| v == "1"));
    ON.with(|o| *o)
}

#[derive(Clone)]
struct Edge {
    /// the thunk whose trace this edge is in; `None` for the top level, outside every thunk
    source: Option<Symbol>,
    target: Symbol,
    action: Action,
    /// marked by a change upstream; cleared when a repair finds the value seen still holds
    signaled: bool,
}

#[derive(Clone)]
struct ThunkNode {
    body: Rc<dyn Body>,
    space: Option<Symbol>,
    result: Option<Val>,
    trace: Rc<Vec<EdgeId>>,
}

#[derive(Clone)]
enum Node {
    Cell(Val),
    Thunk(ThunkNode),
}

#[derive(Clone)]
struct Frame {
    node: Symbol,
    trace: Vec<EdgeId>,
    saved_space: Option<Symbol>,
}

/// The engine's state; persistent maps, so that [`scratch`] can save and restore it in O(1).
#[derive(Clone, Default)]
struct Engine {
    nodes: HashMap<Symbol, Node>,
    edges: HashMap<EdgeId, Edge>,
    /// every edge that reads a node, in the order made (an ordered set: insert and remove O(log n))
    readers: HashMap<Symbol, OrdSet<EdgeId>>,
    /// the top level's newest edge to each target: the only one that matters, nothing repairs the top level
    top_edges: HashMap<Symbol, EdgeId>,
    next_edge: EdgeId,
    stack: Vec<Frame>,
    space: Option<Symbol>,
}

thread_local! {
    static ENGINE: RefCell<Engine> = RefCell::new(Engine::default());
    static STATS: std::cell::Cell<Stats> = std::cell::Cell::new(Stats::default());
}
/// (debugging) every thunk with a cached result
#[doc(hidden)]
pub fn debug_cached_thunks() -> Vec<Symbol> {
    with(|e| e.nodes.iter().filter(|(_, n)| matches!(n, Node::Thunk(t) if t.result.is_some())).map(|(k, _)| k.clone()).collect())
}
/// (debugging) whether the thunk's trace holds a signaled edge (a force would repair it), and the trace's length
#[doc(hidden)]
pub fn debug_dirty(name: &Symbol) -> Option<(bool, usize)> {
    with(|e| match e.nodes.get(name) {
        Some(Node::Thunk(t)) => Some((t.trace.iter().any(|id| e.edges.get(id).is_none_or(|x| x.signaled)), t.trace.len())),
        _ => None,
    })
}
/// (debugging) a thunk's cached result, and what evaluating it again now gives, in a scratch copy of the graph (the
/// thunk's own cache dropped; everything else as it stands): their `Debug` forms, if it has a cached result
#[doc(hidden)]
pub fn debug_recompute(name: &Symbol) -> Option<(String, String)> {
    let cached = with(|e| match e.nodes.get(name) {
        Some(Node::Thunk(t)) => t.result.as_ref().map(|r| r.debug()),
        _ => None,
    })?;
    let again = scratch(|| {
        with(|e| {
            if let Some(Node::Thunk(t)) = e.nodes.get_mut(name) {
                t.result = None;
            }
        });
        evaluate(name).debug()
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
    fn new_edge(&mut self, target: Symbol, action: Action) -> EdgeId {
        let id = self.next_edge;
        self.next_edge += 1;
        let source = self.stack.last().map(|f| f.node.clone());
        match self.stack.last_mut() {
            Some(frame) => frame.trace.push(id),
            // (performance mode) the top level's newest edge to each target replaces the earlier ones; history mode keeps
            // them all, as Fumola's does
            None if !history_on() => {
                if let Some(old) = self.top_edges.insert(target.clone(), id) {
                    self.remove_edge(old);
                }
            }
            None => {}
        }
        let mut set = self.readers.get(&target).cloned().unwrap_or_default();
        set.insert(id);
        self.readers.insert(target.clone(), set);
        self.edges.insert(id, Edge { source, target, action, signaled: false });
        id
    }
    /// whether the thunk under `id` has a signaled edge in its trace
    fn thunk_dirty(&self, id: &Symbol) -> bool {
        match self.nodes.get(id) {
            Some(Node::Thunk(t)) => t.trace.iter().any(|x| self.edges.get(x).is_some_and(|e| e.signaled)),
            _ => false,
        }
    }
    fn remove_edge(&mut self, id: EdgeId) {
        if let Some(edge) = self.edges.remove(&id) {
            if let Some(set) = self.readers.get_mut(&edge.target) {
                set.remove(&id);
            }
        }
    }
    /// Signaling, as Fumola's (`graphical::signal`; Algorithm 1 lines 1-5 with the recipe's refinements): from the node
    /// a put changed, mark each reader edge that is not already marked and whose recorded action is misaligned with the
    /// new contents, then go on through each marked edge's source. A `Get` is misaligned only when the value it saw
    /// differs from `new` (`DT-stillClean` otherwise); a force always is. Past the first hop only forces are followed:
    /// a marked edge's source is a thunk whose *result* may now differ, and only its forcers observed that. An edge
    /// already marked stops the walk (`DT-alreadyDirty`): every edge into its source is marked already.
    fn signal(&mut self, target: &Symbol, new: Option<&Val>) {
        // Nominal Adapton's dirty-paths-in marks allocation edges too (Figure 6; section 5.2's reset "dirties any incoming
        // edges"): an allocation edge to `target` that recorded something other than what it holds now is misaligned,
        // its source having returned a handle to a name another put has since given other contents. Repair then checks
        // it by consistent-action and re-evaluates the source (^ticket(1048): without this, a merge's rest thunk whose
        // name moved to another allocator kept its old result, and a sort after a few edits lost an element)
        let now: Option<Node> = self.nodes.get(target).cloned();
        let mut work: Vec<(Symbol, bool)> = vec![(target.clone(), false)];
        while let Some((t, forces_only)) = work.pop() {
            let ids = match self.readers.get(&t) {
                Some(ids) => ids.clone(),
                None => continue,
            };
            for id in ids.iter() {
                if let Some(edge) = self.edges.get_mut(id) {
                    if edge.signaled {
                        continue;
                    }
                    let misaligned = match &edge.action {
                        Action::Get(seen) => !forces_only && new.is_none_or(|n| !seen.eq_dyn(&**n)),
                        Action::Force(_) => true,
                        Action::Put(a) => !forces_only && now.as_ref().is_some_and(|n| !a.same(n)),
                    };
                    if !misaligned {
                        continue;
                    }
                    edge.signaled = true;
                    if log_on() {
                        eprintln!("signal edge {id} -> {t} from {:?}", edge.source.as_ref().map(|s| s.to_string()));
                    }
                    if let Some(src) = &edge.source {
                        work.push((src.clone(), true));
                    }
                }
            }
        }
    }
    /// put `node` under `id`: nothing if the same is there already; else the old one (and a thunk's trace) replaced,
    /// and its readers signaled
    fn put(&mut self, id: &Symbol, node: Node) {
        let existed = match self.nodes.get(id) {
            Some(old) => {
                let same = match (old, &node) {
                    (Node::Cell(a), Node::Cell(b)) => a.eq_dyn(&**b),
                    (Node::Thunk(a), Node::Thunk(b)) => a.space == b.space && a.body.same(&*b.body),
                    _ => false,
                };
                if same {
                    if log_on() {
                        eprintln!("put {id}: same, kept");
                    }
                    // Fumola's matched put: an allocation edge, nothing else (at the top level, history mode only)
                    if history_on() || !self.stack.is_empty() {
                        self.new_edge(id.clone(), Action::Put(Alloc::of(&node)));
                    }
                    return;
                }
                if history_on() {
                    self.check_double_use(id, &node);
                }
                if log_on() {
                    eprintln!("put {id}: replaced, by {:?}", self.stack.last().map(|f| f.node.to_string()));
                }
                if let Node::Thunk(t) = old {
                    for e in t.trace.clone().iter() {
                        self.remove_edge(*e);
                    }
                }
                true
            }
            None => {
                if log_on() {
                    eprintln!("put {id}: new, by {:?}", self.stack.last().map(|f| f.node.to_string()));
                }
                false
            }
        };
        let new = match &node {
            Node::Cell(v) => Some(v.clone()),
            Node::Thunk(_) => None,
        };
        let alloc = if history_on() || !self.stack.is_empty() { Some(Alloc::of(&node)) } else { None };
        self.nodes.insert(id.clone(), node);
        if let Some(a) = alloc {
            self.new_edge(id.clone(), Action::Put(a));
        }
        if existed {
            self.signal(id, new.as_ref());
        }
    }
    /// (history mode) Nominal Adapton's double use of one name, asked at the put, as Fumola's `check_double_use`: a
    /// thunk whose body is running holds an allocation edge to this name recording something else. Then one evaluation
    /// has used the name for two different things. Panics, naming the put and the thunk.
    fn check_double_use(&self, id: &Symbol, node: &Node) {
        if self.stack.is_empty() {
            return; // an editor's put
        }
        let ids = match self.readers.get(id) {
            Some(ids) => ids,
            None => return,
        };
        for eid in ids.iter() {
            if let Some(edge) = self.edges.get(eid) {
                if let Action::Put(a) = &edge.action {
                    if !a.same(node) {
                        if let Some(src) = &edge.source {
                            if self.stack.iter().any(|f| &f.node == src) {
                                panic!("adapton_rs: double use of `{id}`: `{src}`, still running, allocated something else under it (edge {eid}); now `{}` puts another", self.stack.last().unwrap().node);
                            }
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
        e.put(&id, Node::Cell(Rc::new(value)));
        id
    });
    stat(|s| s.puts += 1);
    Cell { name: id, _t: PhantomData }
}

/// Put a new value in a cell through its handle (Fumola: `c := value`, with `c` a pointer): nothing changes if the
/// value is equal to the one there; otherwise everything that read the cell is marked for repair.
pub fn put<T: Data>(c: &Cell<T>, value: T) {
    with(|e| e.put(&c.name, Node::Cell(Rc::new(value))));
    stat(|s| s.puts += 1);
}

/// Read a cell (Fumola: `@c`), recording the read as an edge of the current thunk (or of the top level).
pub fn get<T: Data>(c: &Cell<T>) -> T {
    let v = with(|e| {
        let v = match e.nodes.get(&c.name) {
            Some(Node::Cell(v)) => v.clone(),
            Some(Node::Thunk(_)) => panic!("adapton_rs: get of `{}`, a thunk; force it", c.name),
            None => panic!("adapton_rs: get of `{}`, which no cell is named", c.name),
        };
        e.new_edge(c.name.clone(), Action::Get(v.clone()));
        v
    });
    stat(|s| s.gets += 1);
    downcast(&v, "cell", &c.name)
}

/// Put a thunk named `name` in the current space (Fumola: `name := thunk { body }`): forcing it runs `f(&args)` within
/// this space. If the name already holds a thunk with the same function and equal arguments, that thunk is kept, with
/// its result; otherwise it is replaced, and everything that forced it is marked for repair.
pub fn thunk<A: Data, T: Data>(name: Symbol, f: fn(&A) -> T, args: A) -> Thunk<T> {
    let id = with(|e| {
        let id = e.resolve(&name);
        let node = ThunkNode { body: Rc::new(FnBody { f, args }), space: e.space.clone(), result: None, trace: Rc::new(vec![]) };
        e.put(&id, Node::Thunk(node));
        id
    });
    stat(|s| s.puts += 1);
    Thunk { name: id, _t: PhantomData }
}

/// Force a thunk (Fumola: `force t`): its result, computed now, repaired, or reused, and the force recorded as an edge.
pub fn force<T: Data>(t: &Thunk<T>) -> T {
    let eid = with(|e| e.new_edge(t.name.clone(), Action::Force(None)));
    let v = compute(&t.name);
    with(|e| {
        // (^ticket(1048), as Fumola's force_end) a thunk dirtied while it ran -- a later re-evaluation re-allocated a
        // name it had already used -- ends with a signaled edge in its trace; its demand edge stays signaled, so its
        // forcer does not take the value as aligned (Nominal Adapton's all-clean-out)
        let dirty = e.thunk_dirty(&t.name);
        if let Some(edge) = e.edges.get_mut(&eid) {
            edge.action = Action::Force(Some(v.clone()));
            edge.signaled = dirty;
        }
    });
    stat(|s| s.forces += 1);
    downcast(&v, "thunk", &t.name)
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

/// Read a cell without recording an edge (Fumola: `A.peek`); `None` if it is not a cell holding a `T`.
pub fn peek<T: Data>(c: &Cell<T>) -> Option<T> {
    with(|e| match e.nodes.get(&c.name) {
        Some(Node::Cell(v)) => v.any().downcast_ref::<T>().cloned(),
        _ => None,
    })
}

/// A thunk's cached result, if it has one, without forcing it or recording an edge.
pub fn peek_thunk<T: Data>(t: &Thunk<T>) -> Option<T> {
    with(|e| match e.nodes.get(&t.name) {
        Some(Node::Thunk(n)) => n.result.as_ref().and_then(|v| v.any().downcast_ref::<T>().cloned()),
        _ => None,
    })
}

/// Write a cell without signaling its readers (Fumola: `A.poke`): for bookkeeping the computation does not depend on.
pub fn poke<T: Data>(c: &Cell<T>, value: T) {
    with(|e| {
        e.nodes.insert(c.name.clone(), Node::Cell(Rc::new(value)));
    })
}

/// Run `f`, then put the graph back as it was before (Fumola: `A.scratch(thunk { .. })`): for trying an edit and its
/// repair, and measuring them, without keeping either. O(1): the graph's maps are persistent.
pub fn scratch<R>(f: impl FnOnce() -> R) -> R {
    let saved = with(|e| e.clone());
    let r = f();
    with(|e| *e = saved);
    r
}

/// Start the engine afresh: no nodes, no edges (Fumola: `A.reset()`). Statistics are kept; [`reset_stats`] clears them.
pub fn reset() {
    with(|e| *e = Engine::default());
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
}
/// The engine's statistics.
pub fn stats() -> Stats {
    STATS.with(|s| s.get())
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
    /// edges, in thunks' traces and the top level's
    pub edges: usize,
    /// entries of the readers' index (one per edge)
    pub readers: usize,
}
/// The graph's size now.
pub fn graph_size() -> GraphSize {
    with(|e| GraphSize { nodes: e.nodes.len(), edges: e.edges.len(), readers: e.readers.iter().map(|(_, s)| s.len()).sum() })
}

// ---- force, repair, evaluate

enum State {
    Cached(Val, Rc<Vec<EdgeId>>),
    Fresh,
}

fn compute(id: &Symbol) -> Val {
    let state = with(|e| match e.nodes.get(id) {
        Some(Node::Thunk(t)) => match &t.result {
            Some(r) => State::Cached(r.clone(), t.trace.clone()),
            None => State::Fresh,
        },
        Some(Node::Cell(_)) => panic!("adapton_rs: force of `{}`, a cell; get it", id),
        None => panic!("adapton_rs: force of `{}`, which no thunk is named", id),
    });
    match state {
        State::Cached(result, trace) => {
            if clean(&trace) {
                if log_on() {
                    eprintln!("force {id}: cached, clean");
                }
                stat(|s| s.reuses += 1);
                result
            } else {
                if log_on() {
                    eprintln!("force {id}: re-evaluated");
                }
                stat(|s| s.reevaluations += 1);
                evaluate(id)
            }
        }
        State::Fresh => {
            if log_on() {
                eprintln!("force {id}: fresh");
            }
            stat(|s| s.misses += 1);
            evaluate(id)
        }
    }
}

/// Algorithm 1's walk of a trace: true if every edge still holds (each marked one checked, in order, and realigned)
fn clean(trace: &[EdgeId]) -> bool {
    // (^ticket(1048)) Nominal Adapton's force needs all-clean-out at the end: a walk can be overtaken by a re-allocation
    // further along it that signals an edge it already passed; then it walks again
    loop {
        if !clean_once(trace) {
            return false;
        }
        if !with(|e| trace.iter().any(|id| e.edges.get(id).is_some_and(|x| x.signaled))) {
            return true;
        }
    }
}
fn clean_once(trace: &[EdgeId]) -> bool {
    for id in trace {
        let edge = match with(|e| e.edges.get(id).cloned()) {
            Some(edge) => edge,
            None => return false,
        };
        if !edge.signaled {
            continue;
        }
        let holds = match &edge.action {
            Action::Get(seen) => with(|e| match e.nodes.get(&edge.target) {
                Some(Node::Cell(now)) => now.eq_dyn(&**seen),
                _ => false,
            }),
            Action::Force(Some(seen)) => {
                let exists = with(|e| matches!(e.nodes.get(&edge.target), Some(Node::Thunk(_))));
                // (^ticket(1048)) realigned only if the target is itself all clean now
                exists && compute(&edge.target).eq_dyn(&**seen) && !with(|e| e.thunk_dirty(&edge.target))
            }
            Action::Force(None) => false,
            // Nominal Adapton's consistent-action for an allocation: what it allocated is what the name holds now
            Action::Put(a) => with(|e| e.nodes.get(&edge.target).is_some_and(|n| a.same(n))),
        };
        if !holds {
            return false;
        }
        with(|e| {
            if let Some(edge) = e.edges.get_mut(id) {
                edge.signaled = false;
            }
        });
    }
    true
}

fn evaluate(id: &Symbol) -> Val {
    let body = with(|e| {
        let t = match e.nodes.get(id) {
            Some(Node::Thunk(t)) => t.clone(),
            _ => unreachable!(),
        };
        if e.stack.iter().any(|f| &f.node == id) {
            panic!("adapton_rs: `{}` forces itself", id);
        }
        for old in t.trace.iter() {
            e.remove_edge(*old);
        }
        let saved_space = std::mem::replace(&mut e.space, t.space.clone());
        e.stack.push(Frame { node: id.clone(), trace: vec![], saved_space });
        t.body
    });
    let v = body.run();
    with(|e| {
        let frame = e.stack.pop().expect("adapton_rs: the stack");
        e.space = frame.saved_space;
        if let Some(Node::Thunk(t)) = e.nodes.get_mut(id) {
            t.result = Some(v.clone());
            t.trace = Rc::new(frame.trace);
        }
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
