//! One measured run, one JSON row (the shape Hazel report 92's tools read):
//!
//!   bench SYSTEM N K DEMAND STICKY_ABOVE ROUND at:p,q,...
//!
//! SYSTEM is `adapton` or `salsa`; DEMAND is `one`, `all`, `frac:F` or `count:M`. The run times the plain baselines
//! from scratch, then the system's first run (ending at the demanded tree computed), then each removal at the given
//! input positions, kept, one after another, each followed by the demanded tree computed again. Every result is
//! checked, after its clock stops, against a sort from scratch of the edited input.
use std::time::Instant;

use report95::common::{demand_bound, input, parse_demand, removal_symbol, sorted_without};
use report95::{adapton, plain, salsa_sort};

fn us(t: Instant) -> u64 {
    t.elapsed().as_micros() as u64
}
fn rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/statm").ok().and_then(|s| s.split_whitespace().nth(1).and_then(|p| p.parse::<u64>().ok())).map_or(0, |p| p * 4)
}
fn good(got: &[u64], want: &[u64]) -> bool {
    !got.is_empty() && got.len() <= want.len() && got[..] == want[..got.len()]
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 8 {
        eprintln!("bench SYSTEM N K DEMAND STICKY_ABOVE ROUND at:p,q,...");
        std::process::exit(2);
    }
    let (system, n, k, demand, sticky_above, round) = (a[1].as_str(), a[2].parse::<u32>().unwrap(), a[3].parse::<u64>().unwrap(), a[4].as_str(), a[5].parse::<u64>().unwrap(), a[6].parse::<u64>().unwrap());
    let positions: Vec<usize> = a[7].trim_start_matches("at:").split(',').filter(|s| !s.is_empty()).map(|s| s.parse().unwrap()).collect();
    let wall = Instant::now();
    let inp = input(n, k, sticky_above);
    let total = inp.chunks.len() as u64;
    let d = parse_demand(demand);
    let (one, bound) = demand_bound(d, total, k);

    // the baselines, from scratch
    let t = Instant::now();
    let plain_sorted = plain::plain_sort(&inp.vals);
    let plain_us = us(t);
    let t = Instant::now();
    let pts = plain::plain_tree_sort(&inp.chunks);
    let ptsort = us(t);
    let t = Instant::now();
    let lazy = plain::lazy_prefix(&inp.chunks, k, d, total);
    let plazy = us(t);
    let mut ok = pts == plain_sorted && good(&lazy, &plain_sorted);

    // the first run, then the removals
    let rss_before = rss_kb();
    let mut removed: Vec<usize> = Vec::new();
    let mut reps: Vec<u64> = Vec::new();
    let (build, delems, nodes);
    match system {
        "adapton" => {
            let t = Instant::now();
            let (p, v) = adapton::Program::first_run(&inp, one, bound);
            build = us(t);
            ok &= good(&v, &plain_sorted) && v == lazy;
            delems = v.len();
            for &q in &positions {
                let s = removal_symbol(&inp, q);
                let t = Instant::now();
                let v = p.remove(&s);
                reps.push(us(t));
                removed.push(q);
                ok &= good(&v, &sorted_without(&inp, &removed));
            }
            nodes = p.nodes();
        }
        "salsa" => {
            let t = Instant::now();
            let (mut p, v) = salsa_sort::Program::first_run(&inp, one, bound);
            build = us(t);
            ok &= good(&v, &plain_sorted) && v == lazy;
            delems = v.len();
            for &q in &positions {
                let s = removal_symbol(&inp, q);
                let t = Instant::now();
                let v = p.remove(&s);
                reps.push(us(t));
                removed.push(q);
                ok &= good(&v, &sorted_without(&inp, &removed));
            }
            nodes = 0;
        }
        _ => panic!("SYSTEM: adapton or salsa"),
    }
    let rss_after = rss_kb();
    let reps_s: Vec<String> = reps.iter().map(|x| x.to_string()).collect();
    println!(
        "{{\"system\": \"{system}\", \"n\": {n}, \"K\": {k}, \"frac\": \"{demand}\", \"round\": {round}, \"sticky_above\": {sticky_above}, \"ok\": {ok}, \"wrong\": {}, \"chunks\": {total}, \"delems\": {delems}, \"nodes\": {nodes}, \"plain\": {plain_us}, \"ptsort\": {ptsort}, \"plazy\": {plazy}, \"build\": {build}, \"stream_us\": [{}], \"rss_before_kb\": {rss_before}, \"rss_after_kb\": {rss_after}, \"wall_s\": {:.2}}}",
        !ok,
        reps_s.join(", "),
        wall.elapsed().as_secs_f64()
    );
}
