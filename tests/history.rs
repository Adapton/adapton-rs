//! History mode's log against Fumola's own tests' expected events (crates/fumola/tests/test_adapton_graphical.rs):
//! the same events, edge ids, node ids and meta-times for the same programs.
use adapton_rs::history::{Event, NodeId};
use adapton_rs::*;

fn n(i: u64, m: u64) -> NodeId {
    NodeId { space: Some(Symbol::nat(i)), meta_time: m }
}
fn events() -> Vec<(u64, Event)> {
    history().events.iter().map(|e| (e.meta_time, e.event.clone())).collect()
}

fn forty_four(_: &()) -> u64 {
    44
}
fn outer(_: &()) -> u64 {
    memo(Symbol::nat(2), forty_four, ())
}

/// Fumola: `force (1 := thunk { force (2 := thunk { 44 }) })`
#[test]
fn test_events() {
    set_history_mode(true);
    assert_eq!(force(&thunk(Symbol::nat(1), outer, ())), 44);
    use Event::*;
    assert_eq!(
        events(),
        vec![
            (1, AddNode(n(1, 1))),
            (1, AddEdge(1001)),
            (2, AddEdge(1002)),
            (2, ForceBegin(1002, None)),
            (3, AddNode(n(2, 3))),
            (3, AddEdge(1003)),
            (4, AddEdge(1004)),
            (4, ForceBegin(1004, None)),
            (5, ForceEnd(1004)),
            (5, UpdateEdge(1004)),
            (6, ForceEnd(1002)),
            (6, UpdateEdge(1002)),
        ]
    );
}

/// Fumola: three pokes of one cell, the second of an unchanged value
#[test]
fn test_poke_events() {
    set_history_mode(true);
    let c: Cell<u64> = cell(Symbol::nat(7), 0); // (a handle; its put is the first event, unlike Fumola's test)
    reset();
    poke(&c, 1);
    poke(&c, 1);
    poke(&c, 2);
    assert_eq!(events(), vec![(1, Event::PokeNode(n(7, 1))), (3, Event::PokeNode(n(7, 3)))]);
}

fn read(c: &Cell<u64>) -> u64 {
    get(c)
}

/// Fumola: `let p = 7 := 1; let t = 8 := thunk { @p }; force t; poke(7, 2)`: the poke signals the reader
#[test]
fn test_poke_signals() {
    set_history_mode(true);
    let p = cell(Symbol::nat(7), 1u64);
    let t = thunk(Symbol::nat(8), read, p.clone());
    assert_eq!(force(&t), 1);
    poke(&p, 2);
    use Event::*;
    assert_eq!(
        events(),
        vec![
            (1, AddNode(n(7, 1))),
            (1, AddEdge(1001)),
            (2, AddNode(n(8, 2))),
            (2, AddEdge(1002)),
            (3, AddEdge(1003)),
            (3, ForceBegin(1003, None)),
            (4, AddEdge(1004)),
            (5, ForceEnd(1003)),
            (5, UpdateEdge(1003)),
            (6, PokeNode(n(7, 6))),
            (6, SignalingBegin(n(7, 6))),
            (6, EdgeSignaled(1004)),
            (6, EdgeSignaled(1003)),
            (6, SignalingEnd(n(7, 6))),
        ]
    );
    // and a repair after it: the thunk re-evaluated as a new version
    assert_eq!(force(&t), 2);
    let tail: Vec<Event> = events().into_iter().skip(14).map(|(_, e)| e).collect();
    assert!(tail.contains(&RepairEnd(n(8, 2), history::RepairOutcome::Reevaluated)), "{:?}", tail);
}

/// Performance mode keeps no history.
#[test]
fn performance_mode_keeps_none() {
    set_history_mode(false);
    let p = cell(Symbol::nat(7), 1u64);
    let t = thunk(Symbol::nat(8), read, p.clone());
    assert_eq!(force(&t), 1);
    assert!(history().events.is_empty() && history().nodes.is_empty() && history().edges.is_empty());
}

/// The JSON parses into the three parts.
#[test]
fn json_has_three_parts() {
    set_history_mode(true);
    let p = cell(Symbol::nat(7), 1u64);
    let t = thunk(Symbol::nat(8), read, p.clone());
    force(&t);
    let j = history::into_json(&history());
    for k in ["\"events\"", "\"nodes\"", "\"edges\"", "\"type\": \"addNode\"", "\"metaTimes\": [3, 5]"] {
        assert!(j.contains(k), "{k} missing from {j}");
    }
}
