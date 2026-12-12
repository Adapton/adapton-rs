//! Hazel report 92's bench program, in Rust over adapton_rs: the same input, chunks, sort, demand, removals and plain
//! baselines as the Fumola program that `tools/cmp-sweep.py` generates, timed between the same clock reads, printing
//! one JSON row in the shape `tools/report87-data.py` and `tools/mem-sweep.py` write, so the same page draws both.
//!
//!   report92 demand N K DEMAND STICKY_ABOVE ROUND at:p,q,...     (DEMAND: one | all | frac:F | count:M)
//!   report92 min N K STICKY_ABOVE ROUND at:p,q,...
//!   report92 mem ARM N K STICKY_ABOVE ROUND at:p,q,...           (ARM: plain | one | frac:F | all | least)
//!
//! Every repair is checked, after its clock stops, against a sort from scratch of the edited input.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use adapton_rs::level_tree::{self as lt, ChunkList, Demand, InChunk};
use adapton_rs::list::{self, List};
use adapton_rs::{cell, LEVEL_UNIT, force, get, graph_size, reset, reset_stats, scratch, stats, sym, thunk, within_space, Cell, Symbol, Thunk};

fn nat_le(a: &u64, b: &u64) -> bool {
    a <= b
}

// ---- the plain baselines, as the Fumola bench writes them

fn merge_into(l: &[u64], r: &[u64]) -> Vec<u64> {
    let mut acc = Vec::with_capacity(l.len() + r.len());
    let (mut i, mut j) = (0, 0);
    while i < l.len() && j < r.len() {
        if l[i] <= r[j] {
            acc.push(l[i]);
            i += 1;
        } else {
            acc.push(r[j]);
            j += 1;
        }
    }
    acc.extend_from_slice(&l[i..]);
    acc.extend_from_slice(&r[j..]);
    acc
}
fn plain_sort(a: &[u64]) -> Vec<u64> {
    if a.len() <= 1 {
        return a.to_vec();
    }
    let (l, r) = a.split_at(a.len() / 2);
    merge_into(&plain_sort(l), &plain_sort(r))
}
fn plain_min(a: &[u64]) -> u64 {
    let mut best = a[0];
    for x in &a[1..] {
        if *x < best {
            best = *x;
        }
    }
    best
}
enum Pure {
    Empty,
    Element(InChunk<u64>),
    Binary(Box<Pure>, Box<Pure>),
}
fn pure_tree(cs: &[(Symbol, InChunk<u64>)]) -> Pure {
    fn rec(cs: &[(Symbol, InChunk<u64>)], mut i: usize, mut left: Pure, parent: Option<u64>) -> (Pure, usize) {
        while i < cs.len() {
            let level = cs[i].0.level();
            if parent.is_none_or(|p| level <= p) {
                let (right, next) = rec(cs, i + 1, Pure::Element(cs[i].1.clone()), Some(level));
                left = Pure::Binary(Box::new(left), Box::new(right));
                i = next;
            } else {
                return (left, i);
            }
        }
        (left, i)
    }
    if cs.is_empty() {
        Pure::Empty
    } else {
        rec(cs, 1, Pure::Element(cs[0].1.clone()), None).0
    }
}
fn plain_reduce(t: &Pure) -> Option<u64> {
    match t {
        Pure::Empty => None,
        Pure::Element(c) => c.iter().map(|(_, x)| *x).min(),
        Pure::Binary(l, r) => match (plain_reduce(l), plain_reduce(r)) {
            (None, b) => b,
            (a, None) => a,
            (Some(x), Some(y)) => Some(x.min(y)),
        },
    }
}
fn plain_tree_sort(cs: &[(Symbol, InChunk<u64>)]) -> Vec<u64> {
    fn run(cs: &[(Symbol, InChunk<u64>)], start: usize, n: usize) -> Vec<u64> {
        if n == 0 {
            return vec![];
        }
        if n <= 1 {
            let v: Vec<u64> = cs[start].1.iter().map(|(_, x)| *x).collect();
            return plain_sort(&v);
        }
        let t = n / 3;
        let lo = if t < 1 { 1 } else { t };
        let hi = if t < 1 { n - 1 } else { n - t };
        let (mut best, mut best_level, mut found) = (lo, 0, false);
        for i in lo..=hi {
            let l = cs[start + i].0.level();
            if !found || l >= best_level {
                best = i;
                best_level = l;
                found = true;
            }
        }
        merge_into(&run(cs, start, best), &run(cs, start + best, n - best))
    }
    run(cs, 0, cs.len())
}

