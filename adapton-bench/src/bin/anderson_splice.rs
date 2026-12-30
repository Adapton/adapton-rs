//! How many range queries justify keeping sums across a list shuffle?
//!
//! The editor cuts a list into pieces and rejoins them in a different order.
//! Each piece contains immutable bytes. The client asks for a prefix or several
//! inclusive ranges. A range sum can reuse the difference of two suffix sums.
//!
//! The driver stores successors in [cells](adapton_rs::Cell). Redirecting a link
//! with [put] changes which suffix a [thunk](adapton_rs::Thunk)
//! reads. The other clients scan bytes, walk cached block sums or rebuild a
//! prefix index for range queries. Compare the [comb forest](../anderson_forest/index.html)
//! for exchanges between components and [blocks](../anderson_blocks/index.html)
//! for changing values in place.
//!
//! [Workload guide](../adapton_bench/index.html)
use adapton_rs::*;
use std::{
    io::{self, Read},
    time::Instant,
};
type Link = Cell<Option<Thunk<u32>>>;
fn prefix((value, next, end): &(u32, Link, bool)) -> u32 {
    if *end {
        *value
    } else {
        value + get(next).as_ref().map_or(0, force)
    }
}
fn main() {
    let mode = std::env::args().nth(1).unwrap();
    let ranges = std::env::args().nth(2).as_deref() == Some("--ranges");
    let mut text = String::new();
    io::stdin().read_to_string(&mut text).unwrap();
    let mut fields = text.split_whitespace().map(|x| x.parse::<usize>().unwrap());
    let n = fields.next().unwrap();
    let width = fields.next().unwrap();
    let target = n / 2 - 1;
    let bytes: Vec<u8> = (0..n * width)
        .map(|i| ((i * 37 + i / 251) % 251) as u8)
        .collect();
    for base in [0, 2 * n] {
        let mut links = Vec::new();
        let mut nodes = Vec::new();
        let mut next = Vec::new();
        let mut sums: Vec<u32> = Vec::new();
        let mut times = Vec::new();
        for step in 0..33 {
            let head = fields.next().unwrap();
            let edits: Vec<_> = (0..fields.next().unwrap())
                .map(|_| (fields.next().unwrap(), fields.next().unwrap()))
                .collect();
            let queries = if ranges {
                (0..fields.next().unwrap())
                    .map(|_| (fields.next().unwrap(), fields.next().unwrap()))
                    .collect::<Vec<_>>()
            } else {
                vec![(head, target)]
            };
            let mut answers = Vec::with_capacity(queries.len());
            let t = Instant::now();
            if step == 0 {
                if mode != "fresh" {
                    sums = bytes.chunks(width).map(sum).collect();
                }
                if mode == "dd" {
                    links = (0..n)
                        .map(|i| cell(Symbol::nat((base + i) as u64), None))
                        .collect();
                    nodes = sums
                        .iter()
                        .enumerate()
                        .map(|(i, &v)| {
                            thunk(
                                Symbol::nat((base + n + i) as u64),
                                prefix,
                                (v, links[i].clone(), !ranges && i == target),
                            )
                        })
                        .collect();
                    for i in 0..n - 1 {
                        put(&links[i], Some(nodes[i + 1].clone()));
                    }
                } else {
                    next = (1..=n).collect();
                }
            }
            if mode == "dd" {
                for &(i, j) in &edits {
                    put(&links[i], nodes.get(j).cloned());
                }
                for &(start, end) in &queries {
                    let total = force(&nodes[start]);
                    let rest = if ranges {
                        get(&links[end]).as_ref().map_or(0, force)
                    } else {
                        0
                    };
                    answers.push(total - rest);
                }
            } else {
                for &(i, j) in &edits {
                    next[i] = j;
                }
                let mut index = Vec::new();
                if mode == "index" {
                    index.resize(n, 0);
                    let mut i = head;
                    let mut total = 0;
                    while i < n {
                        total += sums[i];
                        index[i] = total;
                        i = next[i];
                    }
                }
                for &(start, end) in &queries {
                    if mode == "index" {
                        answers.push(index[end] + sums[start] - index[start]);
                        continue;
                    }
                    let mut i = start;
                    let mut a = 0;
                    loop {
                        a += if mode == "fresh" {
                            sum(&bytes[i * width..(i + 1) * width])
                        } else {
                            sums[i]
                        };
                        if i == end {
                            break;
                        }
                        i = next[i];
                    }
                    answers.push(a);
                }
            }
            times.push((answers, t.elapsed().as_nanos()));
        }
        for (a, t) in times {
            for v in a {
                print!("{v} ");
            }
            println!("{t}");
        }
    }
}
fn sum(b: &[u8]) -> u32 {
    b.iter().map(|&x| u32::from(x)).sum()
}
