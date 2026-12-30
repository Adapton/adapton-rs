//! How much of a tree contraction survives an unequal-depth swap?
//!
//! A round removes leaves and shortens selected paths. Fixed coin masks let
//! the same choice recur after an edit whenever its neighborhood survives.
//! A root query follows the parents recorded when vertices leave the contraction.
//! The audit can also inspect removal rounds and parents for unqueried vertices.
//!
//! [Named cells](adapton_rs::cell_at) store the initial neighborhood. The
//! driver calls [memo] with a vertex and round identity.
//! An edit can change which neighbors the next round reads. A full rebuild
//! and a parent walk answer different baseline questions. Compare the
//! [equal-depth version](../anderson_roots/index.html) for a restricted edit
//! that preserves the layers of a comb.
//!
//! [Workload guide](../adapton_bench/index.html)
use adapton_rs::*;
use std::{
    io::{self, Read},
    sync::OnceLock,
    time::Instant,
};
// Separate work-only build. No counter access in the timing binary.
const COUNT: bool = option_env!("ADAPTON_COUNT_ROUNDS").is_some();
thread_local! { static WORK: std::cell::Cell<usize> = const {std::cell::Cell::new(0)}; }
const NIL: usize = usize::MAX;
static COINS: OnceLock<Vec<usize>> = OnceLock::new();

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
struct Node {
    parent: usize,
    children: [usize; 2],
}
impl Node {
    fn add(&mut self, v: usize) {
        *self.children.iter_mut().find(|x| **x == NIL).unwrap() = v;
    }
    fn leaf(self) -> bool {
        self.children == [NIL; 2]
    }
    fn only(self) -> Option<usize> {
        match self.children {
            [NIL, NIL] => None,
            [v, NIL] | [NIL, v] => Some(v),
            _ => None,
        }
    }
}

// A compressed vertex must be unary, have a nonleaf child, and win
// against its parent. Adjacent vertices cannot both compress.
fn compress(v: usize, node: Node, mask: usize, read: &impl Fn(usize) -> Node) -> Option<usize> {
    let child = node.only()?;
    if v != node.parent
        && (mask & v).count_ones().is_multiple_of(2)
        && (mask & node.parent).count_ones() % 2 == 1
        && !read(child).leaf()
    {
        Some(child)
    } else {
        None
    }
}
fn advance(v: usize, mut node: Node, mask: usize, read: impl Fn(usize) -> Node) -> Option<Node> {
    if COUNT {
        WORK.with(|w| w.set(w.get() + 1));
    }
    if node.leaf() || compress(v, node, mask, &read).is_some() {
        return None;
    }
    let p = node.parent;
    if p != v {
        let up = read(p);
        if compress(p, up, mask, &read).is_some() {
            node.parent = up.parent;
        }
    }
    for child in &mut node.children {
        if *child == NIL {
            continue;
        }
        let lower = read(*child);
        if lower.leaf() {
            *child = NIL;
        } else if let Some(grandchild) = compress(*child, lower, mask, &read) {
            *child = grandchild;
        }
    }
    Some(node)
}
fn state(v: usize, r: usize) -> Option<Node> {
    if r == 0 {
        return Some(get(&cell_at(Symbol::nat(v as u64))));
    }
    memo(Symbol::nat(((r as u64) << 32) + v as u64), round, (v, r))
}
fn round(&(v, r): &(usize, usize)) -> Option<Node> {
    let prev = state(v, r - 1)?;
    advance(v, prev, COINS.get().unwrap()[r - 1], |u| {
        state(u, r - 1).unwrap()
    })
}
fn death(v: &usize) -> (usize, usize) {
    let mut node = state(*v, 0).unwrap();
    for r in 0..COINS.get().unwrap().len() {
        match state(*v, r + 1) {
            Some(next) => node = next,
            None => return (r, node.parent),
        }
    }
    panic!("round budget exhausted")
}
fn terminal(v: usize) -> (usize, usize) {
    memo(Symbol::nat((1 << 60) + v as u64), death, v)
}
fn rebuild(input: &[Node]) -> Vec<(usize, usize)> {
    let mut current = input.to_vec();
    let mut next = current.clone();
    let mut live: Vec<_> = (0..input.len()).collect();
    let mut out = vec![(NIL, NIL); input.len()];
    for (r, &mask) in COINS.get().unwrap().iter().enumerate() {
        live.retain(|&v| {
            if let Some(new) = advance(v, current[v], mask, |u| current[u]) {
                next[v] = new;
                true
            } else {
                out[v] = (r, current[v].parent);
                false
            }
        });
        if live.is_empty() {
            return out;
        }
        std::mem::swap(&mut current, &mut next);
    }
    panic!("round budget exhausted")
}
fn main() {
    let mode = std::env::args().nth(1).unwrap();
    let opt = std::env::args().nth(2);
    let audit = opt.as_deref() == Some("audit");
    let steps = if opt.as_deref() == Some("long") {
        256
    } else {
        32
    };
    let mut s = String::new();
    io::stdin().read_to_string(&mut s).unwrap();
    let mut it = s.split_whitespace().map(|v| v.parse::<usize>().unwrap());
    let n = it.next().unwrap();
    let q = it.next().unwrap();
    let initial: Vec<_> = it.by_ref().take(n).collect();
    let queries: Vec<_> = it.by_ref().take(q).collect();
    COINS
        .set(it.by_ref().take(4 * n.ilog2() as usize + 16).collect())
        .unwrap();
    let mut nodes = Vec::new();
    for step in 0..=steps {
        let edits: Vec<_> = (0..if step == 0 { 0 } else { 2 })
            .map(|_| (it.next().unwrap(), it.next().unwrap(), it.next().unwrap()))
            .collect();
        let mut answers = Vec::with_capacity(q);
        let t = Instant::now();
        if step == 0 {
            nodes = initial
                .iter()
                .map(|&parent| Node {
                    parent,
                    children: [NIL; 2],
                })
                .collect();
            for (v, &p) in initial.iter().enumerate() {
                if p != v {
                    nodes[p].add(v);
                }
            }
            if mode == "dd" {
                for (v, &node) in nodes.iter().enumerate() {
                    cell(Symbol::nat(v as u64), node);
                }
            }
        } else {
            for &(v, p, _) in &edits {
                assert_eq!(nodes[v].parent, p);
                *nodes[p].children.iter_mut().find(|c| **c == v).unwrap() = NIL;
            }
            for &(v, _, p) in &edits {
                nodes[v].parent = p;
                nodes[p].add(v);
            }
            if mode == "dd" {
                for &(v, p, _) in &edits {
                    for u in [v, p] {
                        put(&cell_at(Symbol::nat(u as u64)), nodes[u]);
                    }
                }
            }
        }
        let flat = if mode == "rebuild" {
            rebuild(&nodes)
        } else {
            Vec::new()
        };
        let exit = |v| if mode == "dd" { terminal(v) } else { flat[v] };
        for &start in &queries {
            let mut v = start;
            loop {
                let p = if mode == "walk" {
                    nodes[v].parent
                } else {
                    exit(v).1
                };
                if p == v {
                    break;
                }
                v = p;
            }
            answers.push(v);
        }
        let ns = t.elapsed().as_nanos();
        for v in answers {
            print!("{v} ");
        }
        if audit {
            for v in 0..n {
                let (r, p) = exit(v);
                print!("{r} {p} ");
            }
        }
        if COUNT {
            println!("{}", WORK.with(|w| w.replace(0)));
        } else {
            println!("{ns}");
        }
    }
}