// ---- the lazy plain sort (^ticket(1034), Astra's 2 x 2: demand-driven, from scratch): the same balanced chunked merge
// sort, its leaves sorted when the run is built and each merge's rest a call-by-need thunk, as the DCG's, but with no
// graph: plain closures, each run at most once. It stops where the DCG's demanded tree stops: after the first chunk
// (#one), before the first chunk past the first whose name is above the demand's level, or at the end (#all).

type LList = Option<Rc<LCell>>;
struct LCell {
    chunk: Vec<(u64, Symbol)>,
    next: Lazy,
}
enum LazyState {
    Done(LList),
    Todo(Box<dyn FnOnce() -> LList>),
    Busy,
}
#[derive(Clone)]
struct Lazy(Rc<RefCell<LazyState>>);
impl Lazy {
    fn new(f: impl FnOnce() -> LList + 'static) -> Lazy {
        Lazy(Rc::new(RefCell::new(LazyState::Todo(Box::new(f)))))
    }
    fn done(v: LList) -> Lazy {
        Lazy(Rc::new(RefCell::new(LazyState::Done(v))))
    }
    fn force(&self) -> LList {
        let st = std::mem::replace(&mut *self.0.borrow_mut(), LazyState::Busy);
        let v = match st {
            LazyState::Done(v) => v,
            LazyState::Todo(f) => f(),
            LazyState::Busy => panic!("a lazy cell forced inside itself"),
        };
        *self.0.borrow_mut() = LazyState::Done(v.clone());
        v
    }
}
fn lazy_run(cs: &Rc<Vec<(Symbol, InChunk<u64>)>>, start: usize, n: usize, k: u64) -> LList {
    if n == 0 {
        return None;
    }
    if n == 1 {
        let c = &cs[start].1;
        if c.is_empty() {
            return None;
        }
        let mut v: Vec<(u64, Symbol)> = c.iter().map(|(s, x)| (*x, s.clone())).collect();
        v.sort_by_key(|e| e.0);
        return Some(Rc::new(LCell { chunk: v, next: Lazy::done(None) }));
    }
    let t = n / 3;
    let lo = if t < 1 { 1 } else { t };
    let hi = if t < 1 { n - 1 } else { n - t };
    let (mut best, mut best_level, mut found) = (lo, 0, false);
    for i in lo..=hi {
        let l = cs[start + i].0.level();
        if !found || l >= best_level {
            best = i;
            best_level = l;
            found = true;
        }
    }
    let left = lazy_run(cs, start, best, k);
    let right = lazy_run(cs, start + best, n - best, k);
    lazy_merge(left, 0, right, 0, k)
}
fn lazy_merge(mut xc: LList, mut i: usize, mut yc: LList, mut j: usize, k: u64) -> LList {
    let mut acc: Vec<(u64, Symbol)> = Vec::new();
    loop {
        let take_x = match (&xc, &yc) {
            (None, None) => return if acc.is_empty() { None } else { Some(Rc::new(LCell { chunk: acc, next: Lazy::done(None) })) },
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (Some(x), Some(y)) => x.chunk[i].0 <= y.chunk[j].0,
        };
        let e = if take_x { xc.as_ref().unwrap().chunk[i].clone() } else { yc.as_ref().unwrap().chunk[j].clone() };
        if !acc.is_empty() && e.1.level() >= k * LEVEL_UNIT {
            let next = Lazy::new(move || lazy_merge(xc, i, yc, j, k));
            return Some(Rc::new(LCell { chunk: acc, next }));
        }
        acc.push(e);
        if take_x {
            let c = xc.clone().unwrap();
            if i + 1 < c.chunk.len() {
                i += 1;
            } else {
                xc = c.next.force();
                i = 0;
            }
        } else {
            let c = yc.clone().unwrap();
            if j + 1 < c.chunk.len() {
                j += 1;
            } else {
                yc = c.next.force();
                j = 0;
            }
        }
    }
}
/// the demanded prefix's values, from scratch, lazily
fn lazy_prefix(cs: &[(Symbol, InChunk<u64>)], k: u64, d: Demand, total: u64) -> Vec<u64> {
    let cs = Rc::new(cs.to_vec());
    let mut cur = lazy_run(&cs, 0, cs.len(), k);
    let bound = lt::demand_level(d, total, k).map(|l| (l + 1) * LEVEL_UNIT - 1);
    let mut out = Vec::new();
    let mut first = true;
    while let Some(c) = cur {
        if !first && (d == Demand::One || bound.is_some_and(|b| c.chunk[0].1.level() > b)) {
            break;
        }
        first = false;
        out.extend(c.chunk.iter().map(|(x, _)| *x));
        cur = c.next.force();
    }
    out
}

