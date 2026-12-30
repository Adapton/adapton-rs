//! Moving pieces of a linked sequence. See docs/anderson/psac.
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
        value + force(&get(next).unwrap())
    }
}
fn main() {
    let mode = std::env::args().nth(1).unwrap();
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
                                (v, links[i].clone(), i == target),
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
            let answer = if mode == "dd" {
                for &(i, j) in &edits {
                    put(&links[i], nodes.get(j).cloned());
                }
                force(&nodes[head])
            } else {
                for &(i, j) in &edits {
                    next[i] = j;
                }
                let mut i = head;
                let mut a = 0;
                loop {
                    a += if mode == "fresh" {
                        sum(&bytes[i * width..(i + 1) * width])
                    } else {
                        sums[i]
                    };
                    if i == target {
                        break;
                    }
                    i = next[i];
                }
                a
            };
            times.push((answer, t.elapsed().as_nanos()));
        }
        for (a, t) in times {
            println!("{a} {t}");
        }
    }
}
fn sum(b: &[u8]) -> u32 {
    b.iter().map(|&x| u32::from(x)).sum()
}
