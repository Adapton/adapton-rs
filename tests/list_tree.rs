//! The list-tree incremental isomorphism (src/list_tree.rs) against a build from scratch, as adapton-ml's test
//! (test/test_adapton.ml, `lt_run`): list edits (the tree and the output tree repaired) and tree edits (the output tree
//! repaired), each checked after every edit, in both modes, some trials in history mode.
use std::collections::HashMap;

use adapton_rs::level_tree::{self, OutChunk};
use adapton_rs::list::{self, List, ListCell};
use adapton_rs::list_tree::{self as lt, Tree};
use adapton_rs::*;

fn in_tree(args: &(u64, Cell<List<u64>>)) -> Option<Tree<u64>> {
    within_space(&sym!(inputTree), || lt::from_list(args.0, &args.1))
}
type Out = Option<level_tree::Tree<OutChunk<u64>>>;
fn out_a(t: &Thunk<Option<Tree<u64>>>) -> Out {
    within_space(&sym!(outputTree), || lt::out_tree(&force(t)))
}
fn out_b(root: &Cell<Option<Tree<u64>>>) -> Out {
    within_space(&sym!(outputTree), || lt::out_tree(&get(root)))
}
fn show(x: &u64) -> String {
    x.to_string()
}

/// one run: n elements chunked at k, `edits` (position, Some value to replace or None to remove), on the tree or on
/// the list; after each, the tree checked against a build from scratch and the output against the edited elements
fn lt_run(tree_edits: bool, n: usize, k: u64, seed: u32, edits: &[(usize, Option<u64>)]) {
    reset();
    let raw: Vec<(Symbol, u64)> = random::generate_random_input(seed, n as u32).into_iter().map(|(i, x)| (Symbol::nat(i), x)).collect();
    let head = within_space(&sym!(inputList), || cell(sym!(inputHead), list::from_iter(raw.clone())));
    lt::make_nil::<u64>();
    let tree = thunk(sym!(InTree), in_tree, (k, head.clone()));
    let root = timed("inputTree", || {
        if tree_edits {
            Some(cell(sym!(treeRoot), force(&tree)))
        } else {
            force(&tree);
            None
        }
    });
    let out = match &root {
        Some(r) => thunk(sym!(OutTree), out_b, r.clone()),
        None => thunk(sym!(OutTree), out_a, tree.clone()),
    };
    timed("outputTree", || force(&out));
    let pos_tbl: HashMap<Symbol, usize> = raw.iter().enumerate().map(|(i, (s, _))| (s.clone(), i)).collect();
    let pos = |s: &Symbol| pos_tbl[s];
    let mut alive = vec![true; n];
    let mut value: Vec<u64> = raw.iter().map(|(_, x)| *x).collect();
    let mut prev: Vec<isize> = (0..n as isize).map(|i| i - 1).collect();
    let mut next: Vec<isize> = (0..n as isize).map(|i| if i + 1 < n as isize { i + 1 } else { -1 }).collect();
    let list_cell = |i: isize| if i < 0 { head.clone() } else { cell_at(sym!(inputList).call(&raw[i as usize].0)) };
    let check_now = |what: &str, alive: &[bool], value: &[u64]| {
        let items: Vec<(Symbol, u64)> = (0..n).filter(|&i| alive[i]).map(|i| (raw[i].0.clone(), value[i])).collect();
        let got = lt::peek_out_vals(&force(&out));
        assert_eq!(got, items.iter().map(|(_, x)| *x).collect::<Vec<_>>(), "{}: output", what);
        let t = match &root {
            Some(r) => peek(r),
            None => peek_thunk(&tree),
        };
        let txt = match t {
            Some(Some(t)) => lt::peek_text(&show, &t),
            Some(None) => "-".into(),
            None => "?".into(),
        };
        assert_eq!(txt, lt::scratch_text(&show, k, &items), "{}: tree", what);
    };
    check_now("first", &alive, &value);
    for (j, &(p, edit)) in edits.iter().enumerate() {
        if !alive[p] {
            continue;
        }
        let s = raw[p].0.clone();
        time_begin("edit");
        match (edit, &root) {
            (None, Some(r)) => lt::remove(&pos, &sym!(inputTree), r, &s),
            (Some(x), Some(r)) => lt::replace(&pos, r, &s, x),
            (None, None) => put(&list_cell(prev[p]), get(&list_cell(p as isize))),
            (Some(x), None) => put(&list_cell(prev[p]), Some(ListCell { element: x, symbol: s.clone(), next: list_cell(p as isize) })),
        }
        time_end("edit");
        timed("repair", || force(&out));
        match edit {
            None => {
                alive[p] = false;
                if prev[p] >= 0 {
                    next[prev[p] as usize] = next[p];
                }
                if next[p] >= 0 {
                    prev[next[p] as usize] = prev[p];
                }
            }
            Some(x) => value[p] = x,
        }
        let what = format!("tree_edits {} n {} k {} seed {} edit {} ({} {:?})", tree_edits, n, k, seed, j, p, edit);
        check_now(&what, &alive, &value);
    }
}

