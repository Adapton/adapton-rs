//! The graph's history, kept in history mode (`ADAPTON_HISTORY=1`): every event, every node version and every edge as
//! it was made or changed, in the order they happened. It is Fumola's `History` (`fumola/system/adapton.fumola`'s
//! `PeekInfo`) with the same three parts, the same events and the same identities, so the three implementations of
//! Adapton in the Adapton organization (Fumola, adapton-rs, adapton-ml) can compare logs of one program. Values and thunk
//! bodies are kept as text, as Rust's `Debug` prints them: each language shows its own values its own way.
//!
//! - A **meta-time** counts the engine's steps, as Fumola's: one more at each put, poke, get, force, end of an
//!   evaluation, and re-evaluation. Every item carries the meta-time it was made at.
//! - A **node id** is (space, time, meta-time): the node's full name, the time (always `Now` here: adapton-rs has no
//!   symbolic time), and the meta-time of the version (each put of new contents, and each re-evaluation, makes a new
//!   version). The top level is the root node, `(Here, Now, 0)`.
//! - An **edge id** counts from 1001, as Fumola's.
//!
//! [`into_json`] writes a history in the JSON that Fumola's `IntoJSON` writes (its `fromEvents`,
//! `fromNodeHistoryItems` and `fromEdgeHistoryItems`, in one object).

use crate::Symbol;

/// A meta-time: the engine's step count.
pub type MetaTime = u64;
/// An edge's id.
pub type EdgeId = u64;

/// A node's identity (Fumola: `NodeId = (Space, Time, MetaTime)`): its name, or `None` for the top level (Fumola's
/// `Here`), and the meta-time of its version. The time is always `Now`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NodeId {
    /// the node's full name (`None`: the top level)
    pub space: Option<Symbol>,
    /// the meta-time at which this version was made
    pub meta_time: MetaTime,
}

/// How a repair ended (Fumola: `RepairOutcome`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RepairOutcome {
    /// every edge realigned: the cached result stands
    Aligned,
    /// an edge could not be realigned: a new version was evaluated
    Reevaluated,
}

/// What happened (Fumola: `Event`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Event {
    /// a put made a node (a version)
    AddNode(NodeId),
    /// a poke made a node (a version): no allocation edge follows; its readers are signaled as a put's
    PokeNode(NodeId),
    /// an edge was made
    AddEdge(EdgeId),
    /// a completed force updated its edge (its action, meta-times and status)
    UpdateEdge(EdgeId),
    /// an edge left the live graph: a re-evaluated thunk's old trace
    RemoveEdge(EdgeId),
    /// a force began by this edge; with the meta-time of the cached result when it found one
    ForceBegin(EdgeId, Option<MetaTime>),
    /// the force by this edge ended
    ForceEnd(EdgeId),
    /// a put changed a node with readers: between these two, the edges that observed the old contents, and the force
    /// edges upstream of them, are marked signaled; the node is the new version the put made
    SignalingBegin(NodeId),
    /// signaling from this node ended
    SignalingEnd(NodeId),
    /// signaling marked this edge
    EdgeSignaled(EdgeId),
    /// a force of a thunk whose trace holds a signaled edge began repairing it
    RepairBegin(NodeId),
    /// that repair ended, and how
    RepairEnd(NodeId, RepairOutcome),
    /// a repair found this edge consistent again
    EdgeAligned(EdgeId),
    /// a timed span begins here ([`time_begin`](crate::time_begin)): where the clock starts, placed in the history so
    /// that every implementation times the same span; it takes no meta-time
    TimeBegin(String),
    /// the timed span ends here, with what the engine counted within it: puts, gets, forces, misses, re-evaluations
    /// and reuses, in that order (the standard's third part)
    TimeEnd(String, [u64; 6]),
}

/// A node as it stood (Fumola: `Node`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Node {
    /// a cell, and its value (as text)
    NonThunk {
        /// the value, as `Debug` prints it
        value: String,
    },
    /// a thunk
    Thunk {
        /// its body (its arguments, as `Debug` prints them)
        body: String,
        /// its trace: the edges it made, in order
        trace: Vec<EdgeId>,
        /// the space its body runs in (`None`: the top)
        space: Option<Symbol>,
        /// its cached result and the meta-time it was made at, if any
        result: Option<(MetaTime, String)>,
    },
}

