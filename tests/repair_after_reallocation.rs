//! ^ticket(1048): a thunk that allocated a name and returned a handle to it must be re-checked when another thunk
//! allocates that name with other contents (Nominal Adapton's allocation edges: dirtied, then checked by
//! consistent-action). Before 0.1.1, report 92's sort lost an element after two kept, queried removals here.
use adapton_rs::level_tree::{self as lt, ChunkList, OutChunk};
use adapton_rs::list::{self, List};
use adapton_rs::*;

fn nat_le(a: &u64, b: &u64) -> bool {
    a <= b
}
fn out(args: &(Thunk<ChunkList<u64>>,)) -> Option<lt::Tree<OutChunk<u64>>> {
    lt::chunk_stream_tree(&force(&args.0))
}

fn run(n: u32, k: u64, sticky_above: u64, order: &[usize]) {
    reset();
    lt::set_sticky_level(k + sticky_above);
    let raw: Vec<(Symbol, u64)> = random::generate_random_input(10, n).into_iter().map(|(i, x)| (Symbol::nat(i), x)).collect();
    let chunks = lt::chunk_input(&lt::sticky_input(&raw), k);
    let head: Cell<List<lt::InChunk<u64>>> = within_space(&sym!(inputList), || cell(sym!(inputHead), list::from_iter(chunks)));
    let sorted = within_space(&sym!(mergeSort), || lt::balanced_chunk_sort_by(&head, k, nat_le));
    let tree = thunk(sym!(OutTree), out, (sorted,));
    let _ = lt::chunk_tree_vals(&force(&tree));
    let mut removed = Vec::new();
    for &p in order {
        lt::chunk_remove(&head, &lt::sticky_symbol(&raw[p].0));
        removed.push(p);
        let got = lt::chunk_tree_vals(&force(&tree));
        let mut want: Vec<u64> = raw.iter().enumerate().filter(|(i, _)| !removed.contains(i)).map(|(_, (_, x))| *x).collect();
        want.sort();
        assert_eq!(got, want, "n {n}, K {k}, after removing {removed:?}");
    }
    lt::clear_sticky_level();
}

#[test]
fn two_removals_at_the_front() {
    run(60, 1, 3, &[0, 1]);
}

#[test]
fn many_removals() {
    let order: Vec<usize> = (0..250).collect();
    run(300, 3, 3, &order);
    for k in 1..=3 {
        let mut ps: Vec<usize> = (0..499).map(|i| (i * 7919 + 13) % 500).collect();
        ps.sort();
        ps.dedup();
        ps.reverse();
        run(500, k, 2, &ps[..200]);
    }
}
