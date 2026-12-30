//! Can a subtotal follow a piece of a comb into another tree?
//!
//! Two cuts and two links exchange suffixes. After the exchange, the reader
//! asks for spine weight, component weight and the weight below a landmark
//! that follows its vertex. Asking about one root or all roots changes how
//! many of the moved pieces the computation must visit.
//!
//! The driver reads successor cells by [name](adapton_rs::cell_at) and uses
//! [memo] to save summaries. The naming policy decides
//! whether a new traversal can find them again. A scan follows the edited links.
//! Compare [fixed combs](../anderson_comb/index.html) for weight edits and
//! [ordered forests](../anderson_trees/index.html) for arbitrary branch shapes.
//!
//! [Workload guide](../adapton_bench/index.html)
use adapton_rs::*;
use std::{
    io::{self, Read},
    time::Instant,
};

const END: usize = 1 << 24;
const BLOCK: usize = 64;

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
struct Args {
    start: usize,
    level: usize,
    base: usize,
    random: bool,
    policy: usize,
    position: usize,
}

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
struct Summary {
    next: usize,
    blocks: usize,
    path: usize,
    total: usize,
}

fn height(i: usize, random: bool) -> usize {
    let x = if random {
        let z = (i as u32).wrapping_add(9100).wrapping_mul(0x9e3779b1);
        z ^ (z >> 16)
    } else {
        i as u32
    };
    x.trailing_zeros() as usize
}

// A cluster ends immediately before the next survivor at this level.
fn contract(a: &Args) -> Summary {
    let mut s = Summary {
        next: a.start,
        blocks: 0,
        path: 0,
        total: 0,
    };
    loop {
        let i = s.next;
        if a.level == a.base {
            for v in i * BLOCK..(i + 1) * BLOCK {
                let spine = (37 * v + 11) % 251;
                s.path += spine;
                s.total += spine + (71 * v + 13) % 257;
            }
            s.next = get(&cell_at::<usize>(Symbol::nat(i as u64)));
            s.blocks += 1;
        } else {
            let child = cluster(Args {
                start: i,
                level: a.level - 1,
                position: if a.policy == 1 {
                    a.position + s.blocks
                } else {
                    a.position
                },
                ..*a
            });
            s.next = child.next;
            s.blocks += child.blocks;
            s.path += child.path;
            s.total += child.total;
        }
        if s.next == END || height(s.next, a.random) >= a.level {
            return s;
        }
    }
}

fn cluster(a: Args) -> Summary {
    if a.policy == 2 && a.level > a.base {
        return contract(&a);
    }
    let key = if a.policy == 1 {
        a.position
    } else {
        a.position + a.start
    };
    memo(Symbol::nat(((a.level + 1) * END + key) as u64), contract, a)
}

// Same partition and summaries as the incremental evaluator, using flat links.
fn fresh(a: &Args, links: &[usize]) -> Summary {
    let mut s = Summary {
        next: a.start,
        blocks: 0,
        path: 0,
        total: 0,
    };
    loop {
        let i = s.next;
        if a.level == a.base {
            for v in i * BLOCK..(i + 1) * BLOCK {
                let spine = (37 * v + 11) % 251;
                s.path += spine;
                s.total += spine + (71 * v + 13) % 257;
            }
            s.next = links[i];
            s.blocks += 1;
        } else {
            let child = fresh(
                &Args {
                    start: i,
                    level: a.level - 1,
                    ..*a
                },
                links,
            );
            s.next = child.next;
            s.blocks += child.blocks;
            s.path += child.path;
            s.total += child.total;
        }
        if s.next == END || height(s.next, a.random) >= a.level {
            return s;
        }
    }
}

fn main() {
    let args: Vec<usize> = std::env::args()
        .skip(1)
        .map(|x| x.parse().unwrap())
        .collect();
    let [policy, base, rand, demand, counts] = args[..] else {
        panic!("expected five arguments")
    };
    let mut text = String::new();
    io::stdin().read_to_string(&mut text).unwrap();
    let mut words = text
        .split_ascii_whitespace()
        .map(|x| x.parse::<usize>().unwrap());
    let mut next = || words.next().unwrap();
    let n = next();
    assert!(n.is_power_of_two() && (256..=16384).contains(&n));
    assert!(policy <= 4 && demand <= 8 && (base <= 8 || (base == 32 && policy == 0)));
    let len = n / 8;
    let mut links: Vec<_> = (0..n)
        .map(|i| {
            if (i + 1).is_multiple_of(len) {
                END
            } else {
                i + 1
            }
        })
        .collect();
    let edits: Vec<_> = (0..next()).map(|_| (next(), next())).collect();
    let top = n.ilog2() as usize + 2;
    set_mode(if counts == 1 {
        Mode::Performance
    } else {
        Mode::Timing
    });
    let mut rows = Vec::new();
    for step in 0..=edits.len() {
        if counts == 1 {
            reset_stats();
        }
        let start = Instant::now();
        if step == 0 && policy > 0 {
            for (i, &x) in links.iter().enumerate() {
                cell(Symbol::nat(i as u64), x);
            }
        }
        if step > 0 {
            let (a, b) = edits[step - 1];
            links.swap(a, b);
            if policy > 0 {
                for i in [a, b] {
                    put(&cell_at(Symbol::nat(i as u64)), links[i]);
                }
            }
        }
        let mut answers = Vec::new();
        for q in 0..demand {
            for j in 0..2 {
                let a = Args {
                    start: q * len + j * (len / 2),
                    level: top.max(base),
                    base,
                    random: rand == 1,
                    policy,
                    position: if policy == 1 || policy == 4 {
                        (2 * q + j) * n
                    } else {
                        0
                    },
                };
                let s = if policy == 0 {
                    fresh(&a, &links)
                } else {
                    cluster(a)
                };
                assert_eq!(s.next, END);
                if j == 0 {
                    answers.push(s.path);
                }
                answers.push(s.total);
            }
        }
        let ns = start.elapsed().as_nanos();
        let work = if counts == 1 {
            let s = stats();
            (s.misses, s.reevaluations, s.repair_checks, s.gets)
        } else {
            (0, 0, 0, 0)
        };
        rows.push((ns, work, answers));
    }
    for (ns, (m, r, c, g), answers) in rows {
        print!("{ns},{m},{r},{c},{g}");
        for x in answers {
            print!(",{x}");
        }
        println!();
    }
}
