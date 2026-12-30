//! What happens to a saved aggregate when insertion splits a full leaf?
//!
//! Insert odd keys into distinct full leaves of a search tree of even keys.
//! The selected pivot separates two new leaves. Undo removes the inserted
//! keys and rejoins leaves. The client requests the sum of squared keys
//! after each batch. The generator restricts the edits so the inverse is known.
//!
//! Each node pairs a [cell](adapton_rs::Cell) for its current shape with a
//! [thunk](adapton_rs::Thunk) for its aggregate. A split changes the child
//! computations that [force] reaches. The flat vector and
//! standard ordered set are independent controls. Compare [splices](../anderson_splice/index.html)
//! for moving links between existing nodes and [Filter](../anderson_blocks/index.html)
//! for selecting bytes without maintaining a search tree.
//!
//! [Workload guide](../adapton_bench/index.html)
use adapton_rs::*;
use std::{
    collections::BTreeSet,
    io::{self, Read},
    time::Instant,
};

type Node = (Cell<Tree>, Thunk<u64>);
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Tree {
    Leaf(Vec<u32>),
    Fork(Node, u32, Node),
}
fn weight(k: u32) -> u64 {
    u64::from(k).pow(2)
}
fn reduce(c: &Cell<Tree>) -> u64 {
    match get(c) {
        Tree::Leaf(keys) => keys.into_iter().map(weight).sum(),
        Tree::Fork(l, k, r) => force(&l.1) + weight(k) + force(&r.1),
    }
}
fn build(keys: &[u32], width: usize, id: &mut u64) -> Node {
    let tree = if keys.len() <= width {
        Tree::Leaf(keys.to_vec())
    } else {
        split(keys, width, id)
    };
    let c = cell(Symbol::nat(*id), tree);
    let t = thunk(Symbol::nat(*id + 1), reduce, c.clone());
    *id += 2;
    (c, t)
}
fn split(keys: &[u32], width: usize, id: &mut u64) -> Tree {
    let mid = keys.len() / 2;
    Tree::Fork(
        build(&keys[..mid], width, id),
        keys[mid],
        build(&keys[mid + 1..], width, id),
    )
}
fn edit(node: &Node, key: u32, insert: bool, depth: u32, width: usize, id: &mut u64) {
    match get(&node.0) {
        Tree::Leaf(mut keys) => {
            assert!(insert && keys.len() == width);
            keys.insert(keys.binary_search(&key).unwrap_err(), key);
            put(&node.0, split(&keys, width, id));
        }
        Tree::Fork(l, k, r) => {
            // The generator touches each original leaf at most once before undo.
            if !insert && depth == 0 {
                let Tree::Leaf(mut keys) = get(&l.0) else {
                    panic!()
                };
                let Tree::Leaf(right) = get(&r.0) else {
                    panic!()
                };
                keys.push(k);
                keys.extend(right);
                keys.remove(keys.binary_search(&key).unwrap());
                assert_eq!(keys.len(), width);
                put(&node.0, Tree::Leaf(keys));
            } else {
                edit(
                    if key < k { &l } else { &r },
                    key,
                    insert,
                    depth - 1,
                    width,
                    id,
                );
            }
        }
    }
}
fn main() {
    let mode = std::env::args().nth(1).unwrap();
    let mut s = String::new();
    io::stdin().read_to_string(&mut s).unwrap();
    let mut args = s.split_whitespace().map(|v| v.parse::<u32>().unwrap());
    let n = args.next().unwrap();
    let width = args.next().unwrap() as usize;
    let batch = args.next().unwrap() as usize;
    let edits: Vec<_> = args.collect();
    let keys: Vec<_> = (1..=n).map(|i| 2 * i).collect();
    let mut id = 0;
    for _ in 0..2 {
        let mut root = None;
        let mut set = BTreeSet::new();
        let mut flat = Vec::new();
        let mut total = 0;
        for step in 0..=32 {
            let changes = if step == 0 {
                &[][..]
            } else {
                &edits[(step - 1) * batch..step * batch]
            };
            let insert = step <= 16;
            let t = Instant::now();
            match mode.as_str() {
                "dd" => {
                    let r = root.get_or_insert_with(|| build(&keys, width, &mut id));
                    for &k in changes {
                        edit(
                            r,
                            k,
                            insert,
                            (n + 1).ilog2() - (width + 1).ilog2(),
                            width,
                            &mut id,
                        );
                    }
                    total = force(&r.1);
                }
                "set" => {
                    if step == 0 {
                        set = keys.iter().copied().collect();
                        total = keys.iter().copied().map(weight).sum();
                    }
                    for &k in changes {
                        if insert {
                            assert!(set.insert(k));
                            total += weight(k);
                        } else {
                            assert!(set.remove(&k));
                            total -= weight(k);
                        }
                    }
                }
                "fresh" => {
                    if step == 0 {
                        flat.reserve_exact(keys.len() + 16 * batch);
                        flat.extend_from_slice(&keys);
                    }
                    for &k in changes {
                        if insert {
                            flat.insert(flat.binary_search(&k).unwrap_err(), k);
                        } else {
                            flat.remove(flat.binary_search(&k).unwrap());
                        }
                    }
                    total = flat.iter().copied().map(weight).sum();
                }
                _ => panic!("unknown policy"),
            }
            let ns = t.elapsed().as_nanos();
            println!("{total} {ns}");
        }
        if let Some(r) = root {
            assert_eq!(ordered(&r), keys);
        }
    }
}
fn ordered(node: &Node) -> Vec<u32> {
    match get(&node.0) {
        Tree::Leaf(keys) => keys,
        Tree::Fork(l, k, r) => {
            let mut v = ordered(&l);
            v.push(k);
            v.extend(ordered(&r));
            v
        }
    }
}
