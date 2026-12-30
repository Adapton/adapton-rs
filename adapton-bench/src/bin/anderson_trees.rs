//! What can an ordered forest reuse when a branch moves?
//!
//! A subtree occupies a contiguous interval of an Euler tour. Cutting and
//! linking change the successors at its boundaries. After each edit, a reader
//! requests size, total weight, maximum path weight, height and a landmark
//! subtree sum for one or more original roots. A move within one component
//! can preserve the total while changing the height.
//!
//! The editor maintains tour links. [Named cells](adapton_rs::cell_at) expose
//! the links to a reduction built with [memo]. Naming by
//! position or by a stable tour token changes which intermediate answers survive.
//! Compare the [comb forest](../anderson_forest/index.html) for simpler shapes
//! and [component roots](../anderson_roots/index.html) for a cheaper query.
//!
//! [Workload guide](../adapton_bench/index.html)
use adapton_rs::*;
use std::{rc::Rc, time::Instant};

const PAGE: usize = 64;
const END: usize = (1 << 22) - 1;
const MASK: usize = 1023;
type Page = Rc<Vec<usize>>;

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
struct Query {
    start: usize,
    end: usize,
    level: usize,
    base: usize,
    hashed: bool,
    policy: usize,
    scope: usize,
    offset: usize,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Hash)]
struct Segment {
    next: usize,
    len: usize,
    sum: i64,
    balance: i64,
    peak: i64,
    depth: i64,
    height: i64,
}

impl Segment {
    fn append(&mut self, b: Self) {
        self.peak = self.peak.max(self.balance + b.peak);
        self.height = self.height.max(self.depth + b.height);
        self.depth += b.depth;
        self.balance += b.balance;
        self.sum += b.sum;
        self.len += b.len;
        self.next = b.next;
    }
    fn visit(&mut self, token: usize) {
        let weight = (token & MASK) as i64 - 512;
        self.sum += weight.max(0);
        self.balance += weight;
        self.peak = self.peak.max(self.balance);
        self.depth += weight.signum();
        self.height = self.height.max(self.depth);
        self.len += 1;
        self.next = token >> 10;
    }
}

fn boundary(i: usize, q: &Query) -> bool {
    if q.level == 32 || !i.is_multiple_of(PAGE) {
        return false;
    }
    let mut x = (i / PAGE) as u32;
    if q.hashed {
        x = x.wrapping_add(9100).wrapping_mul(0x9e3779b1);
        x ^= x >> 16;
    }
    x.trailing_zeros() as usize >= q.level
}

fn contract(q: &Query) -> Segment {
    fold(q, None)
}

fn cluster(q: Query, pages: Option<&[Page]>) -> Segment {
    if pages.is_some() || (q.policy == 2 && q.level > q.base) {
        return fold(&q, pages);
    }
    let key = if q.policy == 1 { q.offset } else { q.start };
    let name = ((q.scope * 64 + q.level + 1) << 22) + key;
    memo(Symbol::nat(name as u64), contract, q)
}

fn fold(q: &Query, pages: Option<&[Page]>) -> Segment {
    let mut s = Segment {
        next: q.start,
        ..Segment::default()
    };
    loop {
        if q.level == q.base {
            let id = s.next / PAGE;
            let saved: Page;
            let page = if let Some(flat) = pages {
                &flat[id]
            } else {
                saved = get(&cell_at(Symbol::nat(id as u64)));
                &saved
            };
            loop {
                s.visit(page[s.next % PAGE]);
                if s.next == q.end || s.next / PAGE != id || s.next.is_multiple_of(PAGE) {
                    break;
                }
            }
        } else {
            let offset = if q.policy == 1 { q.offset + s.len } else { 0 };
            s.append(cluster(
                Query {
                    start: s.next,
                    level: q.level - 1,
                    offset,
                    ..*q
                },
                pages,
            ));
        }
        if s.next == q.end || (q.level < 18 && boundary(s.next, q)) {
            return s;
        }
    }
}

