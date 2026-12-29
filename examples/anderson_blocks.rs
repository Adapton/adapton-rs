//! Chunked sequence and shading kernels. See docs/anderson/blocks.
use adapton_rs::*;
use std::{
    io::{self, Read},
    time::Instant,
};
type Answer = (u64, u64);
type Node = Thunk<Answer>;
const MASK: u64 = (1 << 30) - 1;

fn reduce(data: &[u8], kind: u8, control: impl FnOnce() -> u64) -> Answer {
    let mut sum = 0;
    let mut power = 1;
    if kind < 2 {
        let limit = if kind == 0 { 255 } else { 125 };
        for &v in data {
            if v < limit {
                sum = (sum * 257 + u64::from(v)) & MASK;
                power = (power * 257) & MASK;
            }
        }
    } else {
        // Each nonzero pixel encodes a primary and a reflected material.
        let mut colors = [17, 61, 111, 0];
        let light = if kind == 3 {
            control()
        } else {
            if data
                .iter()
                .any(|&x| x != 0 && ((x - 1) / 4 == 2 || (x - 1) % 4 == 2))
            {
                colors[2] = control();
            }
            2
        };
        for &v in data {
            if v != 0 {
                let i = usize::from(v - 1);
                sum += light * (3 * colors[i / 4] + colors[i % 4]);
            }
        }
    }
    (sum, power)
}
fn leaf((c, k, x): &(Cell<Vec<u8>>, u8, Cell<u64>)) -> Answer {
    reduce(&get(c), *k, || get(x))
}
fn join((l, r, k): &(Node, Node, u8)) -> Answer {
    let (a, p) = force(l);
    let (b, q) = force(r);
    if *k < 2 {
        ((a * q + b) & MASK, (p * q) & MASK)
    } else {
        (a + b, 1)
    }
}
fn build(cs: &[Cell<Vec<u8>>], k: u8, x: &Cell<u64>, id: u64) -> Node {
    let name = Symbol::nat(id);
    if cs.len() == 1 {
        return thunk(name, leaf, (cs[0].clone(), k, x.clone()));
    }
    let (l, r) = cs.split_at(cs.len() / 2);
    thunk(
        name,
        join,
        (build(l, k, x, 2 * id), build(r, k, x, 2 * id + 1), k),
    )
}
fn main() {
    let args: Vec<usize> = std::env::args()
        .skip(1)
        .map(|s| s.parse().unwrap())
        .collect();
    let k = args[0] as u8;
    let width = std::num::NonZeroUsize::new(args[1]);
    let mut x = if k == 2 { 111 } else { 2 };
    let mut data = Vec::new();
    io::stdin().read_to_end(&mut data).unwrap();
    set_mode(Mode::Timing);
    let mut state = None;
    let mut samples = vec![];
    for (step, e) in args[2..].as_chunks::<2>().0.iter().enumerate() {
        let t = Instant::now();
        let answer = if let Some(w) = width {
            let (cs, control, root) = state.get_or_insert_with(|| {
                let control = cell(Symbol::nat(0), x);
                let cs: Vec<_> = data
                    .chunks(w.get())
                    .enumerate()
                    .map(|(i, b)| cell(Symbol::nat((data.len() + 1 + i) as u64), b.to_vec()))
                    .collect();
                let root = build(&cs, k, &control, 1);
                (cs, control, root)
            });
            if step > 0 {
                if k < 2 {
                    let c = &cs[e[0] / w];
                    let mut b = get(c);
                    b[e[0] % w] = e[1] as u8;
                    put(c, b)
                } else {
                    put(control, e[1] as u64)
                }
            }
            force(root)
        } else {
            if step > 0 {
                if k < 2 {
                    data[e[0]] = e[1] as u8
                } else {
                    x = e[1] as u64
                }
            }
            reduce(&data, k, || x)
        };
        samples.push((t.elapsed().as_nanos(), answer.0));
    }
    for (ns, a) in samples {
        println!("{ns},{a}");
    }
}
