use adapton_rs::{
    force, set_mode,
    standing::region::{Node, Reader, Region},
    thunk, Mode, Symbol,
};
use incremental::{Incr, IncrState};
use std::{
    fmt,
    hash::{Hash, Hasher},
    hint::black_box,
    rc::Rc,
    time::Instant,
};

// Physical cutoff on persistent results, scalar cutoff at binding projections.
#[derive(Clone)]
struct Answer(Rc<Tree>);
impl PartialEq for Answer {
    fn eq(&self, b: &Self) -> bool {
        Rc::ptr_eq(&self.0, &b.0)
    }
}
impl Eq for Answer {}
impl Hash for Answer {
    fn hash<H: Hasher>(&self, h: &mut H) {
        Rc::as_ptr(&self.0).hash(h)
    }
}
impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:p}", Rc::as_ptr(&self.0))
    }
}
enum Tree {
    Leaf(Box<[i32]>),
    Pair(Answer, Answer),
}
impl Answer {
    fn count(&self, a: usize, b: usize, j: usize) -> usize {
        match self.0.as_ref() {
            Tree::Leaf(xs) => xs.iter().filter(|&&x| x < 0).count(),
            Tree::Pair(l, r) => {
                let m = (a + b) / 2;
                if j < m {
                    l.count(a, m, j)
                } else {
                    r.count(m, b, j)
                }
            }
        }
    }
    fn flatten(&self, out: &mut Vec<i32>) {
        match self.0.as_ref() {
            Tree::Leaf(xs) => out.extend_from_slice(xs),
            Tree::Pair(l, r) => {
                l.flatten(out);
                r.flatten(out)
            }
        }
    }
}

