//! Report 045. Move the rank of a prepend, preserving input symbols.
use adapton_rs::standing::region::{Input, Node, Region, Standing};
use adapton_rs::{
    cell, force, get,
    level_tree::{self, LevelTree, Tree},
    list, list_tree, put, standing, thunk, within_space, Cell, Mode, Symbol,
};
use std::{collections::BTreeSet, hint::black_box, rc::Rc, time::Instant};
#[path = "filter44/editor.rs"]
mod editor;
use adapton_rs::counters;
use editor::{Editor, Rope};
type Chunk = level_tree::InChunk<u64>;
type Sorted = Rc<Vec<u64>>;

fn id(x: u64) -> Symbol {
    Symbol::nat((106 << 32) | (x & 0xffffffff))
}
fn cut(x: u64, k: u64) -> bool {
    id(x).whole_level() >= k
}

// Allocate unique keys offline by inserting identities at the desired ranks.
// Each key packs its final ordinal above its stable creation number.
fn inputs(n: usize, edits: usize, mut seed: u32, policy: &str) -> Vec<u64> {
    let mut rand = |limit: usize| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((seed as u64 * limit as u64) >> 32) as usize
    };
    let mut order: Vec<_> = (0..n).collect();
    for i in (1..n).rev() {
        order.swap(i, rand(i + 1));
    }
    for i in n..n + edits {
        let j = match policy {
            "min" => 0,
            "max" => i,
            "middle" => i / 2,
            "random" => rand(i + 1),
            _ => panic!(),
        };
        order.insert(j, i);
    }
    let mut xs = vec![0; order.len()];
    for (rank, i) in order.into_iter().enumerate() {
        xs[i] = ((rank as u64) << 32) | (i as u64 + 1)
    }
    xs
}
fn less(a: &u64, b: &u64) -> bool {
    a <= b
}
fn observe((root, k, count): &(Cell<Tree<Chunk>>, u64, usize)) -> Sorted {
    within_space(&Symbol::text("sort45"), || {
        let mut cur = list_tree::sorted_stream(*k, less, &Some(get(root)));
        let mut out = Vec::new();
        while let Some(c) = cur {
            let take = if *count == 0 {
                c.chunk.len()
            } else {
                c.chunk.len().min(*count - out.len())
            };
            out.extend(c.chunk.iter().take(take).map(|p| p.0));
            if *count == 0 || out.len() == *count {
                break;
            }
            cur = force(&c.next);
        }
        Rc::new(out)
    })
}
fn wire(r: &mut Region, t: &Tree<Chunk>, head: &mut Option<Input<Chunk>>) -> Node<Sorted> {
    match get(t) {
        LevelTree::Empty => unreachable!(),
        LevelTree::Element { element, .. } => {
            let input = r.input(element);
            let leaf = r.map(input.watch(), |xs| {
                let mut v: Vec<u64> = xs.iter().map(|x| x.1).collect();
                v.sort_unstable();
                Rc::new(v)
            });
            if head.is_none() {
                *head = Some(input)
            }
            leaf
        }
        LevelTree::Binary { left, right, .. } => {
            let a = wire(r, &left, head);
            let b = wire(r, &right, head);
            r.map2(&a, &b, |l, h| {
                let mut out = Vec::with_capacity(l.len() + h.len());
                let (mut i, mut j) = (0, 0);
                while i < l.len() && j < h.len() {
                    if l[i] < h[j] {
                        out.push(l[i]);
                        i += 1
                    } else {
                        out.push(h[j]);
                        j += 1
                    }
                }
                out.extend_from_slice(&l[i..]);
                out.extend_from_slice(&h[j..]);
                Rc::new(out)
            })
        }
    }
}
fn fresh(xs: &[u64], count: usize, boundaries: &[bool]) -> Vec<u64> {
    let mut v = xs.to_vec();
    if count == 0 {
        let first = *v.iter().min().unwrap();
        if let Some(stop) = v
            .iter()
            .copied()
            .filter(|x| *x != first && boundaries[*x as u32 as usize - 1])
            .min()
        {
            v.retain(|x| *x < stop)
        }
    } else if count < v.len() {
        v.select_nth_unstable(count);
        v.truncate(count)
    }
    v.sort_unstable();
    v
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [n, edits, seed, k, policy, demand, client, action] = args.as_slice() else {
        panic!("N edits seed K min|max|middle|random first|prefix|full fresh|set|rope|level|rope-group|level-group|rope-region|level-region verify|time")
    };
    let (n, edits, seed, k) = (
        n.parse::<usize>().unwrap(),
        edits.parse::<usize>().unwrap(),
        seed.parse().unwrap(),
        k.parse().unwrap(),
    );
    assert!(n > 0 && n + edits < u32::MAX as usize && matches!(action.as_str(), "verify" | "time"));
    let verify = action == "verify";
    let region = client.ends_with("-region");
    let group = client.ends_with("-group");
    assert!(!region || demand == "full");
    let count = match demand.as_str() {
        "first" => 0,
        "prefix" => n.div_ceil(10),
        "full" => usize::MAX,
        _ => panic!(),
    };
    let xs = inputs(n, edits, seed, policy);
    adapton_rs::set_mode(if verify {
        Mode::Performance
    } else {
        Mode::Timing
    });
    let mut ed = Editor(0);
    let mut rope: Option<Rope<Chunk>> = None;
    let mut blocks = None;
    let mut flat = vec![];
    let mut boundaries = vec![];
    let mut previous: Option<Sorted> = None;
    assert!(matches!(
        client.as_str(),
        "fresh"
            | "set"
            | "rope"
            | "level"
            | "rope-group"
            | "level-group"
            | "rope-region"
            | "level-region"
    ));
    let mut set = BTreeSet::new();
    let mut oracle = vec![];
    let mut active: Option<(Input<Chunk>, Standing<Sorted>)> = None;
    let mut query = None;
    let mut report = Vec::with_capacity(edits + 1);
    for step in 0..=edits {
        let new = xs[n + step - 1];
        if verify {
            counters::clear();
        }
        let start = Instant::now();
        let answer = match client.as_str() {
            "fresh" => {
                if step == 0 {
                    flat = xs[..n].to_vec()
                } else {
                    flat.insert(0, new)
                }
                if count == 0 {
                    if step == 0 {
                        boundaries.extend(flat.iter().map(|&x| cut(x, k)));
                    } else {
                        boundaries.push(cut(new, k));
                    }
                }
                Rc::new(fresh(&flat, count, &boundaries))
            }
            "set" => {
                if step == 0 {
                    set.extend(xs[..n].iter().copied())
                } else {
                    set.insert(new);
                }
                let mut v = vec![];
                for &x in &set {
                    if count == 0 && !v.is_empty() && cut(x, k) {
                        break;
                    }
                    v.push(x);
                    if v.len() == count {
                        break;
                    }
                }
                Rc::new(v)
            }
            _ => {
                let initial = || {
                    level_tree::chunk_input(
                        &xs[..n].iter().map(|&x| (id(x), x)).collect::<Vec<_>>(),
                        k,
                    )
                };
                let mut changed = None;
                let root = match client.split('-').next().unwrap() {
                    "rope" => {
                        let t = if let Some(t) = rope.take() {
                            let mut leaf = &t;
                            while let Some(pair) = &leaf.kids {
                                leaf = &pair.0;
                            }
                            let LevelTree::Element { symbol, element } = get(&leaf.tree) else {
                                unreachable!()
                            };
                            let mut first = vec![(id(new), new)];
                            if element[0].0.whole_level() >= k {
                                let x = ed.build(&[Rc::new(first)]);
                                ed.prepend(&t, x)
                            } else {
                                first.extend_from_slice(&element);
                                let element = Rc::new(first);
                                changed = Some(element.clone());
                                put(&leaf.tree, LevelTree::Element { symbol, element });
                                t
                            }
                        } else {
                            ed.build(&initial().into_iter().map(|p| p.1).collect::<Vec<_>>())
                        };
                        let root = t.tree.clone();
                        rope = Some(t);
                        root
                    }
                    "level" => {
                        let h = blocks.get_or_insert_with(|| {
                            cell(Symbol::text("blocks"), list::from_iter(initial()))
                        });
                        if step > 0 {
                            let old = get(h).unwrap();
                            let mut first = vec![(id(new), new)];
                            let cursor = list::cursor(h.clone());
                            if old.symbol.whole_level() < k {
                                first.extend_from_slice(&old.element);
                                list::remove(&cursor);
                            }
                            let xs = Rc::new(first);
                            if xs.len() > 1 {
                                changed = Some(xs.clone())
                            }
                            list::insert(&cursor, id(new), xs);
                        }
                        level_tree::from_list(&get(h)).unwrap()
                    }
                    _ => panic!(),
                };
                if region {
                    if let Some(chunk) = changed {
                        let (first, obs) = active.as_mut().unwrap();
                        obs.set(first, chunk);
                        obs.stabilize()
                    } else {
                        drop(active.take());
                        let mut r = Region::new();
                        let mut first = None;
                        let result = wire(&mut r, &root, &mut first);
                        active =
                            Some((first.unwrap(), r.observe(&result, Symbol::text("clock45"))));
                    }
                    Rc::new(active.as_ref().unwrap().1.value().as_ref().clone())
                } else {
                    let (slot, root_query, registration) = query.get_or_insert_with(|| {
                        list_tree::make_nil::<u64>();
                        let slot = cell(Symbol::text("current"), root.clone());
                        let q = thunk(Symbol::text("answer"), observe, (slot.clone(), k, count));
                        let reg = group.then(|| {
                            let mut g = standing::Group::new().unwrap();
                            let obs = g.observe(&q).unwrap();
                            (g, obs)
                        });
                        (slot, q, reg)
                    });
                    if step > 0 {
                        put(slot, root);
                        if let Some((g, _)) = registration {
                            g.stabilize().unwrap();
                        }
                    }
                    if let Some((g, h)) = registration {
                        g.value(h).unwrap()
                    } else {
                        force(root_query)
                    }
                }
            }
        };
        let ns = start.elapsed().as_nanos();
        let mut rank = 0;
        let mut same = false;
        if verify {
            if step == 0 {
                oracle = xs[..n].to_vec()
            } else {
                oracle.insert(0, new)
            }
            let mut expected = oracle.clone();
            expected.sort();
            if step > 0 {
                let pos = expected.binary_search(&new).unwrap();
                rank = pos;
                let m = expected.len() - 1;
                match policy.as_str() {
                    "min" => assert_eq!(pos, 0),
                    "max" => assert_eq!(pos, m),
                    "middle" => assert_eq!(pos, m / 2),
                    _ => (),
                }
            }
            let size = if count == 0 {
                expected
                    .iter()
                    .enumerate()
                    .skip(1)
                    .find(|(_, x)| cut(**x, k))
                    .map_or(expected.len(), |p| p.0)
            } else {
                count.min(expected.len())
            };
            assert_eq!(answer.len(), size, "length at {step}");
            assert!(answer.iter().eq(&expected[..size]), "order at {step}");
        }
        if verify {
            same = previous.as_ref() == Some(&answer);
            previous = Some(answer.clone());
        }
        let boundary = step > 0 && cut(if step == 1 { xs[0] } else { xs[n + step - 2] }, k);
        report.push((
            ns,
            black_box(&answer).len(),
            rank,
            same as u8,
            boundary as u8,
            counters::get("chunkElements"),
            counters::get("chunkMerged"),
            answer
                .iter()
                .fold(0u64, |acc, &x| acc.rotate_left(7).wrapping_add(x)),
        ));
    }
    for (step, (ns, len, rank, same, boundary, leaf, merged, check)) in
        report.into_iter().enumerate()
    {
        println!("{step},{ns},{len},{rank},{same},{boundary},{leaf},{merged},{check}")
    }
}
