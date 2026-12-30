//! Demanded translation of Anderson's linked-list contraction. Unlike the
//! linear prefix and suffix thunks in the parent example, each memoized
//! transition reads a bounded neighbourhood in the preceding round.
//! As in anderson_rake, cells hold the editable input and memo names encode
//! a build, a round and a vertex. No balanced-tree library is involved.
use adapton_rs::*;
use std::sync::OnceLock;

pub static MASKS: OnceLock<Vec<usize>> = OnceLock::new();
const END: usize = usize::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Node {
    left: usize,
    right: usize,
    gap: u32,
    weight: u32,
}

pub fn build(base: usize, sums: &[u32]) -> Vec<Node> {
    let mut nodes = Vec::with_capacity(sums.len());
    for (i, &weight) in sums.iter().enumerate() {
        let node = Node {
            left: i.checked_sub(1).map_or(END, |v| v + base),
            right: if i + 1 == sums.len() {
                END
            } else {
                base + i + 1
            },
            gap: 0,
            weight,
        };
        cell(Symbol::nat((base + i) as u64), node);
        nodes.push(node);
    }
    nodes
}

pub fn edit(base: usize, nodes: &mut [Node], edits: &[(usize, usize)]) {
    for &(u, v) in edits {
        let cut = v == nodes.len();
        let other = if cut { nodes[u].right - base } else { v };
        nodes[u].right = if cut { END } else { base + other };
        nodes[other].left = if cut { END } else { base + u };
        for i in [u, other] {
            put(&cell_at(Symbol::nat((base + i) as u64)), nodes[i]);
        }
    }
}

fn state(v: usize, r: usize) -> Option<Node> {
    if r == 0 {
        Some(get(&cell_at(Symbol::nat(v as u64))))
    } else {
        memo(Symbol::nat(((r as u64) << 32) | v as u64), advance, (v, r))
    }
}

// A heads node followed by tails leaves. Its weight and preceding gap
// become part of its right neighbour's gap. No adjacent pair can leave.
fn advance(&(v, r): &(usize, usize)) -> Option<Node> {
    super::count_work();
    let mut x = state(v, r - 1)?;
    let mask = MASKS.get().unwrap()[r - 1];
    // The build bit is outside the vertex bits used by the coin toss.
    let heads = |i: usize| (mask & i & ((1 << 24) - 1)).count_ones().is_multiple_of(2);
    let (l, h) = (x.left, x.right);
    if (l == END && h == END) || (h != END && heads(v) && !heads(h)) {
        return None;
    }
    if l != END && heads(l) && !heads(v) {
        let prev = state(l, r - 1).unwrap();
        x.left = prev.left;
        x.gap += prev.gap + prev.weight;
    }
    if h != END && heads(h) {
        let next = state(h, r - 1).unwrap().right;
        if next != END && !heads(next) {
            x.right = next;
        }
    }
    Some(x)
}

fn death(v: &usize) -> (usize, Node) {
    let mut x = state(*v, 0).unwrap();
    for r in 0..MASKS.get().unwrap().len() {
        match state(*v, r + 1) {
            None => return (r, x),
            Some(next) => x = next,
        }
    }
    panic!("list contraction exceeded the round budget")
}

fn exit(v: usize) -> (usize, Node) {
    memo(Symbol::nat((1 << 60) | v as u64), death, v)
}

/// Move the earlier departing endpoint inward, adding precisely the
/// weights skipped by the jump. The endpoints meet at the last weight.
pub fn query(mut u: usize, mut v: usize) -> u32 {
    let mut sum = 0;
    while u != v {
        let (a, left) = exit(u);
        let (b, right) = exit(v);
        if a < b {
            u = left.right;
            sum += left.weight + state(u, a).unwrap().gap;
        } else {
            v = right.left;
            sum += right.weight + right.gap;
        }
    }
    sum + state(u, 0).unwrap().weight
}

pub fn audit(base: usize, n: usize) {
    let local = |v: usize| if v == END { -1 } else { (v - base) as i64 };
    for v in base..base + n {
        let (d, x) = exit(v);
        print!("{d} {} {} {} ", local(x.left), local(x.right), x.gap);
    }
}
