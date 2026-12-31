//! Report 045. Correct a roster entry and demand a sorted prefix.
//!
//! Use `mergesort45 SEED first|10|25|50|100 fresh|adapton|rope check|time [N [K]]`.
//! Example: `mergesort45 12345 25 rope check 100000 8`.
//! Fresh selects the same sticky prefix. Adapton uses level splits. Rope
//! retains an mrope over identical leaves with direct replacement handles.
//! Both reuse the port's Deferred and Filtered implementations below.
//! Check mode reads all answers against a separately maintained sorted vector.
//! Its stderr gives input chunk count, then each answer length. For timings
//! use only time mode, whose stdout gives cumulative nanoseconds from setup.
//! See adapton-bench/README.md for the measured revisions and replay guide.
mod first;
mod rank;
mod rope;
use std::sync::Arc;

use adapton_rs::{
    level_tree as lt,
    level_tree::{ChunkCell, ChunkList, LevelTree::*, OutChunk, Tree},
    list_tree as ls, *,
};
use std::{hint::black_box, rc::Rc, time::Instant};
fn sym(i: usize) -> Symbol {
    Symbol::nat(i as u64)
}
fn label(s: &str) -> Symbol {
    Symbol::text(s)
}
fn schedule(n: usize, seed: u32) -> Vec<usize> {
    let mut rng = random::FastRandIter::new(None, seed + 71);
    let mut ids: Vec<_> = (0..n).collect();
    for i in 0..128 {
        let j = i + (rng.next().unwrap() as usize) % (n - i);
        ids.swap(i, j)
    }
    ids
}

type RawKey = (u64, usize, bool);
mod packed;
use packed::Key;
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
struct Patch(usize, u64, Option<Rc<Patch>>);
type Leaf = (Rc<Vec<u64>>, Option<Rc<Patch>>);
// Newest patch wins. Walk the original leaf without cloning its values.
fn visit_values(b: &Leaf, mut emit: impl FnMut(usize, u64)) {
    let Some(head) = b.1.as_deref() else {
        for (i, &v) in b.0.iter().enumerate() {
            emit(i, v);
        }
        return;
    };
    if head.2.is_none() {
        for (j, &x) in b.0[..head.0].iter().enumerate() {
            emit(j, x);
        }
        emit(head.0, head.1);
        let next = head.0 + 1;
        for (j, &x) in b.0[next..].iter().enumerate() {
            emit(next + j, x);
        }
        return;
    }
    let mut edits = vec![];
    let mut p = Some(head);
    while let Some(e) = p {
        edits.push((e.0, e.1));
        p = e.2.as_deref();
    }
    edits.sort_by_key(|e| e.0);
    edits.dedup_by_key(|e| e.0);
    let mut start = 0;
    for (i, v) in edits {
        for (j, &x) in b.0[start..i].iter().enumerate() {
            emit(start + j, x);
        }
        emit(i, v);
        start = i + 1;
    }
    for (j, &x) in b.0[start..].iter().enumerate() {
        emit(start + j, x);
    }
}

#[test]
fn newest_wins_without_changing_base() {
    let base = Rc::new(vec![8, 2, 5, 9]);
    let mut leaf = (base.clone(), None);
    for (i, x) in [(0, 4), (3, 7), (0, 3)] {
        leaf.1 = Some(Rc::new(Patch(i, x, leaf.1.take())));
    }
    let mut a = Vec::new();
    visit_values(&leaf, |i, x| {
        assert_eq!(i, a.len());
        a.push(x);
    });
    assert_eq!(a, [3, 2, 5, 7]);
    assert_eq!(*base, [8, 2, 5, 9]);
}

fn input_tree<X: Data>(xs: &[(Symbol, Tree<X>)]) -> Tree<X> {
    let n = xs.len();
    if n == 1 {
        return xs[0].1.clone();
    }
    let m = 1.max(n / 3);
    let cut = (m..=n - m)
        .max_by_key(|&j| (xs[j].0.level(), j))
        .unwrap();
    let symbol = xs[cut].0.clone();
    cell(
        symbol.tag("gap"),
        Binary {
            symbol: symbol.clone(),
            level: symbol.level(),
            left: input_tree(&xs[..cut]),
            right: input_tree(&xs[cut..]),
        },
    )
}