#[test]
fn tree_edits_and_list_edits_agree_with_a_build_from_scratch() {
    // (the graph's recursion runs deep: a big stack)
    std::thread::Builder::new()
        .stack_size(1 << 28)
        .spawn(|| {
            let history_env = history_mode();
            let mut rng = random::FastRandIter::new(None, 7);
            let mut int = |m: usize| rng.next().unwrap() as usize % m;
            for trial in 0..240u32 {
                let n = 1 + int(if trial < 120 { 12 } else { 300 });
                let k = (trial % 4) as u64;
                let edits: Vec<(usize, Option<u64>)> =
                    (0..1 + int(n)).map(|_| (int(n), if int(4) == 0 { Some(int(1000) as u64) } else { None })).collect();
                if trial % 6 == 0 {
                    set_history_mode(true);
                }
                lt_run(true, n, k, trial, &edits);
                lt_run(false, n, k, trial, &edits);
                set_history_mode(history_env);
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

/// Removing the first element, in every way it can be first: alone in its chunk, heading a longer chunk, and the
/// whole list removed element by element from the front, then from the back.
#[test]
fn removals_from_either_end() {
    std::thread::Builder::new()
        .stack_size(1 << 28)
        .spawn(|| {
            for k in 0..4 {
                for n in [1usize, 2, 5, 40] {
                    let front: Vec<_> = (0..n).map(|p| (p, None)).collect();
                    let back: Vec<_> = (0..n).rev().map(|p| (p, None)).collect();
                    for edits in [&front, &back] {
                        lt_run(true, n, k, 3, edits);
                        lt_run(false, n, k, 3, edits);
                    }
                }
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

fn nat_le(a: &u64, b: &u64) -> bool {
    a <= b
}
fn sort_a(args: &(u64, Thunk<Option<Tree<u64>>>)) -> Out {
    within_space(&sym!(outputTree), || lt::sort_tree(args.0, nat_le, &force(&args.1)))
}
fn sort_b(args: &(u64, Cell<Option<Tree<u64>>>)) -> Out {
    within_space(&sym!(outputTree), || lt::sort_tree(args.0, nat_le, &get(&args.1)))
}

/// The merge sort on the list tree (list_tree::sort_tree): after each edit, on the tree or on the list, the output is
/// the edited elements sorted (stably), as Vec::sort_by_key leaves them.
#[test]
fn the_merge_sort_on_the_list_tree_agrees_with_a_sort_from_scratch() {
    std::thread::Builder::new()
        .stack_size(1 << 28)
        .spawn(|| {
            let mut rng = random::FastRandIter::new(None, 11);
            let mut int = |m: usize| rng.next().unwrap() as usize % m;
            for trial in 0..60u32 {
                let n = 1 + int(if trial < 30 { 12 } else { 300 });
                let k = (trial % 4) as u64;
                let edits: Vec<(usize, Option<u64>)> =
                    (0..1 + int(n)).map(|_| (int(n), if int(4) == 0 { Some(int(1000) as u64) } else { None })).collect();
                for tree_edits in [true, false] {
                    reset();
                    let raw: Vec<(Symbol, u64)> = random::generate_random_input(trial, n as u32).into_iter().map(|(i, x)| (Symbol::nat(i), x)).collect();
                    let head = within_space(&sym!(inputList), || cell(sym!(inputHead), list::from_iter(raw.clone())));
                    lt::make_nil::<u64>();
                    let tree = thunk(sym!(InTree), in_tree, (k, head.clone()));
                    let root = if tree_edits { Some(cell(sym!(treeRoot), force(&tree))) } else { None };
                    let out = match &root {
                        Some(r) => thunk(sym!(OutTree), sort_b, (k, r.clone())),
                        None => thunk(sym!(OutTree), sort_a, (k, tree.clone())),
                    };
                    let pos_tbl: HashMap<Symbol, usize> = raw.iter().enumerate().map(|(i, (s, _))| (s.clone(), i)).collect();
                    let pos = |s: &Symbol| pos_tbl[s];
                    let mut alive = vec![true; n];
                    let mut value: Vec<u64> = raw.iter().map(|(_, x)| *x).collect();
                    let mut prev: Vec<isize> = (0..n as isize).map(|i| i - 1).collect();
                    let mut next: Vec<isize> = (0..n as isize).map(|i| if i + 1 < n as isize { i + 1 } else { -1 }).collect();
                    let list_cell = |i: isize| if i < 0 { head.clone() } else { cell_at(sym!(inputList).call(&raw[i as usize].0)) };
                    let check = |alive: &[bool], value: &[u64], what: &str| {
                        let mut want: Vec<u64> = (0..n).filter(|&i| alive[i]).map(|i| value[i]).collect();
                        want.sort();
                        assert_eq!(lt::peek_out_vals(&force(&out)), want, "{}", what);
                    };
                    check(&alive, &value, "first");
                    for (j, &(p, edit)) in edits.iter().enumerate() {
                        if !alive[p] {
                            continue;
                        }
                        let s = raw[p].0.clone();
                        match (edit, &root) {
                            (None, Some(r)) => lt::remove(&pos, &sym!(inputTree), r, &s),
                            (Some(x), Some(r)) => lt::replace(&pos, r, &s, x),
                            (None, None) => put(&list_cell(prev[p]), get(&list_cell(p as isize))),
                            (Some(x), None) => put(&list_cell(prev[p]), Some(ListCell { element: x, symbol: s.clone(), next: list_cell(p as isize) })),
                        }
                        match edit {
                            None => {
                                alive[p] = false;
                                if prev[p] >= 0 {
                                    next[prev[p] as usize] = next[p];
                                }
                                if next[p] >= 0 {
                                    prev[next[p] as usize] = prev[p];
                                }
                            }
                            Some(x) => value[p] = x,
                        }
                        check(&alive, &value, &format!("sort tree_edits {} n {} k {} trial {} edit {}", tree_edits, n, k, trial, j));
                    }
                }
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

/// Timing mode counts nothing (the statistics stay at zero) and keeps no history; Performance mode counts.
#[test]
fn timing_mode_counts_nothing() {
    std::thread::Builder::new()
        .stack_size(1 << 28)
        .spawn(|| {
            for (m, counted) in [(Mode::Timing, false), (Mode::Performance, true)] {
                set_mode(m);
                reset_stats();
                lt_run(true, 50, 1, 4, &[(3, None), (7, Some(9))]);
                assert_eq!(stats().gets > 0, counted, "{:?}", m);
                assert!(history().events.is_empty());
            }
            set_mode(Mode::Performance);
        })
        .unwrap()
        .join()
        .unwrap();
}
