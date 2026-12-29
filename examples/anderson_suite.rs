//! Run a straight-line arithmetic circuit and a trace of batched input edits.
use adapton_rs::*;
use std::{
    io::{self, Read},
    time::Instant,
};

type Node = Thunk<i64>;
fn eval(op: i64, x: i64, y: i64) -> i64 {
    match op {
        0 => x + y,
        1 => x - y,
        2 => x * y,
        3 => x.min(y),
        4 => x.max(y),
        5 => (x < y) as i64,
        6 => (x * y) & 0x3fffffff,
        7 => (x + y) & 0x3fffffff,
        _ => panic!("unknown gate"),
    }
}
fn read(c: &Cell<i64>) -> i64 {
    get(c)
}
fn gate((op, a, b): &(i64, Node, Node)) -> i64 {
    eval(*op, force(a), force(b))
}
// An indirect read follows the current pointer into a previous round.
fn lookup((index, base): &(Node, u64)) -> i64 {
    let offset = force(index);
    let target: Node = thunk_at(Symbol::nat(base + offset as u64));
    force(&target)
}
fn main() {
    let mut text = String::new();
    io::stdin().read_to_string(&mut text).unwrap();
    let mut tokens = text
        .split_ascii_whitespace()
        .map(|x| x.parse::<i64>().unwrap());
    let mut next = || tokens.next().unwrap();
    let n = next() as usize;
    let m = next() as usize;
    let steps = next();
    let mut data: Vec<_> = (0..n).map(|_| next()).collect();
    let gates: Vec<_> = (0..m)
        .map(|_| (next(), next() as usize, next() as usize))
        .collect();
    let trace: Vec<Vec<_>> = (0..steps)
        .map(|_| (0..next()).map(|_| (next() as usize, next())).collect())
        .collect();
    let mode = std::env::args().nth(1).unwrap();
    let count = mode == "counts";
    let graph = count || mode == "graph";
    set_mode(if count {
        Mode::Performance
    } else {
        Mode::Timing
    });
    let mut cells = Vec::new();
    let mut nodes = Vec::new();
    let mut out = Vec::new();
    for (step, edits) in trace.iter().enumerate() {
        if count {
            reset_stats();
        }
        let start = Instant::now();
        let answer = if graph {
            if step == 0 {
                for (i, &x) in data.iter().enumerate() {
                    let c = cell(Symbol::nat(i as u64), x);
                    nodes.push(thunk(Symbol::nat((n + i) as u64), read, c.clone()));
                    cells.push(c);
                }
                for &(op, a, b) in &gates {
                    if op == 8 {
                        nodes.push(thunk(
                            Symbol::nat((n + nodes.len()) as u64),
                            lookup,
                            (nodes[a].clone(), (n + b) as u64),
                        ));
                        continue;
                    }
                    nodes.push(thunk(
                        Symbol::nat((n + nodes.len()) as u64),
                        gate,
                        (op, nodes[a].clone(), nodes[b].clone()),
                    ));
                }
            }
            for &(i, x) in edits {
                put(&cells[i], x);
            }
            force(nodes.last().unwrap())
        } else {
            data.truncate(n);
            for &(i, x) in edits {
                data[i] = x;
            }
            for &(op, a, b) in &gates {
                data.push(if op == 8 {
                    data[b + data[a] as usize]
                } else {
                    eval(op, data[a], data[b])
                });
            }
            *data.last().unwrap()
        };
        if count {
            let s = stats();
            println!(
                "{},{},{},{},{}",
                s.reevaluations, answer, s.edge_signals, s.repair_checks, s.misses
            );
        } else {
            out.push((start.elapsed().as_nanos(), answer));
        }
    }
    for (ns, answer) in out {
        println!("{ns},{answer}");
    }
}
