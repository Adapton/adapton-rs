//! Report 044. Nonempty, front-insert-only mrope client, after Rainey and
//! Hammer (matthewhammer/ceal cc67ef1, src/apps/common/mrope.c).
//! Both shapes use the library's binary sum. Mrope metadata is editor-only.
//! Run with N edits seed mrope|level|fresh [counts].
use adapton_rs::{
    cell, get,
    level_tree::{self, LevelTree, Tree},
    list, memo, put, reset_stats, set_mode, stats, Mode, Symbol,
};
use std::{rc::Rc, time::Instant};

#[derive(Clone)]
struct Rope {
    tree: Tree<i64>,
    len: usize,
    depth: u32,
    kids: Option<Rc<(Rope, Rope)>>,
    id: Symbol,
}
struct Editor(u64);
impl Editor {
    fn key(&mut self) -> Symbol {
        self.0 += 1;
        Symbol::nat(self.0)
    }
    fn build(&mut self, xs: &[i64]) -> Rope {
        if let [v] = xs {
            let id = self.key();
            return Rope {
                tree: cell(
                    id.clone(),
                    LevelTree::Element {
                        symbol: id.clone(),
                        element: *v,
                    },
                ),
                len: 1,
                depth: 0,
                kids: None,
                id,
            };
        }
        let (l, r) = xs.split_at(xs.len() / 2);
        let a = self.build(l);
        let b = self.build(r);
        self.cat(a, b, None)
    }
    fn cat(&mut self, l: Rope, r: Rope, old: Option<&Rope>) -> Rope {
        let id = old.map_or_else(|| self.key(), |t| t.id.clone());
        let node = LevelTree::Binary {
            symbol: id.clone(),
            level: 0,
            left: l.tree.clone(),
            right: r.tree.clone(),
        };
        let tree = if let Some(t) = old {
            put(&t.tree, node);
            t.tree.clone()
        } else {
            cell(id.clone(), node)
        };
        Rope {
            tree,
            len: l.len + r.len,
            depth: 1 + l.depth.max(r.depth),
            kids: Some(Rc::new((l, r))),
            id,
        }
    }
    fn split(&mut self, t: &Rope, n: usize) -> (Rope, Rope) {
        let (a, b) = t.kids.as_deref().unwrap();
        match n.cmp(&a.len) {
            std::cmp::Ordering::Equal => (a.clone(), b.clone()),
            std::cmp::Ordering::Less => {
                let (l, r) = self.split(a, n);
                (l, self.cat(r, b.clone(), None))
            }
            std::cmp::Ordering::Greater => {
                let (l, r) = self.split(b, n - a.len);
                (self.cat(a.clone(), l, None), r)
            }
        }
    }
    fn balance(&mut self, t: Rope) -> Rope {
        if t.depth <= t.len.next_power_of_two().ilog2() {
            return t;
        }
        let (a, b) = self.split(&t, t.len / 2);
        let l = self.balance(a);
        let r = self.balance(b);
        self.cat(l, r, None)
    }
    fn prepend(&mut self, t: &Rope, x: Rope) -> Rope {
        if let Some((a, b)) = t.kids.as_deref() {
            let l = self.prepend(a, x);
            let u = self.cat(l, b.clone(), Some(t));
            if u.depth > 2 * u.len.next_power_of_two().ilog2() {
                self.balance(u)
            } else {
                u
            }
        } else {
            self.cat(x, t.clone(), None)
        }
    }
}
fn sum(t: &Tree<i64>) -> i64 {
    level_tree::reduce(t, &0, |_, v| *v, |_, a, b| a + b)
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let n: usize = args[1].parse().unwrap();
    let edits: usize = args[2].parse().unwrap();
    let mut s: u64 = args[3].parse().unwrap();
    let mode = args[4].as_str();
    let counts = args.len() > 5;
    set_mode(if counts {
        Mode::Performance
    } else {
        Mode::Timing
    });
    let xs: Vec<i64> = (0..n)
        .map(|_| {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223) & 0xffffffff;
            (s % 1000) as i64
        })
        .collect();
    let initial = xs.iter().sum::<i64>();
    let mut ed = Editor(0);
    let mut rope: Option<Rope> = None;
    let mut head = None;
    let mut flat = Vec::new();
    let mut rows = vec![];
    for i in 0..=edits {
        if counts {
            reset_stats()
        }
        let start = Instant::now();
        let value = match mode {
            "fresh" => {
                if i == 0 {
                    flat = xs.clone()
                } else {
                    flat.insert(0, 99999)
                }
                std::hint::black_box(&flat).iter().sum()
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
                memo(Symbol::text("sum"), sum, root)
            }
            "level" => {
                if i == 0 {
                    head = Some(cell(
                        Symbol::text("head"),
                        list::from_iter(
                            xs.iter()
                                .enumerate()
                                .map(|(j, x)| (Symbol::nat(j as u64 + 1), *x)),
                        ),
                    ))
                }
                let h = head.as_ref().unwrap();
                if i > 0 {
                    list::insert(&list::cursor(h.clone()), Symbol::nat((n + i) as u64), 99999)
                }
                let root = level_tree::from_list(&get(h)).unwrap();
                memo(Symbol::text("sum"), sum, root)
            }
            _ => panic!("unknown client"),
        };
        let ns = start.elapsed().as_nanos();
        assert_eq!(value, initial + 99999 * i as i64);
        let st = stats();
        rows.push((i, ns, value, st.misses + st.reevaluations, st.edge_signals));
    }
    for (i, ns, v, b, e) in rows {
        println!("{i},{ns},{v},{b},{e}")
    }
}
