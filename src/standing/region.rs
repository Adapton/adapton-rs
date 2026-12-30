//! Experimental fixed regions for Standing demand. All inputs are owned by
//! the region. Pure maps may depend only on their declared predecessors.
//! This is an optional fast path, separate from v9's ordinary root groups.
//!
//! Build in dependency order, then seal the region with one standing output.
//! Construction evaluates maps eagerly. Each edit marks direct consumers and
//! stabilization runs each affected map at most once, stopping on equality.
//! Use immutable values whose equality implies interchangeability. Discard
//! the session after a panic. Reserve the clock name for this region.

mod blocks;
use crate::history::{StandingAction, StandingEvent};
use crate::{cell, get, put, with, Cell, Symbol};
pub use blocks::{ByteBlocks, LayoutError, PublishError};
use std::{
    any::Any,
    cell::RefCell,
    cmp::Reverse,
    collections::BinaryHeap,
    fmt,
    hash::{Hash, Hasher},
    marker::PhantomData,
    rc::Rc,
};

type Recompute = Box<dyn Fn(&[Slot], &mut dyn Any) -> bool>;
struct Slot {
    value: Box<dyn Any>,
    compute: Option<Recompute>,
    users: Vec<usize>,
    queued: bool,
}
fn read<T: 'static>(slots: &[Slot], index: usize) -> &T {
    slots[index].value.downcast_ref().unwrap()
}

/// A typed connection resolved when the graph is built.
#[derive(Clone)]
pub struct Node<T> {
    id: usize,
    owner: Rc<()>,
    ty: PhantomData<T>,
}

/// An editable source. Derived nodes cannot be written.
#[derive(Clone)]
pub struct Input<T>(Node<T>);
impl<T> Input<T> {
    /// Return this input's read-only connection.
    pub fn watch(&self) -> &Node<T> {
        &self.0
    }
}

