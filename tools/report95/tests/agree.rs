//! Both programs, at every demand, agree with a sort from scratch after each of a series of kept removals, including
//! removals that start a chunk and removals of sticky elements.
use report95::common::{demand_bound, input, parse_demand, removal_symbol, sorted_without};
use report95::{adapton, salsa_sort};

fn check(n: u32, k: u64, demand: &str, positions: &[usize]) {
    let inp = input(n, k, 3);
    let total = inp.chunks.len() as u64;
    let (one, bound) = demand_bound(parse_demand(demand), total, k);
    let (a, va) = adapton::Program::first_run(&inp, one, bound);
    let (mut s, vs) = salsa_sort::Program::first_run(&inp, one, bound);
    assert_eq!(va, vs, "first run, {demand}");
    let mut removed = Vec::new();
    for &p in positions {
        let sym = removal_symbol(&inp, p);
        let va = a.remove(&sym);
        let vs = s.remove(&sym);
        removed.push(p);
        let want = sorted_without(&inp, &removed);
        assert_eq!(va, vs, "after removing {removed:?}, {demand}");
        assert!(!va.is_empty() && va[..] == want[..va.len()], "a sorted prefix after {removed:?}, {demand}");
    }
}

#[test]
fn agree_small() {
    // every position of a small input, one after another, from the front
    let n = 300;
    let all: Vec<usize> = (0..n as usize - 1).collect();
    for d in ["one", "frac:0.25", "all"] {
        check(n, 3, d, &all);
    }
}

#[test]
fn agree_scattered() {
    let n = 5000;
    let mut ps: Vec<usize> = (0..60).map(|i| (i * 7919 + 13) % (n as usize)).collect();
    ps.sort();
    ps.dedup();
    for k in [4, 6] {
        for d in ["one", "frac:0.1", "frac:0.5", "all"] {
            check(n, k, d, &ps);
        }
    }
}

#[test]
fn agree_random_orders() {
    // removals in seeded random orders, every demand, several K: adapton-rs 0.1.0 lost elements after a few of these
    // (^ticket(1048)); each removal kept and queried
    let n = 2000u32;
    for seed in 1..=4u64 {
        let mut ps: Vec<usize> = (0..n as usize - 1).collect();
        let mut x = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
        for i in (1..ps.len()).rev() {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            ps.swap(i, (x % (i as u64 + 1)) as usize);
        }
        ps.truncate(400);
        for k in [1, 2, 3, 5] {
            for d in ["one", "frac:0.25", "all"] {
                check(n, k, d, &ps);
            }
        }
    }
}
