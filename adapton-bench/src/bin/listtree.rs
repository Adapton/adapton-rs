//! The list-tree experiments in adapton-rs: adapton-ml/experiments/listtree.ml ported step for step (the program, its timed
//! spans, the edits, the order of operations and the OUT lines), so that its history agrees item for item with
//! adapton-ml's. A list of named cells becomes a chunked level tree by a DCG, and the tree the merge sort's output tree
//! (adapton_rs::list_tree), across edits to one element at a time. See listtree.ml for the program; in short:
//!
//!   inputHead := the list (space inputList, the cell after each element named by its symbol)
//!   (nilChunks) := thunk { null }
//!   InTree := thunk { within space inputTree { list_tree::from_list K (inputHead) } }
//!   span inputTree: force InTree (MODE tree: treeRoot := force InTree)
//!   OutTree := thunk { within space outputTree { list_tree::out_tree (force InTree, or get treeRoot) } }
//!   span outputTree: force OutTree
//!   each edit: span edit (the edit), then span repair (force OutTree)
//!
//! In MODE list the edits go to the input list (the cell before the element put, found by the driver's own record of
//! the list's order, no walk); in MODE tree they go to the tree (list_tree::remove and list_tree::replace). The demand
//! is OutTree, nothing more; its values are read back from its cached result with peeks (outside the semantics: no
//! edge, no demand).
//!
//!   listtree history NAME MODE N K SEED EDITS history.json      (MODE tree, list, sort-tree or sort-list; EDITS p:remove or p:VALUE, ...)
//!   listtree bench MODE N K SEED EDITS      (Timing mode: times, nothing counted, the counts printed as zeros)
//!   listtree counts MODE N K SEED EDITS     (Performance mode: the same lines, with the engine's counts)
//!       Either, no history: one JSON line for the first run and one per edit, as listtree.ml's bench
//!       prints, with each span's microseconds and the engine's counts over each line's spans (puts, gets, forces,
//!       misses, reevals, reuses: adapton-rs's Stats, defined as adapton-ml's); reading the output back is never
//!       timed. MODE also sort-tree or sort-list: the merge sort on the list tree (list_tree::sort_tree), with a native
//!       stable sort of the edited input after each step, timed alone (native_sort_us).
use std::collections::HashMap;

use adapton_rs::level_tree::{self, OutChunk};
use adapton_rs::list::{self, List, ListCell};
use adapton_rs::list_tree::{self as lt, Tree};
use adapton_rs::*;

type Out = Option<level_tree::Tree<OutChunk<u64>>>;

fn in_tree(args: &(u64, Cell<List<u64>>)) -> Option<Tree<u64>> {
    within_space(&sym!(inputTree), || lt::from_list(args.0, &args.1))
}
fn out_tree(t: &Thunk<Option<Tree<u64>>>) -> Out {
    within_space(&sym!(outputTree), || lt::out_tree(&force(t)))
}
fn out_tree_root(root: &Cell<Option<Tree<u64>>>) -> Out {
    within_space(&sym!(outputTree), || lt::out_tree(&get(root)))
}

fn nat_le(a: &u64, b: &u64) -> bool {
    a <= b
}
fn sort_tree(args: &(u64, Thunk<Option<Tree<u64>>>)) -> Out {
    within_space(&sym!(outputTree), || lt::sort_tree(args.0, nat_le, &force(&args.1)))
}
fn sort_tree_root(args: &(u64, Cell<Option<Tree<u64>>>)) -> Out {
    within_space(&sym!(outputTree), || lt::sort_tree(args.0, nat_le, &get(&args.1)))
}

fn parse_edits(s: &str) -> Vec<(usize, Option<u64>)> {
    s.split(',')
        .filter_map(|e| {
            let v: Vec<&str> = e.split(':').collect();
            match v.as_slice() {
                [p, "remove"] => Some((p.parse().unwrap(), None)),
                [p, x] => Some((p.parse().unwrap(), Some(x.parse().unwrap()))),
                _ => None,
            }
        })
        .collect()
}

/// the experiment's program; `step(label, pos, vals)` after the first run and after each edit's repair, `vals` the
/// output's values by peek
/// a step's report: its label, the edit's position, and the output's values by peek
type Step<'a> = dyn FnMut(&str, Option<usize>, &dyn Fn() -> Vec<u64>) + 'a;