/// A builder for one fixed acyclic graph. No mutable topology after observe.
pub struct Region {
    history_id: usize,
    writer_session: Option<Rc<()>>,
    owner: Rc<()>,
    slots: Vec<Slot>,
    ready: BinaryHeap<Reverse<usize>>,
    clock_read: bool,
}
impl Default for Region {
    fn default() -> Self {
        Self::new()
    }
}
impl Region {
    fn record(&self, action: StandingAction) {
        if self.history_id != 0 || matches!(action, StandingAction::Reject { .. }) {
            with(|e| {
                if e.history_on {
                    e.history.standing.push_back(StandingEvent {
                        meta_time: e.meta,
                        region: self.history_id,
                        action,
                    });
                }
            });
        }
    }
    /// Start an empty graph. Add inputs and pure maps in dependency order.
    pub fn new() -> Self {
        Self {
            owner: Rc::new(()),
            history_id: 0,
            writer_session: None,
            slots: Vec::new(),
            ready: BinaryHeap::new(),
            clock_read: false,
        }
    }
    fn index<T>(&self, node: &Node<T>) -> usize {
        assert!(Rc::ptr_eq(&self.owner, &node.owner), "foreign region");
        node.id
    }
    fn add<T: 'static>(&mut self, value: T, compute: Option<Recompute>) -> Node<T> {
        let id = self.slots.len();
        self.slots.push(Slot {
            value: Box::new(value),
            compute,
            users: vec![],
            queued: false,
        });
        Node {
            id,
            owner: self.owner.clone(),
            ty: PhantomData,
        }
    }
    /// Allocate an editable source with the supplied initial value.
    pub fn input<T: 'static>(&mut self, value: T) -> Input<T> {
        Input(self.add(value, None))
    }
    fn derive<T: PartialEq + 'static>(
        &mut self,
        deps: &[usize],
        f: impl Fn(&[Slot]) -> T + 'static,
    ) -> Node<T> {
        let initial = f(&self.slots);
        let compute = move |slots: &[Slot], value: &mut dyn Any| {
            let next = f(slots);
            let old = value.downcast_mut::<T>().unwrap();
            if *old == next {
                return false;
            }
            *old = next;
            true
        };
        let node = self.add(initial, Some(Box::new(compute)));
        for &dep in deps {
            self.slots[dep].users.push(node.id);
        }
        node
    }
    /// Apply a pure function to one node in this region.
    pub fn map<A: 'static, T: PartialEq + 'static>(
        &mut self,
        a: &Node<A>,
        f: impl Fn(&A) -> T + 'static,
    ) -> Node<T> {
        let i = self.index(a);
        self.derive(&[i], move |s| f(read(s, i)))
    }
    /// Combine two nodes in this region with a pure function.
    pub fn map2<A: 'static, B: 'static, T: PartialEq + 'static>(
        &mut self,
        a: &Node<A>,
        b: &Node<B>,
        f: impl Fn(&A, &B) -> T + 'static,
    ) -> Node<T> {
        let i = self.index(a);
        let j = self.index(b);
        self.derive(&[i, j], move |s| f(read(s, i), read(s, j)))
    }
    /// Collect nodes in slice order, propagating only on a changed vector.
    pub fn all<T: Clone + PartialEq + 'static>(&mut self, nodes: &[Node<T>]) -> Node<Vec<T>> {
        let deps: Vec<_> = nodes.iter().map(|n| self.index(n)).collect();
        let ids = deps.clone();
        self.derive(&deps, move |s| {
            ids.iter().map(|&i| read::<T>(s, i).clone()).collect()
        })
    }
    /// Seal the graph. The named clock connects ordinary Adapton readers
    /// to this output, even if an ordinary reader runs before stabilization.
    pub fn observe<T: 'static>(self, root: &Node<T>, clock: Symbol) -> Standing<T> {
        let id = self.index(root);
        let session = super::editor().expect("observe outside editor");
        if let Some(owner) = &self.writer_session {
            assert!(Rc::ptr_eq(owner, &session), "stale writer");
        }
        let clock = cell(clock, 0usize);
        Standing {
            reader: Reader {
                state: Rc::new(RefCell::new(self)),
                session,
                clock,
                id,
                ty: PhantomData,
            },
            epoch: 0,
        }
    }
    fn schedule(&mut self, id: usize) {
        let (done, rest) = self.slots.split_at_mut(id + 1);
        for &next in &done[id].users {
            let user = &mut rest[next - id - 1];
            if !user.queued {
                user.queued = true;
                self.ready.push(Reverse(next));
            }
        }
    }
    fn settle(&mut self) {
        while let Some(Reverse(id)) = self.ready.pop() {
            let (before, rest) = self.slots.split_at_mut(id);
            let slot = &mut rest[0];
            slot.queued = false;
            if slot.compute.as_ref().unwrap()(before, slot.value.as_mut()) {
                self.schedule(id);
            }
        }
    }
}

/// A unique editor for a sealed region.
pub struct Standing<T> {
    reader: Reader<T>,
    epoch: usize,
}
impl<T: Clone + 'static> Standing<T> {
    /// Return a cloneable handle for ordinary dependent thunks.
    pub fn reader(&self) -> Reader<T> {
        self.reader.clone()
    }
    fn check(&self) {
        let session = super::editor().expect("standing operation outside editor");
        assert!(Rc::ptr_eq(&session, &self.reader.session), "stale region");
    }
    /// Replace a local input in the original editor session. Equal writes are ignored.
    pub fn set<A: PartialEq + 'static>(&mut self, input: &Input<A>, value: A) {
        self.check();
        let mut region = self.reader.state.borrow_mut();
        let id = region.index(input.watch());
        let old = region.slots[id].value.downcast_mut::<A>().unwrap();
        if *old == value {
            return;
        }
        *old = value;
        region.schedule(id);
        // Once invalidated, every ordinary consumer stays stale until
        // someone actually reads the clock again. Editor reads never arm it.
        if std::mem::take(&mut region.clock_read) {
            self.epoch = self.epoch.checked_add(1).unwrap();
            put(&self.reader.clock, self.epoch);
        }
    }
    /// Drain pending repairs in the original editor session.
    pub fn stabilize(&self) {
        self.check();
        let mut r = self.reader.state.borrow_mut();
        r.record(StandingAction::Stabilize);
        r.settle();
    }
    /// Stabilize if needed and clone the output for the editor.
    pub fn value(&self) -> T {
        self.check();
        self.reader.current(StandingAction::Value)
    }
}

