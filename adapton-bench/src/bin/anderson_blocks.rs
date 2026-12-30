//! How often should an editor publish changed bytes and refresh its answers?
//!
//! List and Filter reduce surviving bytes to an ordered fingerprint. Shading
//! combines pixel contributions. A material change can leave most pixel blocks
//! alone, while every block reads the same light. The batch modes vary write
//! locality and which results the reader requests, from a shared preview to
//! a window over independent documents.
//!
//! Demanded uses [cells](adapton_rs::Cell) and [thunks](adapton_rs::Thunk).
//! A [Group](adapton_rs::standing::Group) keeps ordinary observations registered.
//! A [Region] fixes the graph in advance.
//! [ByteBlocks](adapton_rs::standing::region::ByteBlocks) validates an ordered
//! batch and publishes one snapshot per touched block. Trace mode records the
//! publication and stabilization events. Fresh scans the requested bytes.
//!
//! Compare the [gate interpreter](../anderson_suite/index.html) for finer
//! dependencies and [single edits](../anderson/index.html) for a simpler client.
//!
//! [Workload guide](../adapton_bench/index.html)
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
    if std::env::args().nth(1).as_deref() == Some("--batch") {
        return batches();
    }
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

use standing::region::{self, Region};
fn fixed_tree<N>(
    r: &mut Region,
    cells: &[N],
    k: u8,
    watch: fn(&N) -> &region::Node<Vec<u8>>,
) -> region::Node<Answer> {
    if cells.len() == 1 {
        return r.map(watch(&cells[0]), move |b| reduce(b, k, || unreachable!()));
    }
    let (l, h) = cells.split_at(cells.len() / 2);
    let a = fixed_tree(r, l, k, watch);
    let b = fixed_tree(r, h, k, watch);
    r.map2(&a, &b, |(x, p), (y, q)| {
        ((x * q + y) & MASK, (p * q) & MASK)
    })
}

#[path = "anderson_blocks/demand.rs"]
mod demand;

// The editor owns the flat input. Each publication copies a complete block.
fn batches() {
    let mut args = std::env::args().skip(2);
    let mode = args.next().unwrap();
    let numbers: Vec<usize> = args.map(|s| s.parse().unwrap()).collect();
    let (k, w, size) = (numbers[0] as u8, numbers[1], numbers[2]);
    let edits = numbers[3..].as_chunks::<2>().0;
    let mut data = Vec::new();
    io::stdin().read_to_end(&mut data).unwrap();
    // Long sessions exceed argv limits. The initial bytes precede packed
    // little-endian words (24-bit position, low byte value). Decode untimed.
    if let Some(policy) = mode.strip_prefix("session-") {
        let n = numbers[3];
        assert!(n > 0 && n <= 1 << 24 && n.is_multiple_of(w) && size > 0 && k == 0);
        let (words, tail) = data[n..].as_chunks::<4>();
        assert!(tail.is_empty() && words.len().is_multiple_of(size));
        let edits: Vec<_> = words
            .iter()
            .map(|&word| {
                let e = u32::from_le_bytes(word) as usize;
                assert!(e >> 8 < n);
                [e >> 8, e & 255]
            })
            .collect();
        data.truncate(n);
        return replay(policy, k, w, size, &edits, data);
    }
    if let Some(policy) = mode.strip_prefix("select-") {
        if let Some(name) = policy.strip_prefix("count-") {
            return demand::selective::<true>(name, k, w, size, edits, data);
        }
        return demand::selective::<false>(policy, k, w, size, edits, data);
    }
    if let Some(policy) = mode.strip_prefix("demand-") {
        if let Some(name) = policy.strip_prefix("count-") {
            return demand::run::<true>(name, k, w, size, edits, data);
        }
        return demand::run::<false>(policy, k, w, size, edits, data);
    }
    assert!(k < 2 && data.len().is_multiple_of(w) && edits.len().is_multiple_of(size));
    if let Some(policy) = mode.strip_prefix("prime-") {
        return prime(policy, k, w, size, edits, data);
    }
    // For the one-worker comparison only, run twice with fresh graphs in one process.
    if let Some(policy) = mode.strip_prefix("pair-") {
        for _ in 0..2 {
            replay(policy, k, w, size, edits, data.clone());
        }
    } else {
        replay(&mode, k, w, size, edits, data);
    }
}