// ---- the DCG program

fn out_tree_body(args: &(Thunk<ChunkList<u64>>, String, u64, u64)) -> Option<lt::Tree<lt::OutChunk<u64>>> {
    let (sorted, demand, total, k) = args;
    within_space(&sym!(outputTree), || lt::chunk_stream_tree_demand(&force(sorted), parse_demand(demand), *total, *k))
}
fn min_body(args: &lt::Tree<InChunk<u64>>) -> Option<u64> {
    fn chunk_min(_: &Symbol, c: &InChunk<u64>) -> Option<u64> {
        c.iter().map(|(_, x)| *x).min()
    }
    fn min2(_: &Symbol, a: &Option<u64>, b: &Option<u64>) -> Option<u64> {
        match (a, b) {
            (None, _) => *b,
            (_, None) => *a,
            (Some(x), Some(y)) => Some(*x.min(y)),
        }
    }
    lt::reduce_up(&get(args), &None, chunk_min, min2)
}
fn tree_body(head: &Cell<List<InChunk<u64>>>) -> Option<lt::Tree<InChunk<u64>>> {
    within_space(&sym!(inputTree), || lt::from_list(&get(head)))
}
fn parse_demand(d: &str) -> Demand {
    match d {
        "one" => Demand::One,
        "all" => Demand::All,
        _ if d.starts_with("frac:") => Demand::Fraction(d[5..].parse().expect("frac:F")),
        _ if d.starts_with("count:") => Demand::Count(d[6..].parse().expect("count:M")),
        _ => panic!("demand: one, all, frac:F or count:M"),
    }
}

fn rss_kb() -> u64 {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        unsafe {
            malloc_trim(0);
        }
    }
    std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| s.split_whitespace().nth(1).and_then(|p| p.parse::<u64>().ok()))
        .map_or(0, |pages| pages * 4)
}

struct Setup {
    raw: Vec<(Symbol, u64)>,
    raw_vals: Vec<u64>,
    chunks: Vec<(Symbol, InChunk<u64>)>,
    k: u64,
}
fn setup(n: u32, k: u64, sticky_above: u64) -> Setup {
    reset();
    reset_stats();
    adapton_rs::counters::clear();
    lt::set_sticky_level(k + sticky_above);
    let raw: Vec<(Symbol, u64)> = adapton_rs::random::generate_random_input(10, n).into_iter().map(|(i, x)| (Symbol::nat(i), x)).collect();
    let raw_vals = raw.iter().map(|(_, x)| *x).collect();
    let input = lt::sticky_input(&raw);
    let chunks = lt::chunk_input(&input, k);
    Setup { raw, raw_vals, chunks, k }
}
fn root_at(raw: &[(Symbol, u64)]) -> usize {
    let (mut best, mut best_level) = (1, 0);
    for (i, (s, _)) in raw.iter().enumerate().skip(1) {
        if s.level() > best_level {
            best = i;
            best_level = s.level();
        }
    }
    best
}
fn us(t: Instant) -> u64 {
    t.elapsed().as_micros() as u64
}
fn sorted_without(raw_vals: &[u64], raw: &[(Symbol, u64)], removed: &[usize]) -> Vec<u64> {
    let mut v: Vec<u64> = raw_vals.iter().enumerate().filter(|(i, _)| !removed.contains(i)).map(|(_, x)| *x).collect();
    v.sort();
    let _ = raw;
    v
}