/// A dependency for ordinary thunks. Equality and hashing use region identity.
#[derive(Clone)]
pub struct Reader<T> {
    state: Rc<RefCell<Region>>,
    session: Rc<()>,
    clock: Cell<usize>,
    id: usize,
    ty: PhantomData<T>,
}
impl<T> PartialEq for Reader<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.state, &other.state)
    }
}
impl<T> Eq for Reader<T> {}
impl<T> Hash for Reader<T> {
    fn hash<H: Hasher>(&self, h: &mut H) {
        Rc::as_ptr(&self.state).hash(h)
    }
}
impl<T> fmt::Debug for Reader<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Reader").field(&self.id).finish()
    }
}
impl<T: Clone + 'static> Reader<T> {
    fn current(&self, action: StandingAction) -> T {
        let mut region = self.state.borrow_mut();
        region.record(action);
        region.settle();
        read::<T>(&region.slots, self.id).clone()
    }
    /// Record an ordinary dependency and demand the current output.
    pub fn read(&self) -> T {
        assert!(
            with(|e| Rc::ptr_eq(&e.session, &self.session)),
            "stale reader"
        );
        get(&self.clock);
        self.state.borrow_mut().clock_read = true;
        self.current(StandingAction::Read)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{force, reset, thunk};
    #[test]
    fn nested_panel_and_cutoff() {
        reset();
        let mut r = Region::new();
        let a = r.input(1);
        let b = r.input(2);
        let parity = r.map(a.watch(), |v| v % 2);
        let sum = r.map2(&parity, b.watch(), |x, y| x + y);
        let pair = r.map2(&sum, &sum, |x, y| x + y);
        let mut g = r.observe(&pair, Symbol::text("clock"));
        let panel = thunk(Symbol::text("panel"), Reader::read, g.reader());
        assert_eq!(force(&panel), 6);
        g.set(&a, 3);
        g.set(&b, 4);
        assert_eq!(force(&panel), 10);
        g.set(&a, 2);
        g.stabilize();
        assert_eq!(g.value(), 8);
        assert_eq!(force(&panel), 8);
        g.set(&b, 99);
        g.set(&b, 4);
        assert_eq!(g.value(), 8);
    }
    #[test]
    fn coalesce_until_either_reader_demands_again() {
        reset();
        let mut r = Region::new();
        let src = r.input(0);
        let mut g = r.observe(src.watch(), Symbol::text("clock"));
        let p = thunk(Symbol::text("one"), Reader::read, g.reader());
        let q = thunk(Symbol::text("two"), Reader::read, g.reader());
        assert_eq!((force(&p), force(&q)), (0, 0));
        for x in 1..10 {
            g.set(&src, x);
            assert_eq!(g.value(), x);
        }
        assert_eq!(g.epoch, 1);
        assert_eq!(force(&p), 9);
        g.set(&src, 10);
        assert_eq!(g.epoch, 2);
        assert_eq!((force(&q), force(&p)), (10, 10));
    }
    #[test]
    #[should_panic(expected = "stale region")]
    fn reject_stale_session() {
        reset();
        let mut r = Region::new();
        let src = r.input(0);
        let g = r.observe(src.watch(), Symbol::text("clock"));
        reset();
        g.value();
    }
    #[test]
    #[should_panic(expected = "foreign region")]
    fn reject_foreign_input() {
        let mut a = Region::new();
        let input = a.input(1);
        Region::new().map(input.watch(), |n| n + 1);
    }
}