struct Case {
    code: Rc<Vec<u8>>,
    starts: Vec<usize>,
    edits: Vec<usize>,
    owner: Vec<usize>,
    width: usize,
}
impl Case {
    fn load(path: &str, width: usize) -> Self {
        let data = std::fs::read_to_string(path).unwrap();
        let mut lines = data.lines().map(|line| {
            line.split_whitespace()
                .map(|s| s.parse::<usize>().unwrap())
                .collect::<Vec<_>>()
        });
        let code = Rc::new(
            lines
                .next()
                .unwrap()
                .into_iter()
                .map(|v| u8::try_from(v).unwrap())
                .collect::<Vec<_>>(),
        );
        let mut starts = lines.next().unwrap();
        starts.push(code.len());
        let mut owner = vec![0; code.len()];
        for (i, w) in starts.windows(2).enumerate() {
            owner[w[0]..w[1]].fill(i);
        }
        let edits = lines.next().unwrap();
        assert_eq!(edits.len(), 64);
        Self {
            code,
            starts,
            edits,
            owner,
            width,
        }
    }
    fn verify(&self, answer: &Answer, omit: usize) {
        let mut out = Vec::with_capacity(self.code.len());
        answer.flatten(&mut out);
        assert_eq!(out.len(), self.code.len());
        let mut bindings = [0; 8];
        for (i, &op) in self.code.iter().enumerate() {
            let k = (op / 3) as usize;
            let expected = if i == omit {
                0
            } else {
                match op % 3 {
                    0 => bindings[k],
                    1 => {
                        bindings[k] = i as i32 + 1;
                        0
                    }
                    _ => {
                        bindings[k] = -1 - i as i32;
                        0
                    }
                }
            };
            assert_eq!(out[i], expected, "slot {i}, omitted {omit}");
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Checked {
    leaf: Answer,
    mask: u8,
    local: [i32; 8],
}
fn scan(code: &[u8], a: usize, old: &[i32], omit: usize) -> Checked {
    let mut local = [0; 8];
    let mut mask = 0;
    let mut out = vec![0; code.len()];
    for (j, &op) in code.iter().enumerate() {
        let i = a + j;
        if i == omit {
            continue;
        }
        let k = (op / 3) as usize;
        if op % 3 == 0 {
            if local[k] == 0 {
                local[k] = old[k];
            }
            out[j] = local[k];
        } else {
            mask |= 1 << k;
            let pos = i as i32 + 1;
            local[k] = if op % 3 == 1 { pos } else { -pos };
        }
    }
    Checked {
        leaf: Answer(Rc::new(Tree::Leaf(out.into_boxed_slice()))),
        mask,
        local,
    }
}

trait Val: Clone + PartialEq + fmt::Debug + 'static {}
impl<T: Clone + PartialEq + fmt::Debug + 'static> Val for T {}
trait Graph {
    type N<T: Val>: Clone;
    fn zero(&mut self) -> Self::N<i32>;
    fn all(&mut self, v: &[Self::N<i32>]) -> Self::N<Vec<i32>>;
    fn map<A: Val, B: Val>(&mut self, x: &Self::N<A>, f: impl Fn(&A) -> B + 'static) -> Self::N<B>;
    fn map2<A: Val, B: Val, C: Val>(
        &mut self,
        x: &Self::N<A>,
        y: &Self::N<B>,
        f: impl Fn(&A, &B) -> C + 'static,
    ) -> Self::N<C>;
}
impl Graph for Region {
    type N<T: Val> = Node<T>;
    fn zero(&mut self) -> Node<i32> {
        self.input(0).watch().clone()
    }
    fn all(&mut self, v: &[Node<i32>]) -> Node<Vec<i32>> {
        Region::all(self, v)
    }
    fn map<A: Val, B: Val>(&mut self, x: &Node<A>, f: impl Fn(&A) -> B + 'static) -> Node<B> {
        Region::map(self, x, f)
    }
    fn map2<A: Val, B: Val, C: Val>(
        &mut self,
        x: &Node<A>,
        y: &Node<B>,
        f: impl Fn(&A, &B) -> C + 'static,
    ) -> Node<C> {
        Region::map2(self, x, y, f)
    }
}
impl Graph for IncrState {
    type N<T: Val> = Incr<T>;
    fn zero(&mut self) -> Incr<i32> {
        self.constant(0)
    }
    fn all(&mut self, v: &[Incr<i32>]) -> Incr<Vec<i32>> {
        self.fold(v.to_vec(), Vec::new(), |mut a, b| {
            a.push(*b);
            a
        })
    }
    fn map<A: Val, B: Val>(&mut self, x: &Incr<A>, f: impl Fn(&A) -> B + 'static) -> Incr<B> {
        x.map(f)
    }
    fn map2<A: Val, B: Val, C: Val>(
        &mut self,
        x: &Incr<A>,
        y: &Incr<B>,
        f: impl Fn(&A, &B) -> C + 'static,
    ) -> Incr<C> {
        x.map2(y, f)
    }
}
fn join<G: Graph>(g: &mut G, x: &[G::N<Answer>]) -> G::N<Answer> {
    if x.len() == 1 {
        return x[0].clone();
    }
    let (l, r) = x.split_at(x.len() / 2);
    let a = join(g, l);
    let b = join(g, r);
    g.map2(&a, &b, |l, r| {
        Answer(Rc::new(Tree::Pair(l.clone(), r.clone())))
    })
}
fn graph<G: Graph>(g: &mut G, c: &Case, inputs: &[G::N<usize>]) -> G::N<Answer> {
    let mut env: Vec<_> = (0..c.width).map(|_| g.zero()).collect();
    let mut leaves = Vec::new();
    for (j, src) in inputs.iter().enumerate() {
        let code = c.code.clone();
        let (a, b) = (c.starts[j], c.starts[j + 1]);
        let checked = if c.width == 1 {
            g.map2(&env[0], src, move |v, o| {
                scan(&code[a..b], a, std::slice::from_ref(v), *o)
            })
        } else {
            let before = g.all(&env);
            g.map2(&before, src, move |v, o| scan(&code[a..b], a, v, *o))
        };
        if j + 1 < inputs.len() {
            for (k, prev) in env.iter_mut().enumerate() {
                *prev = g.map2(prev, &checked, move |v, x| {
                    if x.mask & (1 << k) != 0 {
                        x.local[k]
                    } else {
                        *v
                    }
                });
            }
        }
        leaves.push(g.map(&checked, |x| x.leaf.clone()));
    }
    join(g, &leaves)
}

const NONE: usize = usize::MAX;
fn run(c: &Case, period: usize, check: bool, standing: bool) {
    let n = c.starts.len() - 1;
    let mut times = [0u128; 3201];
    let mut sum = 0;
    let start = Instant::now();
    let mut step: Box<dyn FnMut(usize, usize, bool, bool) -> (Answer, Option<Answer>)> = if standing
    {
        let mut r = Region::new();
        let inputs: Vec<_> = (0..n).map(|_| r.input(NONE)).collect();
        let watches: Vec<_> = inputs.iter().map(|x| x.watch().clone()).collect();
        let root = graph(&mut r, c, &watches);
        let mut group = r.observe(&root, Symbol::text("clock"));
        let panel = thunk(Symbol::text("panel"), Reader::read, group.reader());
        Box::new(move |j, omit, edit, read| {
            if edit {
                group.set(&inputs[j], omit);
            }
            group.stabilize();
            (group.value(), read.then(|| force(&panel)))
        })
    } else {
        let mut s = IncrState::new_with_height(8192);
        let inputs: Vec<_> = (0..n).map(|_| s.var(NONE)).collect();
        let watches: Vec<_> = inputs.iter().map(|x| x.watch()).collect();
        let root = graph(&mut s, c, &watches).observe();
        Box::new(move |j, omit, edit, read| {
            if edit {
                inputs[j].set(omit);
            }
            s.stabilise();
            (root.value(), read.then(|| root.value()))
        })
    };
    for (i, t) in times.iter_mut().enumerate() {
        let line = c.edits[(i.saturating_sub(1) / 2) % 64];
        let j = c.owner[line];
        let omit = if i % 2 == 1 { line } else { NONE };
        let (answer, panel) = step(j, omit, i > 0, i % period == 0);
        black_box(&answer);
        if let Some(p) = panel {
            sum += p.count(0, n, j);
            if check {
                c.verify(&p, omit);
            }
        }
        *t = start.elapsed().as_nanos();
        if check {
            c.verify(&answer, omit);
        }
    }
    println!("{sum}");
    if !check {
        println!("{times:?}");
    }
}
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let c = Case::load(&a[1], a[2].parse().unwrap());
    set_mode(Mode::Timing);
    assert!(matches!(a[4].as_str(), "standing" | "peer"));
    run(
        &c,
        a[3].parse().unwrap(),
        a[5] == "check",
        a[4] == "standing",
    );
}