fn prefix(a: &[u64], cuts: &[u64], rank: usize) -> Vec<u64> {
    let mut x = a.to_vec();
    let pivot = *x.select_nth_unstable(rank - 1).1;
    let end = cuts
        .iter()
        .copied()
        .filter(|&c| c > pivot)
        .min()
        .unwrap_or(u64::MAX);
    let mut m = rank;
    for j in rank..x.len() {
        if x[j] < end {
            x[m] = x[j];
            m += 1;
        }
    }
    x.truncate(m);
    x.sort_unstable();
    x
}

type Run = Arc<Vec<u64>>;
struct Work {
    names: Vec<Symbol>,
    raw: Vec<RawKey>,
    packed: Vec<u64>,
    cuts: Run,
    edits: Vec<(usize, u64)>,
    rank: usize,
    k: u64,
    check: bool,
}
impl Work {
    fn run<T>(
        &self,
        build: impl FnOnce() -> T,
        mut step: impl FnMut(&mut T, Option<(usize, u64)>),
        read: impl Fn(&T) -> Vec<u64>,
    ) {
        let mut a = self.packed.clone();
        let mut times = [0; 129];
        // The validation oracle maintains the full order independently of
        // the answer. Every encoded (key,slot) is unique, even for tied keys.
        let mut order = if self.check {
            let mut sorted = a.clone();
            sorted.sort_unstable();
            sorted
        } else {
            Vec::new()
        };
        let start = Instant::now();
        let mut state = build();
        for (i, time) in times.iter_mut().enumerate() {
            let edit = if i == 0 {
                None
            } else {
                Some(self.edits[i - 1])
            };
            step(&mut state, edit);
            *time = start.elapsed().as_nanos();
            if self.check {
                if let Some((p, x)) = edit {
                    order.remove(order.binary_search(&a[p]).unwrap());
                    a[p] = x * a.len() as u64 + p as u64;
                    order.insert(order.binary_search(&a[p]).unwrap_err(), a[p]);
                }
                let pivot = order[self.rank - 1];
                let end = self
                    .cuts
                    .iter()
                    .copied()
                    .filter(|&c| c > pivot)
                    .min()
                    .unwrap_or(u64::MAX);
                let limit = order.partition_point(|x| *x < end);
                eprintln!("{limit}");
                assert_eq!(read(&state), &order[..limit], "demand {i}");
            }
        }
        println!("{times:?}");
    }
    fn layout(&self) -> (Vec<usize>, Vec<u32>, RawKey, RawKey) {
        let mut starts = vec![0];
        let mut owner = vec![0u32; self.raw.len()];
        let mut lo = (u64::MAX, usize::MAX, false);
        let mut hi = lo;
        let pivot = if self.rank == 1 {
            0
        } else {
            *self.packed.clone().select_nth_unstable(self.rank - 1).1
        };
        for (i, s) in self.names.iter().enumerate() {
            if s.whole_level() >= self.k {
                if i > 0 {
                    starts.push(i);
                }
                let v = self.raw[i];
                if self.rank == 1 {
                    if v < lo {
                        hi = lo;
                        lo = v
                    } else if v < hi {
                        hi = v
                    }
                } else if s.whole_level() > self.k && self.packed[i] > pivot {
                    lo = lo.min(v)
                }
            }
            owner[i] = (starts.len() - 1) as u32;
        }
        (starts, owner, lo, hi)
    }
    fn measure(&self, client: &str) {
        let n = self.raw.len() as u64;
        let rank = self.rank;
        match client {
            "fresh" => {
                let initial = self.packed.clone();
                self.run(
                    || (initial, vec![]),
                    |(a, out), e| {
                        if let Some((p, x)) = e {
                            a[p] = x * n + p as u64;
                        }
                        *out = black_box(prefix(a, &self.cuts, rank));
                    },
                    |(_, out)| out.clone(),
                )
            }
            "adapton" | "rope" => self.run(
                || {
                    let (starts, owner, lo, hi) = self.layout();
                    let leaves: Vec<_> = starts
                        .iter()
                        .enumerate()
                        .map(|(j, &a)| {
                            let b = starts.get(j + 1).copied().unwrap_or(n as usize);
                            let s = self.names[a].clone();
                            let element =
                                (Rc::new(self.raw[a..b].iter().map(|x| x.0).collect()), None);
                            (
                                s.clone(),
                                cell(s.tag("leaf"), Element { symbol: s, element }),
                            )
                        })
                        .collect();
                    let rope = (client == "rope").then(|| rope::build(&leaves));
                    let tree = match &rope {
                        Some(t) => t.tree.clone(),
                        None => input_tree(&leaves),
                    };
                    ls::make_nil::<Key>();
                    let root = if rank == 1 {
                        thunk(
                            label("sorted"),
                            first::sorted,
                            (tree, (Key::cut(lo), Key::cut(hi))),
                        )
                    } else {
                        thunk(
                            label("sorted"),
                            rank::sorted,
                            (tree, self.k, rank, (lo.0, lo.1)),
                        )
                    };
                    (starts, owner, leaves, root, rope)
                },
                |(starts, owner, leaves, root, _), e| {
                    if let Some((p, x)) = e {
                        let j = owner[p] as usize;
                        let c = &leaves[j].1;
                        let Element {
                            symbol,
                            element: (base, prev),
                        } = peek(c).unwrap()
                        else {
                            unreachable!()
                        };
                        put(
                            c,
                            Element {
                                symbol,
                                element: (base, Some(Rc::new(Patch(p - starts[j], x, prev)))),
                            },
                        );
                    }
                    black_box(force(root));
                },
                |(_, _, _, root, _)| {
                    ls::peek_out_vals(&peek_thunk(root).unwrap())
                        .iter()
                        .map(|x| x.key() * n + x.slot() as u64)
                        .collect()
                },
            ),
            _ => panic!("unknown client"),
        }
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    if !(5..=7).contains(&args.len())
        || !matches!(args[2].as_str(), "first" | "10" | "25" | "50" | "100")
        || !matches!(args[4].as_str(), "check" | "time")
        || !matches!(args[3].as_str(), "fresh" | "adapton" | "rope")
    {
        eprintln!(
            "usage: mergesort45 SEED first|10|25|50|100 fresh|adapton|rope check|time [N [K]]"
        );
        std::process::exit(2);
    }
    let seed: u32 = args[1].parse().unwrap();
    let n: usize = args.get(5).map_or(100000, |n| n.parse().unwrap());
    assert!((10000..=1000000).contains(&n));
    let (k, rank) = match args[2].as_str() {
        "first" => (10, 1),
        "10" => (9, n / 10),
        "25" => (9, n / 4),
        "50" => (9, n / 2),
        "100" => (9, n),
        _ => panic!(),
    };
    let k = args.get(6).map_or(k, |k| k.parse().unwrap());
    assert!((8..=11).contains(&k));
    let names: Vec<_> = (1..=n).map(sym).collect();
    let raw: Vec<RawKey> = random::generate_random_input(seed, n as u32)
        .into_iter()
        .map(|(i, x)| (x, i as usize - 1, false))
        .collect();
    let packed: Vec<_> = raw.iter().map(|x| x.0 * n as u64 + x.1 as u64).collect();
    let cuts = Arc::new(
        (0..n)
            .filter(|&i| names[i].whole_level() >= k)
            .map(|i| packed[i])
            .collect(),
    );
    if args[4] == "check" {
        eprintln!(
            "{}",
            1 + names
                .iter()
                .skip(1)
                .filter(|s| s.whole_level() >= k)
                .count()
        );
    }
    let edits = schedule(n, seed)
        .into_iter()
        .zip(random::FastRandIter::new(Some(128), seed + 107))
        .map(|(p, x)| (p, x as u64 % (137 * n as u64)))
        .collect();
    set_mode(Mode::Timing);
    Work {
        names,
        raw,
        packed,
        cuts,
        edits,
        rank,
        k,
        check: args[4] == "check",
    }
    .measure(&args[3]);
}
