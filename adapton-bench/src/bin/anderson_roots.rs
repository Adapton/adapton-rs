//! Should a forest browser walk to the root or maintain shortcuts?
//!
//! Exchange two subtrees at equal depths. The browser now needs the component
//! root of each selected vertex. On a long comb, many paths can share a jump.
//! Equal-depth swaps also preserve layers, so the driver can compose the parent
//! choices of successive layers into one map.
//!
//! Jumps use [memo] and [cell_at].
//! The layered version uses [thunks](adapton_rs::Thunk) over blocks of maps.
//! Walking links, rebuilding maps and updating a known path by hand provide
//! controls. Compare [contraction rounds](../anderson_rake/index.html) when
//! depths may change, or [ordered forests](../anderson_trees/index.html)
//! when a reader needs more than the root.
//!
//! [Workload guide](../adapton_bench/index.html)
use adapton_rs::*;
use std::{
    io::{self, Read},
    time::Instant,
};

fn rank(v: u32) -> u32 {
    let x = v.wrapping_add(9100).wrapping_mul(0x9e3779b1);
    (x ^ (x >> 16)).trailing_zeros()
}
fn jump((start, level, base): &(u32, u32, u32)) -> (u32, bool) {
    let mut v = *start;
    loop {
        if level == base {
            let p = get(&cell_at::<u32>(Symbol::nat(u64::from(v))));
            if p == v {
                return (v, true);
            }
            v = p;
        } else {
            let (p, done) = cluster(v, level - 1, *base);
            if done {
                return (p, true);
            }
            v = p;
        }
        if rank(v) >= *level {
            return (v, false);
        }
    }
}
fn cluster(v: u32, level: u32, base: u32) -> (u32, bool) {
    memo(
        Symbol::nat(((u64::from(level) + 1) << 32) + u64::from(v)),
        jump,
        (v, level, base),
    )
}
// A layer maps the eight spine IDs at depth d to their parents' IDs at d-1.
type Layer = [u8; 8];
const ID: Layer = [0, 1, 2, 3, 4, 5, 6, 7];
fn compose(upper: Layer, lower: Layer) -> Layer {
    lower.map(|i| upper[i as usize])
}
fn merge((upper, lower): &(Thunk<Layer>, Thunk<Layer>)) -> Layer {
    compose(force(upper), force(lower))
}
fn fold(layers: &[Layer]) -> Layer {
    layers.iter().copied().fold(ID, compose)
}
fn block(c: &Cell<Vec<Layer>>) -> Layer {
    fold(&get(c))
}
struct Comb {
    size: usize,
    width: usize,
    layers: Vec<Layer>,
    cells: Vec<Cell<Vec<Layer>>>,
    nodes: Vec<Thunk<Layer>>,
}
impl Comb {
    fn new(initial: &[u32], width: usize) -> Self {
        let (size, layers) = rake(initial);
        let cells: Vec<_> = layers
            .chunks(width)
            .enumerate()
            .map(|(i, l)| cell(Symbol::nat(i as u64), l.to_vec()))
            .collect();
        let n = cells.len();
        // Reverse heap order, slot i has index 2*n-1-i.
        let mut nodes: Vec<Thunk<Layer>> = Vec::new();
        for i in (1..2 * n).rev() {
            let name = Symbol::nat((n + i) as u64);
            let node = if i >= n {
                thunk(name, block, cells[i - n].clone())
            } else {
                let child = 2 * n - 1 - 2 * i;
                thunk(
                    name,
                    merge,
                    (nodes[child].clone(), nodes[child - 1].clone()),
                )
            };
            nodes.push(node);
        }
        Self {
            size,
            width,
            layers,
            cells,
            nodes,
        }
    }
    fn swap(&mut self, edits: &[(u32, u32, u32)]) {
        let d = change(&mut self.layers, self.size, edits);
        let b = d / self.width;
        put(
            &self.cells[b],
            self.layers[b * self.width..(b + 1) * self.width].to_vec(),
        );
    }
    fn root(&self, v: usize) -> u32 {
        root(&self.layers, self.size, self.width, v, |i| {
            force(&self.nodes[2 * self.cells.len() - 1 - i])
        })
    }
}
fn rake(initial: &[u32]) -> (usize, Vec<Layer>) {
    let size = initial.len() / 8;
    let mut layers = vec![ID; size / 2];
    for (i, &p) in initial.iter().enumerate() {
        let depth = i % size;
        if depth >= size / 2 {
            assert_eq!(p as usize, i - size / 2);
        } else {
            layers[depth][i / size] = (p as usize / size) as u8;
        }
    }
    (size, layers)
}
fn change(layers: &mut [Layer], size: usize, edits: &[(u32, u32, u32)]) -> usize {
    let d = edits[0].0 as usize % size;
    for &(v, _, p) in edits {
        assert_eq!(v as usize % size, d);
        assert_eq!(p as usize % size + 1, d);
        layers[d][v as usize / size] = (p as usize / size) as u8;
    }
    d
}
fn root(
    layers: &[Layer],
    size: usize,
    width: usize,
    v: usize,
    read: impl Fn(usize) -> Layer,
) -> u32 {
    let count = layers.len() / width;
    // A tooth has the same root as the spine vertex to which it was raked.
    let end = v % (size / 2) + 1;
    let mut lane = v / size;
    let blocks = end / width;
    for m in layers[blocks * width..end].iter().rev() {
        lane = m[lane] as usize;
    }
    let mut i = count + blocks;
    while i > 1 {
        if i % 2 == 1 {
            lane = read(i - 1)[lane] as usize;
        }
        i /= 2;
    }
    // The right boundary of the entire tree reaches the root at index 1.
    if blocks == count {
        lane = read(1)[lane] as usize;
    }
    (lane * size) as u32
}

