use super::*;
use std::cell::Cell as Counter;

thread_local! {
    static WORK: Counter<(usize,usize)> = const {Counter::new((0,0))};
}
fn count<const LEAF: bool>() {
    WORK.with(|c| {
        let (a, b) = c.get();
        c.set((a + usize::from(LEAF), b + usize::from(!LEAF)));
    });
}
fn combine<const C: bool>((a, p): Answer, (b, q): Answer) -> Answer {
    if C {
        count::<false>();
    }
    ((a * q + b) & MASK, (p * q) & MASK)
}
fn block<const C: bool>(b: &[u8], k: u8) -> Answer {
    if C {
        count::<true>();
    }
    reduce(b, k, || unreachable!())
}
fn read<const C: bool>((c, k): &(Cell<Vec<u8>>, u8)) -> Answer {
    block::<C>(&get(c), *k)
}
fn merge<const C: bool>((a, b): &(Node, Node)) -> Answer {
    combine::<C>(force(a), force(b))
}
fn graph<const C: bool>(cells: &[Cell<Vec<u8>>], k: u8, id: u64) -> Node {
    if cells.len() == 1 {
        return thunk(Symbol::nat(id), read::<C>, (cells[0].clone(), k));
    }
    let (a, b) = cells.split_at(cells.len() / 2);
    thunk(
        Symbol::nat(id),
        merge::<C>,
        (graph::<C>(a, k, 2 * id), graph::<C>(b, k, 2 * id + 1)),
    )
}
fn fixed<const C: bool>(
    r: &mut Region,
    cs: &[region::Input<Vec<u8>>],
    k: u8,
) -> region::Node<Answer> {
    if cs.len() == 1 {
        return r.map(cs[0].watch(), move |b| block::<C>(b, k));
    }
    let (a, b) = cs.split_at(cs.len() / 2);
    let l = fixed::<C>(r, a, k);
    let h = fixed::<C>(r, b, k);
    r.map2(&l, &h, |x, y| combine::<C>(*x, *y))
}

pub(super) fn run<const C: bool>(
    mode: &str,
    k: u8,
    w: usize,
    period: usize,
    edits: &[[usize; 2]],
    mut data: Vec<u8>,
) {
    set_mode(Mode::Timing);
    let mut out = vec![];
    let t = Instant::now();
    let mut ordinary = None;
    let mut group = None;
    let mut region = None;
    match mode {
        "fresh" => {}
        "direct" | "group" => {
            let cells: Vec<_> = data
                .chunks(w)
                .enumerate()
                .map(|(i, b)| cell(Symbol::nat((data.len() + 1 + i) as u64), b.to_vec()))
                .collect();
            let (l, h) = cells.split_at(cells.len() / 2);
            let left = graph::<C>(l, k, 2);
            let root = thunk(
                Symbol::nat(1),
                merge::<C>,
                (left.clone(), graph::<C>(h, k, 3)),
            );
            if mode == "group" {
                let mut g = standing::Group::new().unwrap();
                let o = g.observe(&root).unwrap();
                group = Some((g, o));
            }
            ordinary = Some((cells, root, left));
        }
        "region" => {
            let mut r = Region::new();
            let inputs: Vec<_> = data.chunks(w).map(|b| r.input(b.to_vec())).collect();
            let (l, h) = inputs.split_at(inputs.len() / 2);
            let left = fixed::<C>(&mut r, l, k);
            let right = fixed::<C>(&mut r, h, k);
            let both = r.map2(&left, &right, |a, b| (combine::<C>(*a, *b), *a));
            region = Some((inputs, r.observe(&both, Symbol::nat(0))));
        }
        _ => panic!("unknown mode"),
    }
    for step in 0..=edits.len() {
        let half = step > 0 && step % period == 0;
        let start = if step == 0 { t } else { Instant::now() };
        if step > 0 {
            let [i, v] = edits[step - 1];
            data[i] = v as u8;
            let j = i / w;
            if let Some((cs, _, _)) = &ordinary {
                put(&cs[j], data[j * w..(j + 1) * w].to_vec());
            }
            if let Some((cs, s)) = &mut region {
                s.set(&cs[j], data[j * w..(j + 1) * w].to_vec());
            }
        }
        let (full, second) = if let Some((_, root, left)) = &ordinary {
            let a = if let Some((g, o)) = &group {
                if step > 0 {
                    g.stabilize().unwrap();
                }
                g.value(o).unwrap()
            } else {
                force(root)
            };
            (a, half.then(|| force(left)))
        } else if let Some((_, s)) = &region {
            if step > 0 {
                s.stabilize();
            }
            let (a, b) = s.value();
            (a, half.then_some(b))
        } else {
            let (l, h) = data.split_at(data.len() / 2);
            let a = reduce(l, k, || unreachable!());
            (
                combine::<false>(a, reduce(h, k, || unreachable!())),
                half.then_some(a),
            )
        };
        let ns = start.elapsed().as_nanos();
        let (leaves, joins) = if C {
            WORK.with(|c| c.replace((0, 0)))
        } else {
            (0, 0)
        };
        out.push((ns, full.0, second.map_or(-1, |v| v.0 as i64), leaves, joins));
    }
    for (ns, a, b, l, j) in out {
        println!("{ns},{a},{b},{l},{j}");
    }
}
