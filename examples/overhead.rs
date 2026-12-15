//! Where adapton_rs's constant costs go: the graph operations one first run of report 92's sort makes, and each kind of
//! operation timed on its own.   cargo run --release --example overhead
use std::time::Instant;
use adapton_rs::level_tree as lt;
use adapton_rs::*;

fn nat_le(a: &u64, b: &u64) -> bool {
    a <= b
}
fn id(x: &u64) -> u64 {
    *x
}

fn half(c: &Cell<u64>) -> u64 {
    get(c) / 2
}
fn big(t: &Thunk<u64>) -> Vec<u64> {
    let h = force(t);
    (0..100_000).map(|i| i + h).collect()
}
fn len(t: &Thunk<Vec<u64>>) -> usize {
    force(t).len()
}

fn main() {
    let n = 50_000u32;
    let k = 8u64;
    let raw: Vec<(Symbol, u64)> = random::generate_random_input(10, n).into_iter().map(|(i, x)| (Symbol::nat(i), x)).collect();

    // one first run, #all demanded, K = 8
    reset();
    reset_stats();
    lt::set_sticky_level(k + 8);
    let t = Instant::now();
    let chunks = lt::chunk_input(&lt::sticky_input(&raw), k);
    let total = chunks.len() as u64;
    let head = within_space(&sym!(inputList), || cell(sym!(inputHead), list::from_iter(chunks)));
    let sorted = within_space(&sym!(mergeSort), || lt::balanced_chunk_sort_by(&head, k, nat_le));
    let tree = within_space(&sym!(outputTree), || lt::chunk_stream_tree_demand(&force(&sorted), lt::Demand::All, total, k));
    let first = t.elapsed();
    let s = stats();
    let g = graph_size();
    let mut vals: Vec<u64> = raw.iter().map(|(_, x)| *x).collect();
    let t = Instant::now();
    vals.sort();
    let plain = t.elapsed();
    println!("first run, #all, K = 8: {:?} (a std sort: {:?}); out {} elements", first, plain, lt::chunk_tree_vals(&tree).len());
    println!("  {:?}", s);
    println!("  {:?}", g);
    let ops = s.puts + s.gets + s.forces;
    println!("  {} graph operations: {:.0} ns each, if the first run were nothing else", ops, first.as_nanos() as f64 / ops as f64);

    // each kind of operation, alone
    let m = 200_000u64;
    let t = Instant::now();
    let mut acc = 0u64;
    for i in 0..m {
        acc ^= Symbol::nat(i).hash64();
    }
    println!("Symbol::nat: {:.0} ns", t.elapsed().as_nanos() as f64 / m as f64);
    let base = Symbol::text("chunkSort").call(&Symbol::text("cmerge").call(&Symbol::nat(12345)));
    let t = Instant::now();
    for i in 0..m {
        acc ^= base.call(&Symbol::nat(i)).hash64();
    }
    println!("Symbol::call on a nested name: {:.0} ns", t.elapsed().as_nanos() as f64 / m as f64);
    reset();
    let names: Vec<Symbol> = (0..m).map(Symbol::nat).collect();
    let t = Instant::now();
    let cells: Vec<Cell<u64>> = names.iter().map(|s| cell(s.clone(), 1u64)).collect();
    println!("cell (a new name): {:.0} ns", t.elapsed().as_nanos() as f64 / m as f64);
    let t = Instant::now();
    for c in &cells {
        acc ^= get(c);
    }
    println!("get (at the top level): {:.0} ns", t.elapsed().as_nanos() as f64 / m as f64);
    reset();
    let t = Instant::now();
    for s in &names {
        acc ^= memo(s.clone(), id, 1u64);
    }
    println!("memo (a new thunk, run once): {:.0} ns", t.elapsed().as_nanos() as f64 / m as f64);
    let t = Instant::now();
    for s in &names {
        acc ^= memo(s.clone(), id, 1u64);
    }
    println!("memo (the same thunk again, reused): {:.0} ns", t.elapsed().as_nanos() as f64 / m as f64);
    // a repair that stops below a large result: `half` reruns and gives what it gave, so `big` is reused, and `len`
    // above it has only to see that
    reset();
    let c = cell(sym!(c), 4u64);
    let top = thunk(sym!(len), len, thunk(sym!(big), big, thunk(sym!(half), half, c.clone())));
    acc ^= force(&top) as u64;
    let rounds = 2_000u64;
    let t = Instant::now();
    for i in 0..rounds {
        put(&c, 4 + (i & 1));
        acc ^= force(&top) as u64;
    }
    println!("repair stopped below a reused result of 100,000 elements: {:.0} ns", t.elapsed().as_nanos() as f64 / rounds as f64);
    println!("({})", acc & 1);
}