/// What an edge records (Fumola: `Action`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    /// a force under way: the thunk forced
    ForceBegin {
        /// the thunk's body, as text
        thunk: String,
        /// the projection, if the force is projected (module [`proj`](crate::proj)), as text
        projection: Option<String>,
    },
    /// a completed force: the thunk and the result seen
    Force {
        /// the thunk's body, as text
        thunk: String,
        /// the result seen (its projected part), as text
        value: String,
        /// the projection, if any, as text
        projection: Option<String>,
    },
    /// an allocation: what was put
    Put {
        /// the contents put (a value, or a thunk's body), as text
        value: String,
    },
    /// a cell read: the value seen
    Get {
        /// the value seen (its projected part), as text
        value: String,
        /// the projection, if any, as text
        projection: Option<String>,
    },
}

/// An edge's status (Fumola: `Align`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Align {
    /// what it recorded is known to agree with the graph
    Aligned,
    /// a change upstream may have made it disagree
    Signaled,
}

/// An edge as it stood (Fumola: `Edge`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Edge {
    /// the node whose trace holds it (the root for the top level)
    pub source: NodeId,
    /// what it acted on: the name, at the meta-time of the access (an allocation: the version it made)
    pub target: NodeId,
    /// what it did and saw
    pub action: Action,
    /// when it began and ended (equal, but for a force: its begin and its end)
    pub meta_times: (MetaTime, MetaTime),
    /// its status
    pub status: Align,
}

/// One event, and when (Fumola: `EventHistoryItem`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EventItem {
    /// the meta-time it happened at
    pub meta_time: MetaTime,
    /// the event
    pub event: Event,
}
/// One node version as it stood, and when (Fumola: `NodeHistoryItem`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NodeItem {
    /// the meta-time it was recorded at
    pub meta_time: MetaTime,
    /// the version's id
    pub node_id: NodeId,
    /// the node
    pub node: Node,
}
/// One edge as it stood, and when (Fumola: `EdgeHistoryItem`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EdgeItem {
    /// the meta-time it was recorded at
    pub meta_time: MetaTime,
    /// the edge's id
    pub edge_id: EdgeId,
    /// the edge
    pub edge: Edge,
}

/// Stored evidence for one site in a settled history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comparison {
    /// Previous node version, if present.
    pub before: Option<NodeId>,
    /// Current node version, if present.
    pub after: Option<NodeId>,
    /// Cell or cached result.
    pub kind: &'static str,
    /// Net stored-value comparison.
    pub relation: &'static str,
}

/// A completed demand at an exact prefix of the execution log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    /// Length of the completed event prefix.
    pub count: usize,
    /// Previous prefix for this root.
    pub previous: Option<usize>,
    /// Root version at completion.
    pub root: NodeId,
    /// One row per named site.
    pub comparisons: Vec<Comparison>,
}

fn checkpoint_json(c: &Checkpoint) -> String {
    let id = |v: &Option<NodeId>| v.as_ref().map(node_id_json).unwrap_or_else(|| "null".into());
    let previous = c.previous.map(|n| n.to_string()).unwrap_or_else(|| "null".into());
    let rows = array(&c.comparisons, |r| format!(
        r#"{{"before":{},"after":{},"kind":{},"relation":{}}}"#,
        id(&r.before), id(&r.after), js(r.kind), js(r.relation)));
    format!(r#"{{"eventCount":{},"previousEventCount":{},"root":{},"comparisons":{}}}"#,
            c.count, previous, node_id_json(&c.root), rows)
}

/// The whole history (Fumola: `History`): persistent vectors, so a copy costs O(1) and `scratch` puts it back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct History {
    /// Optional side log of Standing byte-block publications and demands.
    pub standing: im_rc::Vector<StandingEvent>,
    /// Optional settled observations in demand order.
    pub checkpoints: im_rc::Vector<Checkpoint>,
    /// every event, in order
    pub events: im_rc::Vector<EventItem>,
    /// every node version as made, and each thunk version again when its evaluation ended
    pub nodes: im_rc::Vector<NodeItem>,
    /// every edge as made, and again each time it changed
    pub edges: im_rc::Vector<EdgeItem>,
}

// ---- JSON, as Fumola's IntoJSON writes it

