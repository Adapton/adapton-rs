//! Report 030. A shared evaluator, three ways of maintaining its inputs.
use adapton_rs as a;
use salsa::Setter;
use std::{sync::Arc, time::Instant};
type V = Arc<Vec<u64>>;
type Edits = Vec<(usize, V)>;

fn eval(op: &str, x: &[V]) -> V {
    let err = |x: u64| (x / 100 == 1) as u64;
    let a = &x[0];
    Arc::new(match op {
        "join" => a.iter().chain(x[1].iter()).copied().collect(),
        "sort" => {
            let mut v = a.to_vec();
            v.sort();
            v
        }
        "merge" => {
            let mut left = a.iter().peekable();
            let mut right = x[1].iter().peekable();
            let mut out = Vec::with_capacity(a.len() + x[1].len());
            while let (Some(l), Some(r)) = (left.peek(), right.peek()) {
                out.push(*if l <= r { left.next() } else { right.next() }.unwrap());
            }
            out.extend(left);
            out.extend(right);
            out
        }
        "literal" => vec![if a[0] == 2 { 100 } else { 0 }],
        "plus" => vec![err(a[0]) + err(x[1][0])],
        "decl" => vec![a[0], 0, 0, 100 * a[1]],
        "use" => vec![a[0], x[1][0], x[2][0], err(x[1][3]) + err(x[2][3])],
        "scope" => {
            let (t, id, ty) = (a[0], x[1][4], x[1][5]);
            let cost = (ty != 1) as u64;
            match t {
                0 | 7 => vec![t, 0, 0, 0, id, ty],
                1 | 2 => vec![t, 0, 0, 0, t, 1],
                3 => vec![t, 0, 0, 100, 2, 2],
                4 => vec![t, id, id, 2 * cost, id, ty],
                5 => vec![t, id, 0, cost, 3, 1],
                6 => vec![t, id, 0, if id == 0 { 301 } else { (ty - 1) * 100 }, id, ty],
                _ => unreachable!(),
            }
        }
        "take" => a[..4].to_vec(),
        "gate" => {
            if a[0] == 1 {
                x[2].iter().chain(x[3].iter()).copied().collect()
            } else {
                x[1].to_vec()
            }
        }
        "range" => a
            .iter()
            .copied()
            .filter(|v| (x[1][0]..x[1][1]).contains(v))
            .collect(),
        _ => panic!("bad operation"),
    })
}

#[salsa::db]
#[derive(Clone, Default)]
struct Db {
    storage: salsa::Storage<Self>,
}
#[salsa::db]
impl salsa::Database for Db {}
#[salsa::input]
struct Node {
    #[returns(ref)]
    op: String,
    #[returns(ref)]
    deps: Vec<Node>,
    #[returns(clone)]
    value: V,
}
#[salsa::tracked(returns(clone))]
fn query(db: &dyn salsa::Database, n: Node) -> V {
    if n.op(db) == "var" {
        return n.value(db);
    }
    let xs: Vec<_> = n.deps(db).iter().map(|&d| query(db, d)).collect();
    eval(n.op(db), &xs)
}

type Recipe = (String, Vec<(u64, bool)>);
fn compute((op, deps): &Recipe) -> V {
    let xs: Vec<V> = deps
        .iter()
        .map(|&(i, var)| {
            let s = a::Symbol::nat(i + 1);
            if var {
                a::get(&a::cell_at(s))
            } else {
                a::force(&a::thunk_at(s))
            }
        })
        .collect();
    eval(op, &xs)
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let mut plan = vec![];
    let mut steps = vec![];
    let mut edits = Edits::new();
    for line in std::fs::read_to_string(&args[2]).unwrap().lines() {
        let mut it = line.split_whitespace();
        let op = it.next().unwrap();
        let xs: Vec<u64> = it.map(|s| s.parse().unwrap()).collect();
        match op {
            "set" => edits.push((xs[0] as usize, Arc::new(xs[1..].to_vec()))),
            "ask" => steps.push(std::mem::take(&mut edits)),
            _ => plan.push((op.to_owned(), Arc::new(xs))),
        }
    }
    let mut times = Vec::new();
    let n = plan.len();
    a::set_mode(a::Mode::Timing);
    let start = Instant::now();
    let mut run: Box<dyn FnMut(&Edits) -> V> = match args[1].as_str() {
        "fresh" => {
            let mut vs = vec![V::default(); n];
            Box::new(move |edits| {
                for (i, x) in edits {
                    plan[*i].1 = x.clone()
                }
                for (i, (op, args)) in plan.iter().enumerate() {
                    vs[i] = if op == "var" {
                        args.clone()
                    } else {
                        let xs: Vec<_> = args.iter().map(|&j| vs[j as usize].clone()).collect();
                        eval(op, &xs)
                    }
                }
                vs[n - 1].clone()
            })
        }
        "adapton" => {
            for (i, (op, args)) in plan.iter().enumerate() {
                let s = a::Symbol::nat(i as u64 + 1);
                if op == "var" {
                    a::cell(s, args.clone());
                } else {
                    let deps = args
                        .iter()
                        .map(|&j| (j, plan[j as usize].0 == "var"))
                        .collect();
                    a::thunk(s, compute, (op.clone(), deps));
                }
            }
            Box::new(move |edits| {
                for (i, x) in edits {
                    a::put(&a::cell_at(a::Symbol::nat(*i as u64 + 1)), x.clone())
                }
                a::force(&a::thunk_at(a::Symbol::nat(n as u64)))
            })
        }
        "salsa" => {
            let mut db = Db::default();
            let mut nodes = Vec::new();
            for (op, args) in &plan {
                let (deps, value) = if op == "var" {
                    (vec![], args.clone())
                } else {
                    (
                        args.iter().map(|&j| nodes[j as usize]).collect(),
                        V::default(),
                    )
                };
                nodes.push(Node::new(&db, op.clone(), deps, value));
            }
            Box::new(move |edits| {
                for (i, x) in edits {
                    nodes[*i].set_value(&mut db).to(x.clone());
                }
                query(&db, nodes[n - 1])
            })
        }
        _ => panic!("bad method"),
    };
    for (i, edits) in steps.iter().enumerate() {
        let t = if i == 0 { start } else { Instant::now() };
        let result = std::hint::black_box(run(edits));
        times.push(t.elapsed().as_nanos());
        if args[3] == "check" {
            println!("{result:?}")
        }
    }
    if args[3] == "time" {
        for ns in times {
            println!("{ns}")
        }
    }
}