fn demand_or_min(min: bool, n: u32, k: u64, demand: &str, sticky_above: u64, round: u64, positions: &[usize]) -> String {
    let wall = Instant::now();
    let st = setup(n, k, sticky_above);
    let root = root_at(&st.raw);
    // the plain baselines, from scratch, timed alone
    let tq = Instant::now();
    let pm = plain_min(&st.raw_vals);
    let pmin = us(tq);
    let tt = Instant::now();
    let ptm = plain_reduce(&pure_tree(&st.chunks));
    let ptmin = us(tt);
    let ts = Instant::now();
    let pts = plain_tree_sort(&st.chunks);
    let ptsort = us(ts);
    let tp = Instant::now();
    let plain_sorted = plain_sort(&st.raw_vals);
    let plain = us(tp);
    // (^ticket(1034)) the lazy plain sort, to the same demanded prefix, from scratch
    let (plazy, lazy_out) = if min {
        (0, Vec::new())
    } else {
        let tl = Instant::now();
        let v = lazy_prefix(&st.chunks, k, parse_demand(demand), st.chunks.len() as u64);
        (us(tl), v)
    };
    // the first run with a DCG
    let tb = Instant::now();
    let chunks = lt::chunk_input(&lt::sticky_input(&st.raw), st.k);
    let total = chunks.len() as u64;
    let dlevel = lt::demand_level(parse_demand(if min { "one" } else { demand }), total, k).unwrap_or(0);
    let head = within_space(&sym!(inputList), || cell(sym!(inputHead), list::from_iter(chunks)));
    let tree = thunk(sym!(LevelTreeFromList), tree_body, head.clone());
    let sorted = within_space(&sym!(mergeSort), || lt::balanced_chunk_sort_by(&head, k, nat_le));
    let min_t = thunk(sym!(MinTree), |t: &Thunk<Option<lt::Tree<InChunk<u64>>>>| force(t).and_then(|t| min_body(&t)), tree.clone());
    let out_tree = thunk(sym!(OutTree), out_tree_body, (sorted.clone(), demand.to_string(), total, k));
    let (delems, mut ok) = if min {
        let m = force(&min_t);
        (1, m == Some(pm) && ptm == Some(pm))
    } else {
        let t0 = force(&out_tree);
        let _ = us(tb);
        let out0 = lt::chunk_tree_vals(&t0);
        let ok0 = !out0.is_empty() && out0[..] == plain_sorted[..out0.len()] && pts == plain_sorted && lazy_out == out0;
        (out0.len(), ok0)
    };
    let build = us(tb);
    let nodes = graph_size().nodes;
    let shape = lt::tree_shape(&force(&tree));
    let rss0 = rss_kb();
    // the removals, each in scratch: the root's first, then the others
    let mut reps: Vec<String> = Vec::new();
    let mut wrong = false;
    for &p in std::iter::once(&root).chain(positions.iter()) {
        let s = lt::sticky_symbol(&st.raw[p].0);
        let (row, good) = scratch(|| {
            let s0 = stats();
            let e0 = adapton_rs::counters::get("chunkElements");
            let g0 = adapton_rs::counters::get("chunkMerged");
            let t0 = Instant::now();
            lt::chunk_remove(&head, &s);
            let good = if min {
                let got = force(&min_t);
                let tr = us(t0);
                let want = sorted_without(&st.raw_vals, &st.raw, &[p]);
                (tr, got == want.first().copied())
            } else {
                let now = force(&out_tree);
                let tr = us(t0);
                let got = lt::chunk_tree_vals(&now);
                let want = sorted_without(&st.raw_vals, &st.raw, &[p]);
                (tr, !got.is_empty() && got.len() <= want.len() && got[..] == want[..got.len()])
            };
            let s1 = stats();
            let row = format!(
                "[{}, {}, {}, {}, {}, {}]",
                good.0,
                s1.misses - s0.misses,
                s1.reevaluations - s0.reevaluations,
                adapton_rs::counters::get("chunkElements") - e0,
                adapton_rs::counters::get("chunkMerged") - g0,
                good.0
            );
            (row, good.1)
        });
        if !good {
            wrong = true;
        }
        reps.push(row);
    }
    if wrong {
        ok = false;
    }
    let reps_v: Vec<Vec<u64>> = reps.iter().map(|r| r.trim_matches(|c| c == '[' || c == ']').split(", ").map(|x| x.parse().unwrap()).collect()).collect();
    let repair_us: Vec<String> = reps_v.iter().map(|x| x[0].to_string()).collect();
    let counts: Vec<String> = reps_v.iter().map(|x| format!("[{}, {}, {}, {}]", x[1], x[2], x[3], x[4])).collect();
    let mode = if min { "\"min\": true, " } else { "" };
    let dem = if min { String::new() } else { format!("\"frac\": \"{}\", ", demand) };
    let sticky = if sticky_above != 3 { format!("\"sticky_above\": {}, ", sticky_above) } else { String::new() };
    format!(
        "{{\"n\": {n}, \"K\": {k}, \"mode\": \"native\", \"round\": {round}, \"cmp\": \"nat\", \"shape\": \"balanced\", {dem}{mode}{sticky}\"ok\": {ok}, \"exit\": 0, \"wrong\": {wrong}, \"wall_s\": {wall:.2}, \"rss_kb\": {rss0}, \"dlevel\": {dlevel}, \"delems\": {delems}, \"chunks\": {chunks}, \"cells\": 0, \"nodes\": {nodes}, \"plain\": {plain}, \"pmin\": {pmin}, \"ptmin\": {ptmin}, \"ptsort\": {ptsort}, \"plazy\": {plazy}, \"native\": 0, \"build\": {build}, \"leaves\": {l}, \"depth\": {d}, \"root_left\": {r}, \"repair_us\": [{rep}], \"stream_us\": [{rep}], \"counts\": [{cnt}], \"err\": \"\"}}",
        wall = wall.elapsed().as_secs_f64(),
        chunks = total,
        l = shape.0,
        d = shape.1,
        r = shape.2,
        rep = repair_us.join(", "),
        cnt = counts.join(", ")
    )
}