fn main() {
    let args: Vec<usize> = std::env::args()
        .skip(1)
        .map(|x| x.parse().unwrap())
        .collect();
    let [policy, base, hashed, demand, counts] = args[..] else {
        panic!("expected five arguments")
    };
    use std::io::{BufRead, Read};
    let mut input = std::io::stdin().lock();
    let mut next = || {
        let mut word = String::new();
        input.read_line(&mut word).unwrap();
        word.trim().parse::<usize>().unwrap()
    };
    let n = next();
    assert!(n.is_power_of_two() && (4096..=1048576).contains(&n));
    let roots: Vec<_> = (0..8).map(|_| (next(), next(), next())).collect();
    let edits: Vec<_> = (0..next()).map(|_| (next(), next(), next())).collect();
    let mut weights = vec![0u8; 2 * n];
    input.read_exact(&mut weights).unwrap();
    let mut prev = vec![END; 2 * n];
    let mut pages: Vec<Page> = (0..2 * n / PAGE)
        .map(|p| {
            Rc::new(
                (0..PAGE)
                    .map(|j| {
                        let i = p * PAGE + j;
                        let to = if (i + 1).is_multiple_of(n / 4) {
                            END
                        } else {
                            i + 1
                        };
                        if to != END {
                            prev[to] = i;
                        }
                        (to << 10) + 384 + usize::from(weights[i])
                    })
                    .collect(),
            )
        })
        .collect();
    let mut rows = Vec::new();
    set_mode(if counts == 1 {
        Mode::Performance
    } else {
        Mode::Timing
    });
    for step in 0..=edits.len() {
        if counts == 1 {
            reset_stats();
        }
        let now = Instant::now();
        if step == 0 && policy != 0 {
            for (i, page) in pages.iter().enumerate() {
                cell(Symbol::nat(i as u64), page.clone());
            }
        }
        if step > 0 {
            // Detach the inclusive interval [a,b] and insert after dest.
            let (a, b, dest) = edits[step - 1];
            let before = prev[a];
            let after = pages[b / PAGE][b % PAGE] >> 10;
            let tail = if dest == END {
                END
            } else {
                pages[dest / PAGE][dest % PAGE] >> 10
            };
            prev[a] = dest;
            let mut dirty = Vec::with_capacity(3);
            for (i, j) in [(before, after), (dest, a), (b, tail)] {
                if i == END {
                    continue;
                }
                let p = i / PAGE;
                let item = &mut Rc::make_mut(&mut pages[p])[i % PAGE];
                *item = (*item & MASK) + (j << 10);
                if j != END {
                    prev[j] = i;
                }
                if !dirty.contains(&p) {
                    dirty.push(p);
                }
            }
            if policy != 0 {
                for p in dirty {
                    put(&cell_at(Symbol::nat(p as u64)), pages[p].clone());
                }
            }
        }
        let mut answer = Vec::with_capacity(5 * demand);
        for (r, &(root, mark, close)) in roots.iter().take(demand).enumerate() {
            for (j, (start, end)) in [(root, END), (mark, close)].into_iter().enumerate() {
                let scope = if policy == 1 || policy == 4 {
                    2 * r + j
                } else if j == 0 {
                    0
                } else {
                    r + 1
                };
                let q = Query {
                    start,
                    end,
                    level: if base == 32 { 32 } else { 18 },
                    base,
                    hashed: hashed == 1,
                    policy,
                    scope,
                    offset: 0,
                };
                let s = cluster(q, if policy == 0 { Some(&pages) } else { None });
                if j == 0 {
                    assert_eq!((s.balance, s.depth), (0, 0));
                    answer.extend([s.len as i64 / 2, s.sum, s.peak, s.height]);
                } else {
                    answer.push(s.sum);
                }
            }
        }
        let ns = now.elapsed().as_nanos();
        let work = if counts == 1 {
            let s = stats();
            (s.misses, s.reevaluations, s.repair_checks, s.gets)
        } else {
            (0, 0, 0, 0)
        };
        rows.push((ns, work, answer));
    }
    for (ns, (m, r, c, g), answer) in rows {
        print!("{ns},{m},{r},{c},{g}");
        for v in answer {
            print!(",{v}");
        }
        println!();
    }
}
