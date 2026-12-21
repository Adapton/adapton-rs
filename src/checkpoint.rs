//! Settled comparisons keep immutable runtime values for one baseline per root.
//! No value is reconstructed from a display string or read through a pointer.
use super::{history::*, *};

#[derive(Clone)]
struct Stored {
    id: NodeId,
    kind: &'static str,
    value: Option<Val>,
}

#[derive(Clone)]
pub(super) struct Baseline {
    count: usize,
    slots: Vec<Option<Stored>>,
}

fn compare(a: Option<&Stored>, b: Option<&Stored>) -> Comparison {
    let relation = match (a, b) {
        (_, None) => "absent",
        (_, Some(y)) if y.value.is_none() => "unevaluated",
        (None, _) => "new",
        (Some(x), Some(y)) => match (&x.value, &y.value) {
            (Some(v), Some(w)) if x.kind == y.kind => {
                if Rc::ptr_eq(v, w) || v.eq_dyn(&**w) { "same" } else { "changed" }
            }
            _ => "unknown",
        },
    };
    Comparison {
        before: a.map(|x| x.id.clone()),
        after: b.map(|x| x.id.clone()),
        kind: b.or(a).unwrap().kind,
        relation,
    }
}

/// Capture immediately after forcing this root from the outer caller.
/// Does nothing in either performance mode. A reset starts a new run.
pub fn checkpoint<T>(root: &Thunk<T>) {
    with(|e| {
        if !e.history_on { return; }
        assert!(e.stack.is_empty(), "checkpoint inside a thunk");
        let demand = match e.history.events.back().map(|x| &x.event) {
            Some(Event::ForceEnd(id) | Event::UpdateEdge(id)) => *id,
            _ => panic!("checkpoint requires a completed force"),
        };
        let edge = &e.history.edges.iter().rev().find(|x| x.edge_id == demand).unwrap().edge;
        assert!(edge.source.space.is_none() && edge.target.space.as_ref() == Some(&root.name),
                "checkpoint root differs from the completed demand");
        let slot = e.slot_find(&root.name).unwrap();
        let old = e.baselines.get(&slot);
        let count = e.history.events.len();
        let previous = old.map(|b| b.count);
        assert!(previous != Some(count), "duplicate checkpoint");
        // Slot IDs are stable within a run. Never keep a pointer to a mutable slot.
        let mut comparisons = Vec::new();
        let mut slots = Vec::with_capacity(e.slots.len());
        for (i, s) in e.slots.iter().enumerate() {
            let before = old.and_then(|b| b.slots.get(i)).and_then(Option::as_ref);
            let after = s.node.as_ref().map(|node| {
                let (kind, value) = match node {
                    super::Node::Cell(v) => ("cell", Some(v.clone())),
                    super::Node::Thunk(t) => ("result", t.result.clone()),
                };
                Stored { id: e.node_id(i as SlotId), kind, value }
            });
            if before.is_some() || after.is_some() {
                comparisons.push(compare(before, after.as_ref()));
            }
            slots.push(after);
        }
        let root = e.node_id(slot);
        e.history.checkpoints.push_back(Checkpoint { count, previous, root, comparisons });
        e.baselines.insert(slot, Baseline {count, slots});
    })
}
