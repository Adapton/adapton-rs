//! Fixed comb with unit spine links. See docs/anderson/suite/CHUNKS.md.
use adapton_rs::*;
use std::{
    io::{self, Read},
    time::Instant,
};

type Vertex = (i64, i64); // spine and pendant weights
type Node = Thunk<i64>;

// All spine links are present. Composing x -> weight + x reduces to addition.
fn scan(vertices: &[Vertex]) -> i64 {
    vertices.iter().map(|(a, b)| a + b).sum()
}
fn rake(c: &Cell<Vec<Vertex>>) -> i64 {
    scan(&get(c))
}
fn compress((a, b): &(Node, Node)) -> i64 {
    force(a) + force(b)
}
fn tree(cells: &[Cell<Vec<Vertex>>], id: u64) -> Node {
    let name = Symbol::nat(id);
    if cells.len() == 1 {
        return thunk(name, rake, cells[0].clone());
    }
    let (left, right) = cells.split_at(cells.len() / 2);
    thunk(
        name,
        compress,
        (tree(left, id * 2), tree(right, id * 2 + 1)),
    )
}

fn main() {
    let width: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let mut tokens = input
        .split_ascii_whitespace()
        .map(|v| v.parse::<usize>().unwrap());
    let mut next = || tokens.next().unwrap();
    let n = next();
    assert!(n.is_power_of_two() && (width == 0 || (width.is_power_of_two() && width <= n)));
    let chunk_width = std::num::NonZeroUsize::new(width);
    let mut vertices = vec![(1, 1); n];
    let trace: Vec<Vec<_>> = (0..next())
        .map(|_| (0..next()).map(|_| (next(), next() as i64)).collect())
        .collect();
    set_mode(Mode::Timing);
    let mut graph = None;
    let mut samples = Vec::new();
    for batch in trace {
        let start = Instant::now();
        for &(i, v) in &batch {
            vertices[i].1 = v;
        }
        let answer = if let Some(divisor) = chunk_width {
            let (cells, root) = graph.get_or_insert_with(|| {
                let cells: Vec<_> = vertices
                    .chunks_exact(width)
                    .enumerate()
                    .map(|(i, chunk)| cell(Symbol::nat((2 * n + i) as u64), chunk.to_vec()))
                    .collect();
                let root = tree(&cells, 1);
                (cells, root)
            });
            // Inputs arrive sorted. Commit each touched chunk exactly once.
            let mut previous = None;
            for &(i, _) in &batch {
                let j = i / divisor;
                if previous != Some(j) {
                    put(&cells[j], vertices[j * width..(j + 1) * width].to_vec());
                    previous = Some(j);
                }
            }
            force(root)
        } else {
            scan(&vertices)
        };
        samples.push((start.elapsed().as_nanos(), answer));
    }
    for (ns, answer) in samples {
        println!("{ns},{answer}");
    }
}
