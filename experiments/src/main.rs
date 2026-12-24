//! The experiment in adapton-rs (history mode): the same steps the Fumola and OCaml drivers take, in the same order.
//! Prints one line per force of the output ("OUT [..]", the sorted output's values) and writes the history, in
//! Fumola's IntoJSON shape, to the file named.
//!
//!   consensus experiments.json NAME history.json
//!
//!   consensus bench N K STICKY_ABOVE SEED p,q,...
//!       Performance mode, no history: the same steps, timed. One JSON line for the first run (building the input and
//!       forcing the whole sorted output) and one per removal (the removal, then the output forced again), as
//!       consensus.ml's bench prints. The time ends at the output tree (its cells all made); reading its values back
//!       out, for the length printed as a check, is not timed.
use adapton_rs::level_tree::{self as lt, ChunkList, OutChunk, Tree};
use adapton_rs::*;

fn nat_le(a: &u64, b: &u64) -> bool {
    a <= b
}
fn out_body(sorted: &Thunk<ChunkList<u64>>) -> Option<Tree<OutChunk<u64>>> {
    within_space(&sym!(outputTree), || lt::chunk_stream_tree(&force(sorted)))
}

fn bench(a: &[String]) {
    let num = |j: usize| a[j].parse::<u64>().unwrap();
    let (n, k, s, seed) = (num(2), num(3), num(4), num(5));
    let removals: Vec<usize> = a[6].split(',').filter_map(|p| p.parse().ok()).collect();
    set_history_mode(false);
    let t0 = std::time::Instant::now();
    lt::set_sticky_level(k + s);
    let raw: Vec<(Symbol, u64)> = random::generate_random_input(seed as u32, n as u32).into_iter().map(|(i, x)| (Symbol::nat(i), x)).collect();
    let chunks = lt::chunk_input(&lt::sticky_input(&raw), k);
    let head = within_space(&sym!(inputList), || cell(sym!(inputHead), list::from_iter(chunks)));
    let sorted = within_space(&sym!(mergeSort), || lt::balanced_chunk_sort_by(&head, k, nat_le));
    let out_tree = thunk(sym!(OutTree), out_body, sorted);
    let t = force(&out_tree);
    let first = t0.elapsed().as_micros();
    let len = lt::chunk_tree_vals(&t).len();
    println!("{{\"exp\": \"mergesort\", \"n\": {}, \"k\": {}, \"step\": \"first\", \"us\": {}, \"len\": {}}}", n, k, first, len);
    for (j, p) in removals.into_iter().enumerate() {
        let t0 = std::time::Instant::now();
        lt::chunk_remove(&head, &lt::sticky_symbol(&raw[p].0));
        let t = force(&out_tree);
        let us = t0.elapsed().as_micros();
        let len = lt::chunk_tree_vals(&t).len();
        println!("{{\"exp\": \"mergesort\", \"n\": {}, \"k\": {}, \"step\": \"remove {}\", \"pos\": {}, \"us\": {}, \"len\": {}}}", n, k, j, p, us, len);
    }
}

fn run() {
    let a: Vec<String> = std::env::args().collect();
    if a[1] == "bench" {
        return bench(&a);
    }
    let all: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&a[1]).expect("experiments.json")).expect("JSON");
    let ex = all.as_array().unwrap().iter().find(|e| e["name"] == a[2].as_str()).expect("an experiment by that name");
    let num = |k: &str| ex[k].as_u64().unwrap();
    let (n, k, s, seed) = (num("n"), num("k"), num("sticky_above"), num("seed"));
    let removals: Vec<usize> = ex["removals"].as_array().unwrap().iter().map(|p| p.as_u64().unwrap() as usize).collect();

    set_history_mode(true);
    lt::set_sticky_level(k + s);
    let raw: Vec<(Symbol, u64)> = random::generate_random_input(seed as u32, n as u32).into_iter().map(|(i, x)| (Symbol::nat(i), x)).collect();
    let chunks = lt::chunk_input(&lt::sticky_input(&raw), k);
    let head = within_space(&sym!(inputList), || cell(sym!(inputHead), list::from_iter(chunks)));
    let sorted = within_space(&sym!(mergeSort), || lt::balanced_chunk_sort_by(&head, k, nat_le));
    let out_tree = thunk(sym!(OutTree), out_body, sorted);
    println!("OUT {:?}", lt::chunk_tree_vals(&force(&out_tree)));
    for p in removals {
        lt::chunk_remove(&head, &lt::sticky_symbol(&raw[p].0));
        println!("OUT {:?}", lt::chunk_tree_vals(&force(&out_tree)));
    }
    std::fs::write(&a[3], history::into_json(&history())).expect("the history file");
}

fn main() {
    // (the graph's recursion runs deep: a big stack, as adapton-rs's benches use)
    std::thread::Builder::new().stack_size(1 << 30).spawn(run).unwrap().join().unwrap();
}