fn js(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}
fn array<X>(a: impl IntoIterator<Item = X>, f: impl Fn(X) -> String) -> String {
    let items: Vec<String> = a.into_iter().map(f).collect();
    format!("[\n{}\n]", items.join(",\n"))
}
fn space(s: &Option<Symbol>) -> String {
    match s {
        None => "Here".to_string(),
        Some(s) => s.to_string(),
    }
}
/// `fromNodeId`: `[space, time, metaTime]`, each as text
pub fn node_id_json(n: &NodeId) -> String {
    format!("[{},{},{}]", js(&space(&n.space)), js("Now"), js(&n.meta_time.to_string()))
}
/// `fromEdgeId`
pub fn edge_id_json(e: EdgeId) -> String {
    js(&e.to_string())
}
/// `fromEvent`
pub fn event_json(e: &EventItem) -> String {
    let body = match &e.event {
        Event::AddNode(n) => format!(", \"type\": \"addNode\", \"nodeId\": {}", node_id_json(n)),
        Event::PokeNode(n) => format!(", \"type\": \"pokeNode\", \"nodeId\": {}", node_id_json(n)),
        Event::AddEdge(x) => format!(", \"type\": \"addEdge\", \"edgeId\": {}", edge_id_json(*x)),
        Event::UpdateEdge(x) => format!(", \"type\": \"updateEdge\", \"edgeId\": {}", edge_id_json(*x)),
        Event::RemoveEdge(x) => format!(", \"type\": \"removeEdge\", \"edgeId\": {}", edge_id_json(*x)),
        Event::ForceBegin(x, hit) => format!(
            ", \"type\": \"forceBegin\", \"edgeId\": {}{}",
            edge_id_json(*x),
            match hit {
                None => ", \"cacheMiss\": true".to_string(),
                Some(m) => format!(", \"cacheHit\": {}", m),
            }
        ),
        Event::ForceEnd(x) => format!(", \"type\": \"forceEnd\", \"edgeId\": {}", edge_id_json(*x)),
        Event::SignalingBegin(n) => format!(", \"type\": \"signalingBegin\", \"nodeId\": {}", node_id_json(n)),
        Event::SignalingEnd(n) => format!(", \"type\": \"signalingEnd\", \"nodeId\": {}", node_id_json(n)),
        Event::EdgeSignaled(x) => format!(", \"type\": \"edgeSignaled\", \"edgeId\": {}", edge_id_json(*x)),
        Event::RepairBegin(n) => format!(", \"type\": \"repairBegin\", \"nodeId\": {}", node_id_json(n)),
        Event::RepairEnd(n, o) => format!(
            ", \"type\": \"repairEnd\", \"nodeId\": {}, \"outcome\": {}",
            node_id_json(n),
            match o {
                RepairOutcome::Aligned => "\"aligned\"",
                RepairOutcome::Reevaluated => "\"reevaluated\"",
            }
        ),
        Event::EdgeAligned(x) => format!(", \"type\": \"edgeAligned\", \"edgeId\": {}", edge_id_json(*x)),
        Event::TimeBegin(l) => format!(", \"type\": \"timeBegin\", \"span\": {}", js(l)),
        Event::TimeEnd(l, c) => format!(
            ", \"type\": \"timeEnd\", \"span\": {}, \"counts\": [{}]",
            js(l),
            c.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
        ),
    };
    format!("{{ \"metaTime\":{}{}}}", e.meta_time, body)
}
/// `fromNode`
pub fn node_json(n: &Node) -> String {
    match n {
        Node::NonThunk { value } => format!("{{ \"type\": \"nonThunk\" , \"value\": {}}}", js(value)),
        Node::Thunk { body, trace, space: s, result } => format!(
            "{{ \"type\": \"thunk\" , \"body\": {}, \"trace\": {}, \"space\": {}, \"result\": {}}}",
            js(body),
            array(trace.iter(), |e| edge_id_json(*e)),
            js(&space(s)),
            match result {
                None => "null".to_string(),
                Some((m, v)) => format!("[{}, {}]", js(&m.to_string()), js(v)),
            }
        ),
    }
}
/// a projected edge's projection, as adapton-ml writes it (none: nothing, so a history without projections is as
/// before)
fn proj_json(p: &Option<String>) -> String {
    match p {
        None => String::new(),
        Some(p) => format!(", \"projection\": {}", js(p)),
    }
}
/// `fromAction`, with a projected edge's `"projection"`
pub fn action_json(a: &Action) -> String {
    match a {
        Action::Force { thunk, value, projection } => {
            format!("{{ \"type\": \"force\" , \"thunk\": {}, \"value\": {}{}}}", js(thunk), js(value), proj_json(projection))
        }
        Action::ForceBegin { thunk, projection } => format!("{{ \"type\": \"forceBegin\" , \"thunk\": {}{}}}", js(thunk), proj_json(projection)),
        Action::Put { value } => format!("{{ \"type\": \"put\" , \"value\": {}}}", js(value)),
        Action::Get { value, projection } => format!("{{ \"type\": \"get\" , \"value\": {}{}}}", js(value), proj_json(projection)),
    }
}
/// `fromEdge` (with the status, which Fumola's leaves out, last)
pub fn edge_json(e: &Edge) -> String {
    let mt = if e.meta_times.0 == e.meta_times.1 { e.meta_times.0.to_string() } else { format!("[{}, {}]", e.meta_times.0, e.meta_times.1) };
    format!(
        "{{ \"source\":{}, \"target\": {}, \"action\": {}, \"metaTimes\": {}, \"status\": {}}}",
        node_id_json(&e.source),
        node_id_json(&e.target),
        action_json(&e.action),
        mt,
        match e.status {
            Align::Aligned => "\"aligned\"",
            Align::Signaled => "\"signaled\"",
        }
    )
}
/// The whole history in Fumola's JSON: `{ "events": [...], "nodes": [...], "edges": [...] }`, as `IntoJSON`'s
/// `fromEvents`, `fromNodeHistoryItems` and `fromEdgeHistoryItems` write each part.
pub fn into_json(h: &History) -> String {
    let mut json = format!(
        "{{ \"events\": \n{}\n,\n\"nodes\": \n{}\n,\n\"edges\": \n{}\n\n}}",
        array(h.events.iter(), event_json),
        array(h.nodes.iter(), |n| format!("{{ \"metaTime\":{}, \"nodeId\": {}, \"node\": {}}}", n.meta_time, node_id_json(&n.node_id), node_json(&n.node))),
        array(h.edges.iter(), |e| format!("{{ \"metaTime\":{}, \"edgeId\": {}, \"edge\": {}}}", e.meta_time, edge_id_json(e.edge_id), edge_json(&e.edge)))
    );
    if !h.standing.is_empty() {
        json.pop();
        json.push_str(r#","standing":"#);
        json.push_str(&array(h.standing.iter(), standing_json));
        json.push('}');
    }
    if !h.checkpoints.is_empty() {
        json.pop();
        json.push_str(r#","checkpoints":"#);
        json.push_str(&array(h.checkpoints.iter(), checkpoint_json));
        json.push('}');
    }
    json
}

/// Editor actions in call order. Meta-time aligns these with the ordinary graph
/// without introducing synthetic engine steps. IDs are local to this history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandingEvent {
    /// Engine time at the boundary.
    pub meta_time: u64,
    /// First writer in this region, or zero for an unrelated target.
    pub region: usize,
    /// Operation at this boundary.
    pub action: StandingAction,
}
#[derive(Clone, Debug, PartialEq, Eq)]
/// Operations on a region with byte-block inputs.
pub enum StandingAction {
    /// An editor attached a writer.
    Create {
        /// Creation ordinal in the Standing log.
        writer: usize,
        /// Sequence length in bytes.
        length: usize,
        /// Bytes per full block.
        width: usize,
    },
    /// A completed publication, even if empty.
    Publish {
        /// Creation ordinal in the Standing log.
        writer: usize,
        /// Indices in assignment order, including duplicates.
        positions: Vec<usize>,
        /// Submitted blocks in first-touch order.
        blocks: Vec<usize>,
        /// Submitted blocks identical to their previous snapshot.
        unchanged: Vec<usize>,
    },
    /// Validation failed before writes.
    Reject {
        /// Creation ordinal in the Standing log.
        writer: usize,
        /// First invalid index, absent for a wrong region.
        index: Option<usize>,
    },
    /// Explicit stabilization.
    Stabilize,
    /// Editor read, possibly settling pending work.
    Value,
    /// Ordinary consumer read.
    Read,
}
fn standing_json(e: &StandingEvent) -> String {
    use StandingAction::*;
    let fields = match &e.action {
        Create {
            writer,
            length,
            width,
        } => format!(r#""op":"create","writer":{writer},"length":{length},"width":{width}"#),
        Publish {
            writer,
            positions,
            blocks,
            unchanged,
        } => format!(
            r#""op":"publish","writer":{writer},"positions":{positions:?},"blocks":{blocks:?},"unchanged":{unchanged:?}"#
        ),
        Reject {
            writer,
            index: Some(i),
        } => format!(r#""op":"reject","writer":{writer},"index":{i}"#),
        Reject {
            writer,
            index: None,
        } => format!(r#""op":"reject","writer":{writer},"reason":"foreignRegion""#),
        Stabilize => r#""op":"stabilize""#.into(),
        Value => r#""op":"value""#.into(),
        Read => r#""op":"read""#.into(),
    };
    format!(
        r#"{{"metaTime":{},"region":{},{fields}}}"#,
        e.meta_time, e.region
    )
}