fn mem(arm: &str, n: u32, k: u64, sticky_above: u64, round: u64, positions: &[usize]) -> String {
    let wall = Instant::now();
    let st = setup(n, k, sticky_above);
    let mut edits: Vec<String> = Vec::new();
    // (^ticket(1048): every kept edit checked, after its clock stops and its memory is read, against the sort of what
    // remains, kept as a sorted vector with each removed value taken out)
    let mut want: Vec<u64> = st.raw_vals.clone();
    want.sort();
    let mut wrong = false;
    let (plain, build, nodes, rss0);
    if arm == "plain" {
        let tp = Instant::now();
        let _first = plain_sort(&st.raw_vals);
        plain = us(tp);
        build = 0;
        nodes = 0;
        rss0 = rss_kb();
        // each removal by position: the index found by a scan, the element cut out, the whole input sorted again
        let mut cur: Vec<(Symbol, u64)> = st.raw.clone();
        let mut last: Vec<u64>;
        for &p in positions {
            let t0 = Instant::now();
            if let Some(i) = cur.iter().position(|(s, _)| s == &st.raw[p].0) {
                cur.remove(i);
            }
            let vals: Vec<u64> = cur.iter().map(|(_, x)| *x).collect();
            last = plain_sort(&vals);
            let t = us(t0);
            edits.push(format!("[{}, {}, {}]", t, last.len(), rss_kb()));
            // (checked after the clock and the memory reading) the sort of what remains
            want_remove(&mut want, st.raw[p].1);
            if last != want {
                wrong = true;
            }
        }
    } else {
        plain = 0;
        let tb = Instant::now();
        let chunks = lt::chunk_input(&lt::sticky_input(&st.raw), k);
        let total = chunks.len() as u64;
        let head = within_space(&sym!(inputList), || cell(sym!(inputHead), list::from_iter(chunks)));
        // (the closure's result is what is checked: the minimum, or the demanded prefix's values)
        let least = arm == "least";
        let out: Box<dyn Fn() -> Vec<u64>> = if least {
            let tree = thunk(sym!(LevelTreeFromList), tree_body, head.clone());
            let min_t = thunk(sym!(MinTree), |t: &Thunk<Option<lt::Tree<InChunk<u64>>>>| force(t).and_then(|t| min_body(&t)), tree);
            Box::new(move || force(&min_t).into_iter().collect())
        } else {
            let sorted = within_space(&sym!(mergeSort), || lt::balanced_chunk_sort_by(&head, k, nat_le));
            let out_tree = thunk(sym!(OutTree), out_tree_body, (sorted, arm.to_string(), total, k));
            Box::new(move || lt::chunk_tree_vals(&force(&out_tree)))
        };
        let good = |got: &[u64], want: &[u64]| if least { got.first() == want.first() } else { !got.is_empty() && got.len() <= want.len() && got[..] == want[..got.len()] };
        let first = out();
        if !good(&first, &want) {
            wrong = true;
        }
        build = us(tb);
        nodes = graph_size().nodes;
        rss0 = rss_kb();
        for &p in positions {
            let s = lt::sticky_symbol(&st.raw[p].0);
            let t0 = Instant::now();
            lt::chunk_remove(&head, &s);
            let got = out();
            let t = us(t0);
            edits.push(format!("[{}, {}, {}]", t, graph_size().nodes, rss_kb()));
            want_remove(&mut want, st.raw[p].1);
            if !good(&got, &want) {
                wrong = true;
            }
        }
    }
    let name = match arm {
        "plain" => "plain".to_string(),
        "least" => "least".to_string(),
        "one" => "sort one chunk".to_string(),
        "all" => "sort all".to_string(),
        a if a.starts_with("frac:") => format!("sort fraction {}", &a[5..]),
        a => a.to_string(),
    };
    format!(
        "{{\"arm\": \"{name}\", \"K\": {k}, \"round\": {round}, \"ok\": {ok}, \"wrong\": {wrong}, \"exit\": 0, \"wall_s\": {w:.1}, \"peak_kb\": null, \"chunks\": 0, \"nodes\": {nodes}, \"plain\": {plain}, \"build\": {build}, \"rss0\": {rss0}, \"edits\": [{e}], \"err\": \"\"}}",
        w = wall.elapsed().as_secs_f64(),
        e = edits.join(", "),
        ok = !wrong
    )
}