#[allow(clippy::too_many_arguments)]
fn program(sort: bool, tree_mode: bool, n: usize, k: u64, seed: u32, edits: &[(usize, Option<u64>)], step: &mut Step) {
    let raw: Vec<(Symbol, u64)> = random::generate_random_input(seed, n as u32).into_iter().map(|(i, x)| (Symbol::nat(i), x)).collect();
    let head = within_space(&sym!(inputList), || cell(sym!(inputHead), list::from_iter(raw.clone())));
    lt::make_nil::<u64>();
    let tree = thunk(sym!(InTree), in_tree, (k, head.clone()));
    let root = timed("inputTree", || {
        if tree_mode {
            Some(cell(sym!(treeRoot), force(&tree)))
        } else {
            force(&tree);
            None
        }
    });
    let out = match (&root, sort) {
        (Some(r), false) => thunk(sym!(OutTree), out_tree_root, r.clone()),
        (None, false) => thunk(sym!(OutTree), out_tree, tree.clone()),
        (Some(r), true) => thunk(sym!(OutTree), sort_tree_root, (k, r.clone())),
        (None, true) => thunk(sym!(OutTree), sort_tree, (k, tree.clone())),
    };
    timed("outputTree", || force(&out));
    let vals = || peek_thunk(&out).map(|t| lt::peek_out_vals(&t)).unwrap_or_default();
    step("first", None, &vals);
    // the driver's record of the list, made outside every span: each position's neighbours, and positions by symbol
    let pos_tbl: HashMap<Symbol, usize> = raw.iter().enumerate().map(|(i, (s, _))| (s.clone(), i)).collect();
    let pos = |s: &Symbol| pos_tbl[s];
    let mut prev: Vec<isize> = (0..n as isize).map(|i| i - 1).collect();
    let mut next: Vec<isize> = (0..n as isize).map(|i| if i + 1 < n as isize { i + 1 } else { -1 }).collect();
    let list_cell = |i: isize| if i < 0 { head.clone() } else { cell_at(sym!(inputList).call(&raw[i as usize].0)) };
    for (j, &(p, edit)) in edits.iter().enumerate() {
        let s = &raw[p].0;
        timed("edit", || match (edit, &root) {
            (None, Some(r)) => lt::remove(&pos, &sym!(inputTree), r, s),
            (Some(x), Some(r)) => lt::replace(&pos, r, s, x),
            (None, None) => put(&list_cell(prev[p]), get(&list_cell(p as isize))),
            (Some(x), None) => put(&list_cell(prev[p]), Some(ListCell { element: x, symbol: s.clone(), next: list_cell(p as isize) })),
        });
        timed("repair", || force(&out));
        if edit.is_none() {
            if prev[p] >= 0 {
                next[prev[p] as usize] = next[p];
            }
            if next[p] >= 0 {
                prev[next[p] as usize] = prev[p];
            }
        }
        step(&format!("edit {}", j), Some(p), &vals);
    }
}

fn print_out(a: &[u64]) {
    println!("OUT [{}]", a.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "));
}

fn run() {
    let a: Vec<String> = std::env::args().collect();
    let num = |j: usize| a[j].parse::<usize>().unwrap();
    match a[1].as_str() {
        "history" => {
            let mode = a[3].as_str();
            let sort = mode == "sort-tree" || mode == "sort-list";
            let tree_mode = mode == "tree" || mode == "sort-tree";
            let (n, k, seed) = (num(4), num(5) as u64, num(6) as u32);
            set_mode(Mode::History);
            program(sort, tree_mode, n, k, seed, &parse_edits(&a[7]), &mut |_, _, v| print_out(&v()));
            std::fs::write(&a[8], history::into_json(&history())).expect("the history file");
        }
        what @ ("bench" | "counts") => {
            let mode = a[2].clone();
            let (n, k, seed) = (num(3), num(4) as u64, num(5) as u32);
            // (bench: Timing mode, nothing counted, for the times; counts: Performance mode, the engine's counts, its
            // times not to be compared)
            set_mode(if what == "bench" { Mode::Timing } else { Mode::Performance });
            let engine = if what == "bench" { "timing" } else { "counting" };
            reset_stats();
            let sort = mode.starts_with("sort-");
            let tree_mode = mode == "tree" || mode == "sort-tree";
            // (the baseline: the edited input, kept by the driver outside the DCG, sorted natively with a stable sort
            // after each step, timed alone)
            let raw = random::generate_random_input(seed, n as u32);
            let mut alive = vec![true; n];
            let mut value: Vec<u64> = raw.iter().map(|(_, x)| *x).collect();
            let edits = parse_edits(&a[6]);
            let mut remaining = edits.iter();
            program(sort, tree_mode, n, k, seed, &edits, &mut |label, pos, v| {
                let spans = take_spans();
                let st = stats();
                if pos.is_some() {
                    if let Some(&(p, e)) = remaining.next() {
                        match e {
                            None => alive[p] = false,
                            Some(x) => value[p] = x,
                        }
                    }
                }
                let nat = if sort {
                    let mut xs: Vec<u64> = (0..n).filter(|&i| alive[i]).map(|i| value[i]).collect();
                    let t = std::time::Instant::now();
                    xs.sort();
                    let us = t.elapsed().as_micros();
                    std::hint::black_box(&xs);
                    format!(", \"native_sort_us\": {}", us)
                } else {
                    String::new()
                };
                let len = v().len();
                let pos = pos.map(|p| format!(", \"pos\": {}", p)).unwrap_or_default();
                let spans: Vec<String> = spans.iter().map(|(l, d)| format!("\"{}_us\": {}", l, d.as_micros())).collect();
                println!(
                    "{{\"exp\": \"listtree\", \"engine\": \"{}\", \"mode\": \"{}\", \"n\": {}, \"k\": {}, \"step\": \"{}\"{}, {}, \"len\": {}, \"puts\": {}, \"gets\": {}, \"forces\": {}, \"misses\": {}, \"reevals\": {}, \"reuses\": {}{}}}",
                    engine,
                    mode,
                    n,
                    k,
                    label,
                    pos,
                    spans.join(", "),
                    len,
                    st.puts,
                    st.gets,
                    st.forces,
                    st.misses,
                    st.reevaluations,
                    st.reuses,
                    nat
                );
                reset_stats();
            });
        }
        _ => {
            eprintln!("listtree history NAME MODE N K SEED EDITS out.json | bench MODE N K SEED EDITS | counts MODE N K SEED EDITS");
            std::process::exit(2);
        }
    }
}

fn main() {
    // (the graph's recursion runs deep: a big stack, as the merge sort's driver uses)
    std::thread::Builder::new().stack_size(1 << 30).spawn(run).unwrap().join().unwrap();
}
