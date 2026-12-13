//! The program in adapton-rs: the crate's own chunked merge sort and demanded tree (`adapton_rs::level_tree`), as
//! Hazel report 94 measured it.
use adapton_rs::level_tree::{self as lt, ChunkList, Demand, InChunk, OutChunk};
use adapton_rs::list::{self, List};
use adapton_rs::{cell, force, sym, thunk, within_space, Cell, Symbol, Thunk};

use crate::common::Input;

fn nat_le(a: &u64, b: &u64) -> bool {
    a <= b
}
type Out = Option<lt::Tree<OutChunk<u64>>>;
fn out_body(args: &(Thunk<ChunkList<u64>>, bool, Option<u64>)) -> Out {
    let (sorted, one, bound) = args;
    within_space(&sym!(outputTree), || {
        let s = force(sorted);
        if *one {
            lt::chunk_stream_tree_demand(&s, Demand::One, 0, 0)
        } else {
            match bound {
                None => lt::chunk_stream_tree(&s),
                Some(b) => lt::chunk_stream_tree_up_to_level(&s, *b),
            }
        }
    })
}

/// The graph after its first run: the input list's head cell and the demanded tree's thunk.
pub struct Program {
    head: Cell<List<InChunk<u64>>>,
    out: Thunk<Out>,
    sorted: Thunk<ChunkList<u64>>,
}

impl Program {
    /// The first run: the graph built, ending at the demanded tree forced; its values.
    pub fn first_run(inp: &Input, one: bool, bound: Option<u64>) -> (Program, Vec<u64>) {
        adapton_rs::reset();
        // (the sticky level lives in a graph cell, as Fumola's, so a reset clears it: set again after it)
        lt::set_sticky_level(inp.sticky / adapton_rs::LEVEL_UNIT);
        let head = within_space(&sym!(inputList), || cell(sym!(inputHead), list::from_iter(inp.chunks.clone())));
        let sorted = within_space(&sym!(mergeSort), || lt::balanced_chunk_sort_by(&head, inp.k, nat_le));
        let out = thunk(sym!(OutTree), out_body, (sorted.clone(), one, bound));
        let p = Program { head, out, sorted };
        let v = p.values();
        (p, v)
    }
    /// One removal, kept, then the demanded tree forced again; its values.
    pub fn remove(&self, s: &Symbol) -> Vec<u64> {
        lt::chunk_remove(&self.head, s);
        self.values()
    }
    /// One removal, kept, with no query after it (for checks).
    pub fn remove_only(&self, s: &Symbol) {
        lt::chunk_remove(&self.head, s);
    }
    pub fn values(&self) -> Vec<u64> {
        lt::chunk_tree_vals(&force(&self.out))
    }
    /// The whole sorted stream's values, each rest forced (for checks).
    pub fn stream_vals(&self) -> Vec<u64> {
        let mut acc = Vec::new();
        let mut cur = force(&self.sorted);
        while let Some(c) = cur {
            acc.extend(c.chunk.iter().map(|(x, _)| *x));
            cur = force(&c.next);
        }
        acc
    }
    /// The sorted stream's chunks, each rest forced: (the chunk's name, the rest thunk's name, its values) (for checks).
    pub fn stream_chunks(&self) -> Vec<(String, String, Vec<u64>)> {
        let mut acc = Vec::new();
        let mut cur = force(&self.sorted);
        while let Some(c) = cur {
            acc.push((c.name.to_string(), c.next.name().to_string(), c.chunk.iter().map(|(x, _)| *x).collect()));
            cur = force(&c.next);
        }
        acc
    }
    /// The input list's values, in list order (for checks).
    pub fn input_len(&self) -> usize {
        let mut n = 0;
        let mut cur = adapton_rs::get(&self.head);
        while let Some(c) = cur {
            n += c.element.len();
            cur = adapton_rs::get(&c.next);
        }
        n
    }
    /// The graph's nodes.
    pub fn nodes(&self) -> u64 {
        adapton_rs::graph_size().nodes as u64
    }
}
