//! How much of a sequence must we revisit after changing one byte?
//!
//! In hash mode, the root returns a fingerprint of the whole byte sequence.
//! In spell mode, each fixed-size word competes for the smallest edit distance
//! to the target. An edit far from the best match can leave the minimum unchanged.
//! Vary the group size to trade fewer saved nodes for more work at a changed leaf.
//!
//! The graph keeps groups in [cells](adapton_rs::Cell) and joins their answers with
//! [thunks](adapton_rs::Thunk). Fresh scans the flat input. The driver implements
//! both reductions locally. [Blocks](../anderson_blocks/index.html) adds batches
//! and multiple observers to a similar tree.
//!
//! [Workload guide](../adapton_bench/index.html)
use adapton_rs::*;
use std::time::Instant;

const TARGET: &[u8; 16] = b"incrementalreuse";
const MASK: u64 = 0xffff_ffff;

fn distance(word: &[u8; 16]) -> u64 {
    let mut row = std::array::from_fn::<_, 17, _>(|i| i as u64);
    for (i, x) in word.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i as u64 + 1;
        for (j, y) in TARGET.iter().enumerate() {
            let old = row[j + 1];
            row[j + 1] = (diagonal + u64::from(x != y)).min(1 + old.min(row[j]));
            diagonal = old;
        }
    }
    row[16]
}

fn fingerprint(data: &[u8]) -> u64 {
    data.iter().fold(0, |h, &x| (257 * h + u64::from(x)) & MASK)
}

type Node = Thunk<u64>;
fn spell_leaf(c: &Cell<Vec<u8>>) -> u64 {
    get(c)
        .as_chunks::<16>()
        .0
        .iter()
        .map(distance)
        .min()
        .unwrap()
}

fn hash_leaf(c: &Cell<Vec<u8>>) -> u64 {
    fingerprint(&get(c))
}

// A zero multiplier selects minimum. Powers of 257 are always odd.
fn join((a, b, p): &(Node, Node, u64)) -> u64 {
    let x = force(a);
    let y = force(b);
    if *p == 0 {
        x.min(y)
    } else {
        (x * p + y) & MASK
    }
}

fn build(cells: &[Cell<Vec<u8>>], id: u64, spell: bool, width: usize) -> Node {
    let name = Symbol::nat(id);
    if cells.len() == 1 {
        return thunk(
            name,
            if spell { spell_leaf } else { hash_leaf },
            cells[0].clone(),
        );
    }
    let (a, b) = cells.split_at(cells.len() / 2);
    let p = if spell {
        0
    } else {
        257u32.wrapping_pow((width * b.len()) as u32) as u64
    };
    thunk(
        name,
        join,
        (
            build(a, 2 * id, spell, width),
            build(b, 2 * id + 1, spell, width),
            p,
        ),
    )
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let spell = args[1] == "spell";
    let n: usize = args[2].parse().unwrap();
    assert!(n.is_power_of_two() && n >= 16);
    let size = if spell { 16 } else { 256 };
    let group: usize = args.get(4).map_or(1, |s| s.parse().unwrap());
    assert!(group.is_power_of_two() && group <= n);
    let width = size * group;
    let mut data: Vec<u8> = (0..n * size)
        .map(|i| {
            let x = (i as u32).wrapping_mul(2654435761);
            b'a' + ((x >> 16) % 26) as u8
        })
        .collect();
    if spell {
        data[..16].copy_from_slice(TARGET);
    }
    set_mode(Mode::Timing);
    let mut graph = None;
    let mut samples = Vec::new();
    let edits = if n > 4096 { 16 } else { 128 };
    for step in 0..=edits {
        let start = Instant::now();
        let block = if spell && step % 4 == 0 {
            0
        } else {
            (step * 7919) % n
        };
        if step > 0 {
            let i = block * size + if spell && block == 0 { 0 } else { step % size };
            data[i] ^= 1;
        }
        let answer = if args[3] == "fresh" {
            if spell {
                data.as_chunks::<16>().0.iter().map(distance).min().unwrap()
            } else {
                fingerprint(&data)
            }
        } else {
            let (cells, root) = graph.get_or_insert_with(|| {
                let cells: Vec<_> = data
                    .chunks_exact(width)
                    .enumerate()
                    .map(|(i, s)| cell(Symbol::nat((2 * n + i) as u64), s.to_vec()))
                    .collect();
                let root = build(&cells, 1, spell, width);
                (cells, root)
            });
            if step > 0 {
                let chunk = block / group;
                put(
                    &cells[chunk],
                    data[chunk * width..(chunk + 1) * width].to_vec(),
                );
            }
            force(root)
        };
        samples.push((start.elapsed().as_nanos(), answer));
    }
    for (ns, answer) in samples {
        println!("{ns},{answer}");
    }
}