/// one occurrence of `x` out of the sorted vector `v`
fn want_remove(v: &mut Vec<u64>, x: u64) {
    if let Ok(i) = v.binary_search(&x) {
        v.remove(i);
    }
}

fn positions(arg: &str) -> Vec<usize> {
    arg.strip_prefix("at:").expect("at:p,q,...").split(',').filter(|s| !s.is_empty()).map(|s| s.parse().unwrap()).collect()
}

fn main() {
    // (the graph's recursion runs deep at the larger K: a big stack, as Fumola's runs use)
    let child = std::thread::Builder::new().stack_size(1 << 30).spawn(|| {
        let a: Vec<String> = std::env::args().collect();
        let p = |i: usize| a.get(i).unwrap_or_else(|| panic!("{}", USAGE)).clone();
        let line = match p(1).as_str() {
            "demand" => demand_or_min(false, p(2).parse().unwrap(), p(3).parse().unwrap(), &p(4), p(5).parse().unwrap(), p(6).parse().unwrap(), &positions(&p(7))),
            "min" => demand_or_min(true, p(2).parse().unwrap(), p(3).parse().unwrap(), "one", p(4).parse().unwrap(), p(5).parse().unwrap(), &positions(&p(6))),
            "mem" => mem(&p(2), p(3).parse().unwrap(), p(4).parse().unwrap(), p(5).parse().unwrap(), p(6).parse().unwrap(), &positions(&p(7))),
            _ => panic!("{}", USAGE),
        };
        println!("{}", line);
    });
    child.unwrap().join().unwrap();
}

const USAGE: &str = "report92 demand N K DEMAND STICKY_ABOVE ROUND at:p,q,... | min N K STICKY_ABOVE ROUND at:... | mem ARM N K STICKY_ABOVE ROUND at:...";