fn replay(mode: &str, k: u8, w: usize, size: usize, edits: &[[usize; 2]], mut data: Vec<u8>) {
    if mode == "adapter" || mode == "trace" {
        return adapter(&data, k, w, size, edits, mode == "trace");
    }
    set_mode(Mode::Timing);
    let mut out = vec![];
    let t = Instant::now();
    let mut private;
    let (mode, data) = if mode == "copy-buffered" {
        private = data.clone();
        ("buffered", &mut private)
    } else {
        (mode, &mut data)
    };
    let mut ordinary = None;
    let mut group = None;
    let mut local = None;
    let buffered = mode == "buffered";
    let mut seen = if buffered {
        vec![false; data.len() / w]
    } else {
        vec![]
    };
    let mut touched = vec![];
    match mode {
        "fresh" => {}
        "direct" | "group" => {
            let x = cell(Symbol::nat(0), 2u64);
            let cs: Vec<_> = data
                .chunks(w)
                .enumerate()
                .map(|(i, b)| cell(Symbol::nat((data.len() + 1 + i) as u64), b.to_vec()))
                .collect();
            let root = build(&cs, k, &x, 1);
            if mode == "group" {
                let mut g = standing::Group::new().unwrap();
                let obs = g.observe(&root).unwrap();
                group = Some((g, obs));
            }
            ordinary = Some((cs, root));
        }
        "region" | "eager" | "buffered" => {
            let mut r = Region::new();
            let cells: Vec<_> = data.chunks(w).map(|b| r.input(b.to_vec())).collect();
            let root = fixed_tree(&mut r, &cells, k, region::Input::watch);
            local = Some((cells, r.observe(&root, Symbol::nat(0))));
        }
        _ => panic!("bad mode"),
    }
    for (step, batch) in std::iter::once(&[][..])
        .chain(edits.chunks(size))
        .enumerate()
    {
        let start = if step == 0 { t } else { Instant::now() };
        for &[i, v] in batch {
            data[i] = v as u8;
            let j = i / w;
            if let Some((cs, _)) = &ordinary {
                put(&cs[j], data[j * w..(j + 1) * w].to_vec());
            }
            if let Some((cells, s)) = &mut local {
                if buffered {
                    if !seen[j] {
                        seen[j] = true;
                        touched.push(j);
                    }
                } else {
                    s.set(&cells[j], data[j * w..(j + 1) * w].to_vec());
                    if mode == "eager" {
                        s.stabilize();
                    }
                }
            }
        }
        let answer = if let Some((cells, s)) = &mut local {
            for j in touched.drain(..) {
                s.set(&cells[j], data[j * w..(j + 1) * w].to_vec());
                seen[j] = false;
            }
            if step > 0 && mode != "eager" {
                s.stabilize();
            }
            s.value()
        } else if let Some((g, o)) = &group {
            if step > 0 {
                g.stabilize().unwrap();
            }
            g.value(o).unwrap()
        } else if let Some((_, root)) = &ordinary {
            force(root)
        } else {
            reduce(data, k, || unreachable!())
        };
        out.push((start.elapsed().as_nanos(), answer.0));
    }
    for (ns, a) in out {
        println!("{ns},{a}");
    }
}

// Parse immutable assignments before timing, just as for the control runs.
fn adapter(data: &[u8], k: u8, w: usize, size: usize, edits: &[[usize; 2]], trace: bool) {
    let edits: Vec<_> = edits
        .iter()
        .map(|&[i, v]| (i, u8::try_from(v).unwrap()))
        .collect();
    set_mode(if trace { Mode::History } else { Mode::Timing });
    let mut out = Vec::new();
    let start = Instant::now();
    let mut r = Region::new();
    let mut writer = region::ByteBlocks::new(&mut r, data, w).unwrap();
    let root = fixed_tree(&mut r, writer.leaves(), k, |n| n);
    let mut output = r.observe(&root, Symbol::nat(0));
    let answer = output.value();
    out.push((start.elapsed().as_nanos(), answer.0));
    for batch in edits.chunks(size) {
        let start = Instant::now();
        writer.publish(&mut output, batch).unwrap();
        output.stabilize();
        let answer = output.value();
        out.push((start.elapsed().as_nanos(), answer.0));
    }
    if trace {
        println!("{}", history::into_json(&history()));
    } else {
        for (ns, a) in out {
            println!("{ns},{a}");
        }
    }
}

// One measured session per process. Only the tiny condition initializes a graph first.
fn prime(policy: &str, k: u8, w: usize, size: usize, edits: &[[usize; 2]], mut data: Vec<u8>) {
    let edits: Vec<_> = edits
        .iter()
        .map(|&[i, v]| (i, u8::try_from(v).unwrap()))
        .collect();
    set_mode(Mode::Timing);
    let t = Instant::now();
    let pre = if policy == "tiny" {
        {
            let mut r = Region::new();
            let writer = region::ByteBlocks::new(&mut r, b"ab", 1).unwrap();
            let root = fixed_tree(&mut r, writer.leaves(), k, |n| n);
            let output = r.observe(&root, Symbol::nat(1));
            assert_eq!(output.value(), reduce(b"ab", k, || unreachable!()));
        }
        t.elapsed().as_nanos()
    } else {
        0
    };
    let mut rows = Vec::new();
    let (mut setup, mut build, mut read) = (0, 0, 0);
    if policy == "fresh" {
        for batch in std::iter::once(&[][..]).chain(edits.chunks(size)) {
            let start = Instant::now();
            for &(i, v) in batch {
                data[i] = v;
            }
            let a = reduce(&data, k, || unreachable!());
            rows.push((start.elapsed().as_nanos(), a.0));
        }
    } else {
        assert!(matches!(policy, "cold" | "tiny"));
        let start = Instant::now();
        let mut r = Region::new();
        let mut writer = region::ByteBlocks::new(&mut r, &data, w).unwrap();
        setup = start.elapsed().as_nanos();
        let root = fixed_tree(&mut r, writer.leaves(), k, |n| n);
        let mut output = r.observe(&root, Symbol::nat(0));
        build = start.elapsed().as_nanos() - setup;
        let a = output.value();
        let ns = start.elapsed().as_nanos();
        read = ns - setup - build;
        rows.push((ns, a.0));
        for batch in edits.chunks(size) {
            let start = Instant::now();
            writer.publish(&mut output, batch).unwrap();
            output.stabilize();
            let a = output.value();
            rows.push((start.elapsed().as_nanos(), a.0));
        }
    }
    for (ns, a) in rows {
        println!("{ns},{a},0,{pre},{setup},{build},{read}");
    }
}
