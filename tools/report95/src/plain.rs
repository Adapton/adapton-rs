//! The baselines with no incremental system, as Hazel reports 92 and 94 measure them: the array plain sort (a
//! top-down merge sort over a vector, the whole output), the tree plain sort (the chunked sort's algorithm, eagerly,
//! over values alone), and the lazy plain sort (the chunked sort's algorithm with call-by-need cells, stopped where the
//! demanded tree stops). Copied from adapton-rs's `src/bin/report92.rs`.
use std::cell::RefCell;
use std::rc::Rc;

use adapton_rs::level_tree::{Demand, InChunk};
use adapton_rs::{Symbol, LEVEL_UNIT};
use adapton_rs::level_tree as lt;

pub fn merge_into(l: &[u64], r: &[u64]) -> Vec<u64> {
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
pub fn plain_sort(a: &[u64]) -> Vec<u64> {
    if a.len() <= 1 {
        return a.to_vec();
    }
    let (l, r) = a.split_at(a.len() / 2);
    merge_into(&plain_sort(l), &plain_sort(r))
}
pub fn plain_tree_sort(cs: &[(Symbol, InChunk<u64>)]) -> Vec<u64> {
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
pub fn lazy_prefix(cs: &[(Symbol, InChunk<u64>)], k: u64, d: Demand, total: u64) -> Vec<u64> {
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
