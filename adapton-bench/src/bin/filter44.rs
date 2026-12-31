//! Report 044. Single-element and chunked mrope editor after Rainey and Hammer.
//! filter44 N edits seed fresh|m4|m7|m10|mrope|level|k4|k7|k10 timing|verify|counts filter|sum [direct|demanded|standing|region]
use adapton_rs::{
    cell, get,
    level_tree::{self, LevelTree, Tree},
    list, memo, put, reset_stats, set_mode, stats, Mode, Symbol, LEVEL_UNIT,
};
use std::{
    hash::{Hash, Hasher},
    rc::Rc,
    time::Instant,
};
#[path = "filter44/editor.rs"]
mod editor;
#[path = "filter44/observation.rs"]
mod observation;
#[path = "filter44/region.rs"]
mod region;
use editor::*;
type Chunk = Rc<Vec<(Symbol, i64)>>;
#[derive(Clone, Debug)]
struct Out(Option<Rc<Node>>);
#[derive(Debug)]
struct Node {
    leaves: usize,
    len: usize,
    depth: u32,
    body: Body,
}
#[derive(Debug)]
enum Body {
    Leaf(Vec<i64>),
    Pair(Out, Out),
}
// Immutable output identity. No deep traversal on an equality check.
impl PartialEq for Out {
    fn eq(&self, b: &Self) -> bool {
        match (&self.0, &b.0) {
            (Some(l), Some(r)) => Rc::ptr_eq(l, r),
            (None, None) => true,
            _ => false,
        }
    }
}
impl Eq for Out {}
impl Hash for Out {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.0.as_ref().map(Rc::as_ptr).hash(h)
    }
}
impl Out {
    fn len(&self) -> usize {
        self.0.as_ref().map_or(0, |n| n.len)
    }
    fn leaf(xs: Vec<i64>) -> Self {
        if xs.is_empty() {
            Self(None)
        } else {
            Self(Some(Rc::new(Node {
                leaves: 1,
                len: xs.len(),
                depth: 0,
                body: Body::Leaf(xs),
            })))
        }
    }
    fn split(&self, i: usize) -> (Self, Self) {
        let Body::Pair(a, b) = &self.0.as_ref().unwrap().body else {
            unreachable!()
        };
        let left = a.0.as_ref().unwrap().leaves;
        match i.cmp(&left) {
            std::cmp::Ordering::Equal => (a.clone(), b.clone()),
            std::cmp::Ordering::Less => {
                let (l, r) = a.split(i);
                (l, join(&r, b))
            }
            std::cmp::Ordering::Greater => {
                let (l, r) = b.split(i - left);
                (join(a, &l), r)
            }
        }
    }
    fn balance(self, factor: u32) -> Self {
        if let Some(n) = &self.0 {
            if n.depth > factor * n.leaves.next_power_of_two().ilog2() {
                let (l, r) = self.split(n.leaves / 2);
                return join(&l.balance(1), &r.balance(1));
            }
        }
        self
    }
    fn flatten(&self, x: &mut Vec<i64>) {
        if let Some(n) = &self.0 {
            match &n.body {
                Body::Leaf(v) => x.extend(v),
                Body::Pair(a, b) => {
                    a.flatten(x);
                    b.flatten(x)
                }
            }
        }
    }
}
fn join(a: &Out, b: &Out) -> Out {
    match (&a.0, &b.0) {
        (None, _) => b.clone(),
        (_, None) => a.clone(),
        (Some(l), Some(r)) => Out(Some(Rc::new(Node {
            leaves: l.leaves + r.leaves,
            len: l.len + r.len,
            depth: 1 + l.depth.max(r.depth),
            body: Body::Pair(a.clone(), b.clone()),
        }))),
    }
}
fn keep(_: &Symbol, x: &i64) -> Out {
    if *x > 20 {
        Out::leaf(vec![*x])
    } else {
        Out(None)
    }
}
fn filter(t: &Tree<i64>) -> Out {
    level_tree::reduce(t, &Out(None), keep, |_, a, b| join(a, b))
}
fn rope_filter(t: &Tree<i64>) -> Out {
    level_tree::reduce(t, &Out(None), keep, |_, a, b| join(a, b).balance(2))
}
fn blocked(t: &Tree<Chunk>) -> Out {
    level_tree::reduce(
        t,
        &Out(None),
        |_, xs| Out::leaf(xs.iter().map(|v| v.1).filter(|x| *x > 20).collect()),
        |_, a, b| join(a, b),
    )
}
fn rope_blocked(t: &Tree<Chunk>) -> Out {
    level_tree::reduce(
        t,
        &Out(None),
        |_, xs| Out::leaf(xs.iter().map(|v| v.1).filter(|x| *x > 20).collect()),
        |_, a, b| join(a, b).balance(2),
    )
}
// A chunk occupies exactly one structural leaf, irrespective of its width.
fn prepend_chunk(
    ed: &mut Editor,
    t: Rope<Chunk>,
    id: Symbol,
    k: u64,
    changed: &mut Option<Chunk>,
) -> Rope<Chunk> {
    let mut leaf = &t;
    while let Some(pair) = leaf.kids.as_deref() {
        leaf = &pair.0;
    }
    let LevelTree::Element { symbol, element } = get(&leaf.tree) else {
        unreachable!()
    };
    let mut first = vec![(id, 99999)];
    if element[0].0.whole_level() >= k {
        let x = ed.build(&[Rc::new(first)]);
        ed.prepend(&t, x)
    } else {
        first.extend_from_slice(&element);
        let xs = Rc::new(first);
        *changed = Some(xs.clone());
        put(
            &leaf.tree,
            LevelTree::Element {
                symbol,
                element: xs,
            },
        );
        t
    }
}
fn sum(t: &Tree<Chunk>) -> i64 {
    level_tree::reduce(t, &0, |_, xs| xs.iter().map(|v| v.1).sum(), |_, a, b| a + b)
}
fn main() {
    // The lower word is the permanent creation index. Zero replays the original.
    let prefix = std::env::var("SYMBOL44").map_or(0, |x| x.parse::<u32>().unwrap()) as u64;
    let name = |index: usize| Symbol::nat((prefix << 32) | u32::try_from(index).unwrap() as u64);
    let args: Vec<_> = std::env::args().collect();
    let n: usize = args[1].parse().unwrap();
    let edits: usize = args[2].parse().unwrap();
    let mut seed: u64 = args[3].parse().unwrap();
    let mode = args[4].as_str();
    let api = args.get(7).map_or("direct", String::as_str);
    assert!(matches!(api, "direct" | "demanded" | "standing" | "region"));
    assert!(api == "direct" || matches!(mode, "m4" | "m7" | "m10" | "k4" | "k7" | "k10"));
    let mut region = region::Client::default();
    let mut cuts = Vec::with_capacity(edits);
    let mut sums = None;
    let mut filters = None;
    let verify = args[5] == "verify";
    let counts = args[5] == "counts";
    let reduce = args[6] == "sum";
    set_mode(if counts {
        Mode::Performance
    } else {
        Mode::Timing
    });
    let xs: Vec<i64> = (0..n)
        .map(|_| {
            seed = (seed * 1664525 + 1013904223) & 0xffffffff;
            (seed % 1000) as i64
        })
        .collect();
    let init: i64 = if reduce {
        xs.iter().sum()
    } else {
        xs.iter().filter(|x| **x > 20).count() as i64
    };
    let mut ed = Editor(0);
    let mut rope: Option<Rope> = None;
    let mut head = None;
    let mut chunk_rope = None;
    let mut blocks = None;
    let mut flat = Vec::new();
    let mut rows = vec![];
    let mut out = Out(None);
    let mut fresh = Vec::new();
    let k = mode.strip_prefix('k').map(|x| x.parse::<u64>().unwrap());
    for i in 0..=edits {
        if counts {
            reset_stats()
        }
        let start = Instant::now();
        let items = || xs.iter().enumerate().map(|(j, x)| (name(j + 1), *x));
        let id = || name(n + i);
        let mut changed = None;
        let value = match mode {
            "fresh" => {
                if i == 0 {
                    flat = xs.clone()
                } else {
                    flat.insert(0, 99999)
                }
                if reduce {
                    std::hint::black_box(&flat).iter().sum()
                } else {
                    fresh = flat.iter().copied().filter(|x| *x > 20).collect();
                    std::hint::black_box(&fresh).len() as i64
                }
            }
            "m4" | "m7" | "m10" => {
                let k = mode[1..].parse().unwrap();
                let t = if i == 0 {
                    let leaves: Vec<_> = level_tree::chunk_input(&items().collect::<Vec<_>>(), k)
                        .into_iter()
                        .map(|(_, chunk)| chunk)
                        .collect();
                    ed.build(&leaves)
                } else {
                    prepend_chunk(&mut ed, chunk_rope.take().unwrap(), id(), k, &mut changed)
                };
                let root = t.tree.clone();
                chunk_rope = Some(t);
                if api == "region" {
                    if i > 0 && changed.is_none() {
                        cuts.push(i);
                    }
                    region.demand(&root, changed, mode.starts_with('m'), reduce, &mut out)
                } else if reduce {
                    observation::read(&mut sums, api, root, sum, observation::sum_root, "sum")
                } else {
                    out = observation::read(
                        &mut filters,
                        api,
                        root,
                        rope_blocked,
                        observation::rope_root,
                        "filter",
                    );
                    out.len() as i64
                }
            }
            "mrope" => {
                let t = if i == 0 {
                    ed.build(&xs)
                } else {
                    let x = ed.build(&[99999]);
                    ed.prepend(rope.as_ref().unwrap(), x)
                };
                let root = t.tree.clone();
                rope = Some(t);
                out = memo(Symbol::text("filter"), rope_filter, root);
                out.len() as i64
            }
            "level" => {
                if i == 0 {
                    head = Some(cell(Symbol::text("head"), list::from_iter(items())))
                }
                let h = head.as_ref().unwrap();
                if i > 0 {
                    list::insert(&list::cursor(h.clone()), id(), 99999)
                }
                let root = level_tree::from_list(&get(h)).unwrap();
                out = memo(Symbol::text("filter"), filter, root);
                out.len() as i64
            }
            _ => {
                let k = k.unwrap();
                if i == 0 {
                    let chunks = level_tree::chunk_input(&items().collect::<Vec<_>>(), k);
                    blocks = Some(cell(Symbol::text("blocks"), list::from_iter(chunks)))
                }
                let h = blocks.as_ref().unwrap();
                if i > 0 {
                    let old = get(h).unwrap();
                    let mut first = vec![(id(), 99999)];
                    let cursor = list::cursor(h.clone());
                    if old.symbol.level() < k * LEVEL_UNIT {
                        first.extend_from_slice(&old.element);
                        list::remove(&cursor);
                    }
                    let xs = Rc::new(first);
                    if xs.len() > 1 {
                        changed = Some(xs.clone());
                    }
                    list::insert(&cursor, id(), xs);
                }
                let root = level_tree::from_list(&get(h)).unwrap();
                if api == "region" {
                    if i > 0 && changed.is_none() {
                        cuts.push(i);
                    }
                    region.demand(&root, changed, mode.starts_with('m'), reduce, &mut out)
                } else if reduce {
                    observation::read(&mut sums, api, root, sum, observation::sum_root, "sum")
                } else {
                    out = observation::read(
                        &mut filters,
                        api,
                        root,
                        blocked,
                        observation::level_root,
                        "filter",
                    );
                    out.len() as i64
                }
            }
        };
        let ns = start.elapsed().as_nanos();
        assert_eq!(value, init + i as i64 * if reduce { 99999 } else { 1 });
        if verify && !reduce {
            let mut got = Vec::new();
            if mode == "fresh" {
                got.clone_from(&fresh)
            } else {
                out.flatten(&mut got)
            }
            assert!(got
                .into_iter()
                .eq(std::iter::repeat_n(99999, i).chain(xs.iter().copied().filter(|x| *x > 20))))
        }
        let st = stats();
        rows.push((i, ns, value, st.misses + st.reevaluations, st.edge_signals));
    }
    if api == "region" {
        eprintln!("{cuts:?}");
    }
    for (i, t, v, b, e) in rows {
        println!("{i},{t},{v},{b},{e}")
    }
}
