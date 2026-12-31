//! Modern counterparts of the fifteen registered adapton-lab workloads.
//! Run with --list, all, or a catalog name followed by optional N, edits, demand.
//! Each observation checks the repaired answer against an independent vector.
use adapton_rs::{level_tree as lt, list, list_tree, *};
use std::{env, time::Instant};

const CASES: &[&str] = &[
    "eg-clean-dirty",
    "eg-oopsla2015-sec2",
    "eg-oopsla2015-sec2-rev1",
    "eg-oopsla2015-sec2-rev2",
    "list-lazy-map",
    "list-lazy-filter",
    "list-tree",
    "list-tree-max",
    "list-tree-sum",
    "list-lazy-mergesort3",
    "list-lazy-mergesort2",
    "list-lazy-mergesort1",
    "list-eager-map",
    "list-eager-filter",
    "list-reverse",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
enum Op {
    Map,
    Filter,
    Reverse,
    Tree,
    Max,
    Sum,
    Sort,
}

type Head = Cell<list::List<u64>>;

fn square(c: &Cell<i64>) -> i64 {
    get(c).pow(2)
}
fn capped(t: &Thunk<i64>) -> i64 {
    force(t).min(100)
}

fn tree_values(t: &lt::Tree<u64>, values: &mut Vec<u64>) {
    match get(t) {
        lt::LevelTree::Empty => (),
        lt::LevelTree::Element { element, .. } => values.push(element),
        lt::LevelTree::Binary { left, right, .. } => {
            tree_values(&left, values);
            tree_values(&right, values);
        }
    }
}

fn merge_prefix(head: &Head, limit: usize) -> Vec<u64> {
    if limit == 0 {
        return vec![];
    }
    let t = within_space(&sym!(inputTree), || list_tree::from_list(5, head));
    let mut stream = within_space(&sym!(outputTree), || {
        list_tree::sorted_stream(5, |a, b| a <= b, &t)
    });
    let mut out = vec![];
    while let Some(chunk) = stream {
        out.extend(chunk.chunk.iter().take(limit - out.len()).map(|(x, _)| *x));
        if out.len() == limit {
            break;
        }
        stream = force(&chunk.next);
    }
    out
}

// Bound the call stack on long lists. Stop reading as soon as demand is met.
fn scan(args: &(Head, Op, usize)) -> Vec<u64> {
    let (head, op, limit) = args;
    let mut out = vec![];
    let mut cursor = head.clone();
    while out.len() < *limit {
        let Some(c) = get(&cursor) else { break };
        let x = c.element;
        match op {
            Op::Map => out.push(memo(c.symbol.tag("square"), |v: &u64| v * v, x)),
            Op::Filter => {
                if memo(c.symbol.tag("keep"), |v: &u64| v.is_multiple_of(3), x) {
                    out.push(x)
                }
            }
            Op::Reverse => out.push(x),
            _ => unreachable!(),
        }
        cursor = c.next;
    }
    if *op == Op::Reverse {
        out.reverse()
    }
    out
}

fn compute(args: &(Head, Op, usize)) -> Vec<u64> {
    let (head, op, limit) = args;
    match op {
        Op::Sort => merge_prefix(head, *limit),
        Op::Tree | Op::Sum | Op::Max => {
            let t = within_space(&sym!(tree), || lt::from_list(&get(head))).unwrap();
            if *op == Op::Tree {
                let mut values = vec![];
                tree_values(&t, &mut values);
                values
            } else {
                vec![within_space(&sym!(fold), || {
                    lt::reduce(
                        &t,
                        &0,
                        |_, x| *x,
                        if *op == Op::Max {
                            |_, x, y| *x.max(y)
                        } else {
                            |_, x, y| x + y
                        },
                    )
                })]
            }
        }
        _ => scan(args),
    }
}

fn fresh(op: Op, input: &[u64], limit: usize) -> Vec<u64> {
    match op {
        Op::Map => input.iter().take(limit).map(|x| x.pow(2)).collect(),
        Op::Filter => input
            .iter()
            .copied()
            .filter(|x| x % 3 == 0)
            .take(limit)
            .collect(),
        Op::Reverse => input.iter().rev().copied().collect(),
        Op::Tree => input.to_vec(),
        Op::Sum => vec![input.iter().sum()],
        Op::Max => vec![*input.iter().max().unwrap()],
        Op::Sort => {
            let mut v = input.to_vec();
            v.sort_unstable();
            v.truncate(limit);
            v
        }
    }
}

fn run(name: &str, n: usize, edits: usize, demand: usize) {
    set_history_mode(false);
    reset_stats();
    let mut elapsed = 0;
    let mut baseline = 0;
    if name == "eg-clean-dirty" {
        let input = cell(sym!(input), 2_i64);
        let root = thunk(
            sym!(cap),
            capped,
            thunk(sym!(square), square, input.clone()),
        );
        for i in 0..=edits {
            let x = [2_i64, -2, 3][i % 3];
            let start = Instant::now();
            if i > 0 {
                put(&input, x);
            }
            let answer = force(&root);
            elapsed += start.elapsed().as_nanos();
            let start = Instant::now();
            let expected = std::hint::black_box(x * x).min(100);
            baseline += start.elapsed().as_nanos();
            assert_eq!(answer, expected);
        }
    } else {
        let example = name.starts_with("eg-");
        let op = match name {
            "list-tree" => Op::Tree,
            "list-tree-max" => Op::Max,
            "list-tree-sum" => Op::Sum,
            "list-reverse" => Op::Reverse,
            s if s.ends_with("filter") => Op::Filter,
            s if s.starts_with("list-lazy-mergesort") => Op::Sort,
            _ => Op::Map,
        };
        let limit = if name.starts_with("list-lazy-") {
            demand
        } else {
            usize::MAX
        };
        let mut input = if name == "eg-oopsla2015-sec2" {
            vec![0, 1, 3]
        } else if example {
            vec![97, 98, 99, 0, 1, 3]
        } else {
            random::generate_random_input(12345, n as u32)
                .into_iter()
                .map(|(_, x)| x)
                .collect()
        };
        let start = Instant::now();
        let head = cell(
            sym!(head),
            list::from_iter(
                input
                    .iter()
                    .enumerate()
                    .map(|(i, x)| (Symbol::nat(i as u64 + 1), *x)),
            ),
        );
        list_tree::make_nil::<u64>();
        let root = thunk(sym!(root), compute, (head.clone(), op, limit));
        elapsed += start.elapsed().as_nanos();
        let mut rng = random::FastRandIter::new(None, 12452);
        for i in 0..=edits {
            if i > 0 && (!example || i == 1) {
                let pos = if example { input.len() - 1 } else { 0 };
                let x = if example {
                    2
                } else {
                    rng.next().unwrap() as u64 % (100 * n as u64)
                };
                let start = Instant::now();
                let mut at = list::cursor(head.clone());
                for _ in 0..pos {
                    at = list::next(&at).unwrap()
                }
                list::insert(&at, Symbol::nat(input.len() as u64 + 1), x);
                elapsed += start.elapsed().as_nanos();
                let start = Instant::now();
                input.insert(pos, x);
                baseline += start.elapsed().as_nanos();
            }
            let start = Instant::now();
            let answer = force(&root);
            elapsed += start.elapsed().as_nanos();
            let start = Instant::now();
            let expected = fresh(op, &input, limit);
            baseline += start.elapsed().as_nanos();
            assert_eq!(answer, expected, "{name} step {i}");
        }
    }
    let s = stats();
    println!(
        "{name} checks={} fresh_ns={baseline} adapton_ns={elapsed} reevaluations={} reuses={}",
        edits + 1,
        s.reevaluations,
        s.reuses
    );
}

fn main() {
    let a: Vec<_> = env::args().skip(1).collect();
    let case = a.first().map_or("--list", String::as_str);
    if case == "--list" {
        println!("{}", CASES.join("\n"));
        return;
    }
    if a.len() > 4 || (case != "all" && !CASES.contains(&case)) {
        eprintln!("usage: adapton-lab-bench --list | CASE|all [N [EDITS [DEMAND]]]");
        std::process::exit(2);
    }
    let arg = |i: usize, d| {
        a.get(i)
            .map_or(d, |s| s.parse::<usize>().expect("expected integer"))
    };
    let (n, edits, demand) = (arg(1, 1024), arg(2, 8), arg(3, 32));
    assert!((1..=1000000).contains(&n) && edits <= 1000000);
    for &name in CASES {
        if case == "all" || case == name {
            run(name, n, edits, demand)
        }
    }
}

#[test]
fn catalog_matches_fresh() {
    for &name in CASES {
        for demand in [0, 1, 33, 200] {
            run(name, 97, 5, demand)
        }
    }
}