struct Flat {
    size: usize,
    layers: Vec<Layer>,
    nodes: Vec<Layer>,
}
impl Flat {
    const WIDTH: usize = 64;
    fn new(initial: &[u32]) -> Self {
        let (size, layers) = rake(initial);
        let nodes = vec![ID; 2 * layers.len() / Self::WIDTH];
        Self {
            size,
            layers,
            nodes,
        }
    }
    fn refresh(&mut self, edits: &[(u32, u32, u32)], repair: bool) {
        let n = self.nodes.len() / 2;
        if !edits.is_empty() {
            let index = change(&mut self.layers, self.size, edits) / Self::WIDTH;
            if repair {
                let mut i = n + index;
                self.nodes[i] = fold(&self.layers[index * Self::WIDTH..(index + 1) * Self::WIDTH]);
                while i > 1 {
                    i /= 2;
                    self.nodes[i] = compose(self.nodes[2 * i], self.nodes[2 * i + 1]);
                }
                return;
            }
        }
        for (out, layers) in self.nodes[n..]
            .iter_mut()
            .zip(self.layers.chunks(Self::WIDTH))
        {
            *out = fold(layers);
        }
        for i in (1..n).rev() {
            self.nodes[i] = compose(self.nodes[2 * i], self.nodes[2 * i + 1]);
        }
    }
    fn root(&self, v: usize) -> u32 {
        root(&self.layers, self.size, Self::WIDTH, v, |i| self.nodes[i])
    }
}
fn main() {
    let base = std::env::args().nth(1).unwrap().parse::<u32>().unwrap();
    let mut s = String::new();
    io::stdin().read_to_string(&mut s).unwrap();
    let mut it = s.split_whitespace().map(|w| w.parse::<u32>().unwrap());
    let n = it.next().unwrap() as usize;
    let q = it.next().unwrap() as usize;
    let initial: Vec<_> = it.by_ref().take(n).collect();
    let queries: Vec<_> = it.by_ref().take(q).collect();
    let mut comb = None;
    let mut flat = None;
    let mut parents = Vec::new();
    for step in 0..=32 {
        let edits: Vec<_> = (0..if step == 0 { 0 } else { 2 })
            .map(|_| (it.next().unwrap(), it.next().unwrap(), it.next().unwrap()))
            .collect();
        let mut answers = Vec::with_capacity(q);
        let t = Instant::now();
        if base == 1 || base == 2 {
            let c = flat.get_or_insert_with(|| Flat::new(&initial));
            c.refresh(&edits, base == 2);
            for &v in &queries {
                answers.push(c.root(v as usize));
            }
        } else if base >= 16 {
            let c = comb.get_or_insert_with(|| Comb::new(&initial, base as usize));
            if step != 0 {
                c.swap(&edits);
            }
            for &v in &queries {
                answers.push(c.root(v as usize));
            }
        } else if base == 0 {
            if step == 0 {
                parents = initial.clone();
            }
            for &(v, _, p) in &edits {
                parents[v as usize] = p;
            }
            for &v in &queries {
                let mut x = v;
                while parents[x as usize] != x {
                    x = parents[x as usize];
                }
                answers.push(x);
            }
        } else {
            if step == 0 {
                for (v, &p) in initial.iter().enumerate() {
                    cell(Symbol::nat(v as u64), p);
                }
            }
            for &(v, _, p) in &edits {
                put(&cell_at(Symbol::nat(u64::from(v))), p);
            }
            for &v in &queries {
                answers.push(cluster(v, 33, base).0);
            }
        }
        let ns = t.elapsed().as_nanos();
        for a in answers {
            print!("{a} ");
        }
        println!("{ns}");
    }
}
