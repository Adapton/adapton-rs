// The smallest input (n, K) on which adapton-rs's sort, queried after each kept removal of positions 0, 1, 2, ..., goes wrong.
use report95::common::{demand_bound, input, parse_demand, removal_symbol, sorted_without};
use report95::adapton;
fn fails(n: u32, k: u64, sa: u64, d: &str) -> Option<usize> {
    let inp = input(n, k, sa);
    let total = inp.chunks.len() as u64;
    let (one, bound) = demand_bound(parse_demand(d), total, k);
    let (a, _) = adapton::Program::first_run(&inp, one, bound);
    let mut removed = Vec::new();
    for p in 0..(n as usize - 1) {
        let v = a.remove(&removal_symbol(&inp, p));
        removed.push(p);
        if v != sorted_without(&inp, &removed) { return Some(p); }
    }
    None
}
fn main() {
    let mut best: Option<(u32, u64, u64, usize)> = None;
    for n in (10..=300u32).step_by(5) {
        for k in 1..=4u64 {
            for sa in [1u64, 2, 3] {
                if let Some(p) = fails(n, k, sa, "all") {
                    if best.is_none_or(|b| (n as usize) * (p + 1) < (b.0 as usize) * (b.3 + 1)) { best = Some((n, k, sa, p)); println!("n {n} K {k} sticky K+{sa}: wrong after removing 0..={p}"); }
                }
            }
        }
    }
}
