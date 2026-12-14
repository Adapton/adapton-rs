//! Projections, hash tries and loops: adapton-ml's tests for them (test/test_adapton.ml, Adapton/adapton-ml#3), ported.
use std::cell::Cell as StdCell;
use std::collections::BTreeMap;

use adapton_rs::hash_trie::{self as h, HashTrie};
use adapton_rs::loops::Loop;
use adapton_rs::proj::{field, index, key, pick, Part, Proj, Project};
use adapton_rs::*;

// ---- projections: an edge that depends on part of a value

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Point {
    x: i64,
    y: i64,
}
impl Project for Point {
    fn project_step(&self, step: &proj::Step, rest: &[proj::Step]) -> Option<Part> {
        match step {
            proj::Step::Field(0) => proj::apply(&self.x, rest),
            proj::Step::Field(1) => proj::apply(&self.y, rest),
            _ => None,
        }
    }
}

fn px(c: &Cell<Point>) -> i64 {
    10 * get_at::<_, i64>(c, &Proj(vec![field(0)]))
}
fn tfst(t: &Thunk<(i64, i64)>) -> i64 {
    force_at(t, &Proj(vec![field(0)]))
}
fn pair(c: &Cell<(i64, i64)>) -> (i64, i64) {
    get(c)
}
fn elem(c: &Cell<Vec<String>>) -> String {
    get_at(c, &Proj(vec![index(2)]))
}
fn lookup(c: &Cell<Vec<(String, i64)>>) -> Option<i64> {
    let found: Option<Part> = get_at(c, &Proj(vec![key("b".to_string())]));
    found.map(|p| p.get::<i64>().unwrap())
}
fn both(c: &Cell<(i64, (i64, i64), i64)>) -> (i64, i64) {
    let parts: Vec<Part> = get_at(c, &Proj(vec![pick(vec![Proj(vec![field(0)]), Proj(vec![field(1), field(0)])])]));
    (parts[0].get().unwrap(), parts[1].get().unwrap())
}

#[test]
fn a_projected_get_a_change_to_another_field_signals_nothing() {
    reset();
    reset_stats();
    let c = cell(sym!(p), Point { x: 1, y: 2 });
    let t = thunk(sym!(px), px, c.clone());
    assert_eq!(force(&t), 10);
    put(&c, Point { x: 1, y: 99 });
    assert_eq!(force(&t), 10);
    assert_eq!(stats().reevaluations, 0, "not re-run");
    put(&c, Point { x: 3, y: 99 });
    assert_eq!(force(&t), 30);
    assert_eq!(stats().reevaluations, 1, "re-run once");
}

#[test]
fn a_projected_force_a_repair_stops_where_the_part_is_unchanged() {
    reset();
    reset_stats();
    let c = cell(sym!(c), (1i64, 2i64));
    let p = thunk(sym!(pair), pair, c.clone());
    let f = thunk(sym!(fst), tfst, p);
    assert_eq!(force(&f), 1);
    put(&c, (1, 5));
    assert_eq!(force(&f), 1);
    assert_eq!(stats().reevaluations, 1, "pair re-ran, fst did not");
}

#[test]
fn projections_by_index_by_key_and_several_at_once() {
    reset();
    reset_stats();
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let a = cell(sym!(a), s(&["p", "q", "r"]));
    let ta = thunk(sym!(elem), elem, a.clone());
    let l = cell(sym!(l), vec![("a".to_string(), 1i64), ("b".to_string(), 2)]);
    let tl = thunk(sym!(lookup), lookup, l.clone());
    let n = cell(sym!(n), (1i64, (2i64, 3i64), 4i64));
    let tn = thunk(sym!(both), both, n.clone());
    assert_eq!((force(&ta), force(&tl), force(&tn)), ("r".to_string(), Some(2), (1, 2)));
    put(&a, s(&["x", "y", "r"]));
    put(&l, vec![("a".to_string(), 7), ("b".to_string(), 2)]);
    put(&n, (1, (2, 9), 8));
    assert_eq!((force(&ta), force(&tl), force(&tn)), ("r".to_string(), Some(2), (1, 2)));
    assert_eq!(stats().reevaluations, 0, "none re-ran");
    put(&l, vec![("a".to_string(), 7)]);
    assert_eq!(force(&tl), None, "gone");
    assert_eq!(stats().reevaluations, 1, "one re-ran");
}

#[test]
fn history_a_projected_edge_writes_its_projection_others_are_as_before() {
    set_history_mode(true);
    let c = cell(sym!(p), Point { x: 1, y: 2 });
    force(&thunk(sym!(px), px, c));
    let j = history::into_json(&history());
    let count = |k: &str| j.matches(k).count();
    assert!(count("\"projection\": \".0\"") >= 1, "the get's projection");
    assert_eq!(count("\"projection\""), count("\"projection\": \".0\""), "the force has none");
    set_history_mode(false);
}

// ---- hash tries

fn k(i: usize) -> Symbol {
    Symbol::text(&format!("k{}", i))
}

#[test]
fn a_hash_trie_agrees_with_a_map_over_versions_of_adds_and_removes() {
    reset();
    let mut st = 7u64;
    let mut rnd = |n: u64| {
        st = st.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (st >> 33) % n
    };
    let universe = 300;
    let depth = h::depth_for(None, 150);
    let mut m: HashTrie<u64> = h::empty(sym!(m), depth);
    let mut r: BTreeMap<Symbol, u64> = BTreeMap::new();
    for v in 1..=600u64 {
        let key = k(rnd(universe as u64) as usize);
        let name = sym!(v).call(&Symbol::nat(v));
        if rnd(4) == 0 {
            m = h::remove(&m, name, &key);
            r.remove(&key);
        } else {
            m = h::add(&m, name, &key, v);
            r.insert(key, v);
        }
        if v % 50 == 0 {
            for i in 0..universe {
                assert_eq!(h::find(&m, &k(i)), r.get(&k(i)).copied(), "find");
            }
            assert_eq!(h::size(&m), r.len(), "size");
            let mut b = h::bindings(&m);
            b.sort_by(|a, b| a.0.cmp(&b.0));
            assert_eq!(b, r.iter().map(|(k, v)| (k.clone(), *v)).collect::<Vec<_>>(), "bindings");
        }
    }
}

#[test]
fn a_hash_tries_shape_is_its_keys_whatever_the_order() {
    reset();
    let ks: Vec<Symbol> = (0..100).map(k).collect();
    let build = |tag: &str, ks: &mut dyn Iterator<Item = Symbol>| {
        ks.fold(h::empty(Symbol::text(tag), 5), |m, key| h::add(&m, Symbol::text(tag).call(&key), &key, key.to_string()))
    };
    assert_eq!(h::bindings(&build("a", &mut ks.clone().into_iter())), h::bindings(&build("b", &mut ks.into_iter().rev())));
}

#[test]
fn a_hash_tries_depth_chosen_from_the_size_kept_within_its_band() {
    let d = h::depth_for(None, 1000);
    assert!(1000 <= 2 * (1 << d) && 1000 > 1 << d, "two a leaf at most");
    assert!(h::depth_for(Some(d), 1100) == d && h::depth_for(Some(d), 600) == d, "a few more or fewer: kept");
    assert!(h::depth_for(Some(d), 100_000) > d, "far more: deeper");
    assert!(h::depth_for(Some(d), 10) < d, "far fewer: shallower");
}

#[test]
fn no_operation_shortens_a_path() {
    reset();
    let depth = 6;
    let m = (0..40).fold(h::empty(sym!(m), depth), |m, i| h::add(&m, sym!(v).call(&k(i)), &k(i), i as u64));
    let m1 = h::filter(&m, sym!(f), |key, _| *key == k(7));
    let m2 = h::remove(&m1, sym!(r), &k(7));
    // the levels on k's path to its leaf: a branch at each, then a leaf at the full depth
    fn levels(node: &Cell<h::Node<u64>>, key: &Symbol, i: u32) -> u32 {
        match get(node) {
            h::Node::Leaf(..) => i,
            h::Node::Branch(_, l, r) => levels(if h::bit(key, i) == 0 { &l } else { &r }, key, i + 1),
        }
    }
    assert!(h::find(&m1, &k(7)) == Some(7) && h::find(&m1, &k(8)).is_none(), "filtered");
    for t in [&m1, &m2] {
        for i in [7, 8, 30] {
            assert_eq!(levels(&t.root, &k(i), 0), depth, "every path full length after filter and remove");
        }
    }
    assert!(h::find(&m2, &k(7)).is_none() && h::bindings(&m2).is_empty(), "removed");
    assert_eq!((h::size(&m), h::size(&m1), h::size(&m2)), (40, 1, 0), "sizes");
}

thread_local!(static SIZED: StdCell<u64> = const { StdCell::new(0) });
fn size_of(m: &HashTrie<u64>) -> usize {
    SIZED.with(|s| s.set(s.get() + 1));
    h::size(m)
}

#[test]
fn a_hash_tries_size_read_in_one_get_its_readers_signaled_only_when_it_changes() {
    reset();
    SIZED.with(|s| s.set(0));
    let base = (0..20).fold(h::empty(sym!(m), 4), |m, i| h::add(&m, sym!(v).call(&k(i)), &k(i), i as u64));
    // the last version, made again under its own name, then read by a thunk
    let last = |key: &Symbol, v: u64| h::add(&base, sym!(last), key, v);
    let m = last(&k(3), 300);
    let sized = || SIZED.with(|s| s.get());
    assert!(memo(sym!(size), size_of, m.clone()) == 20 && sized() == 1);
    last(&k(3), 301);
    assert!(memo(sym!(size), size_of, m.clone()) == 20 && sized() == 1, "a value changed: the size's reader is not re-run");
    last(&k(99), 1);
    assert!(memo(sym!(size), size_of, m) == 21 && sized() == 2, "a key added: it is");
}

// An edit beside a key signals its lookups nothing: a chain of versions, one key each, every key looked up in the
// last; one value changed, and only that key's lookup re-runs.
thread_local!(static FOUND: StdCell<u64> = const { StdCell::new(0) });
fn look(args: &(HashTrie<i64>, Symbol)) -> Option<i64> {
    FOUND.with(|s| s.set(s.get() + 1));
    h::find(&args.0, &args.1)
}

#[test]
fn a_hash_trie_changing_one_value_reruns_that_keys_lookups_alone() {
    reset();
    let n = 400;
    let depth = h::depth_for(None, n);
    let build = |changed: Option<usize>| {
        (0..n).fold(h::empty(sym!(m), depth), |m, i| {
            h::add(&m, sym!(v).call(&k(i)), &k(i), if Some(i) == changed { -(i as i64) } else { i as i64 })
        })
    };
    let looks = |m: HashTrie<i64>| (0..n).map(|i| memo(sym!(look).call(&k(i)), look, (m.clone(), k(i)))).collect::<Vec<_>>();
    let before = looks(build(None));
    FOUND.with(|s| s.set(0));
    let after = looks(build(Some(123)));
    assert_eq!(after[123], Some(-123), "the changed value");
    assert!((0..n).all(|i| i == 123 || after[i] == before[i]), "the rest");
    assert_eq!(FOUND.with(|s| s.get()), 1, "one lookup re-ran");
}

// Report 98's statics experiment, in miniature: a program of n pairs of definitions, a_i = a literal and
// b_i = a_i + b_(i-1), each checked in the context so far; the context a hash trie, or an association list passed
// whole. Changing a_k's type re-checks a_k and b_k with the trie, and everything from a_k on with the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Ty {
    TInt,
    TFloat,
}
impl Project for Ty {}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Expr {
    Int(i64),
    Float,
    Plus(Symbol, Symbol),
}

thread_local!(static CHECKED: StdCell<usize> = const { StdCell::new(0) });
fn checked() -> usize {
    CHECKED.with(|s| s.get())
}
fn check_trie(args: &(HashTrie<Ty>, Expr)) -> Ty {
    CHECKED.with(|s| s.set(s.get() + 1));
    match &args.1 {
        Expr::Int(_) => Ty::TInt,
        Expr::Float => Ty::TFloat,
        Expr::Plus(a, b) => {
            let _ = (h::find(&args.0, a), h::find(&args.0, b));
            Ty::TInt
        }
    }
}
fn check_list(args: &(Vec<(Symbol, Ty)>, Expr)) -> Ty {
    CHECKED.with(|s| s.set(s.get() + 1));
    match &args.1 {
        Expr::Int(_) => Ty::TInt,
        Expr::Float => Ty::TFloat,
        Expr::Plus(..) => Ty::TInt,
    }
}
fn program(n: usize, edit: Option<(usize, Expr)>) -> Vec<(Symbol, Expr)> {
    (0..n)
        .flat_map(|i| {
            let a = Symbol::text(&format!("a{}", i));
            let b = Symbol::text(&format!("b{}", i));
            let prev = if i == 0 { sym!(zero) } else { Symbol::text(&format!("b{}", i - 1)) };
            let lit = match &edit {
                Some((k, e)) if *k == i => e.clone(),
                _ => Expr::Int(i as i64),
            };
            [(a.clone(), lit), (b, Expr::Plus(a, prev))]
        })
        .collect()
}
fn run_trie(defs: &[(Symbol, Expr)]) {
    let depth = h::depth_for(None, defs.len());
    defs.iter().fold(h::empty(sym!(ctx), depth), |ctx, (x, e)| {
        let t = memo(sym!(check).call(x), check_trie, (ctx.clone(), e.clone()));
        h::add(&ctx, sym!(ctx).call(x), x, t)
    });
}
fn run_list(defs: &[(Symbol, Expr)]) {
    defs.iter().fold(vec![], |mut ctx: Vec<(Symbol, Ty)>, (x, e)| {
        let t = memo(Symbol::text("check-list").call(x), check_list, (ctx.clone(), e.clone()));
        ctx.insert(0, (x.clone(), t));
        ctx
    });
}

#[test]
fn statics_in_miniature_a_type_change_rechecks_its_users_alone_with_the_trie() {
    for n in [50, 200] {
        for (kind, k, e) in [("same-type", 0, Expr::Int(1000)), ("new-type", 0, Expr::Float), ("new-type", n / 2, Expr::Float)] {
            let count = |run: fn(&[(Symbol, Expr)])| {
                reset();
                run(&program(n, None));
                CHECKED.with(|s| s.set(0));
                run(&program(n, Some((k, e.clone()))));
                checked()
            };
            let (tc, lc) = (count(run_trie), count(run_list));
            if kind == "same-type" {
                assert!(tc == 1 && lc == 1, "same type: one each ({tc}, {lc})");
            } else {
                assert!(tc == 2 && lc == 2 * (n - k), "new type: a_k and b_k with the trie, all after with the list ({tc}, {lc})");
            }
        }
    }
}

// ---- loops as level trees

thread_local!(static STEPPED: StdCell<usize> = const { StdCell::new(0) });
fn stepped() -> usize {
    STEPPED.with(|s| s.get())
}
fn add_step(before: &Cell<u64>, _: &Symbol, x: &u64) -> u64 {
    STEPPED.with(|s| s.set(s.get() + 1));
    get(before) + x
}
fn parity_step(before: &Cell<u64>, _: &Symbol, x: &u64) -> u64 {
    STEPPED.with(|s| s.set(s.get() + 1));
    (get(before) + x) & 1
}
fn items(n: u64) -> Vec<(Symbol, u64)> {
    (0..n).map(|i| (Symbol::text(&format!("s{}", i)), i)).collect()
}

#[test]
fn a_loop_running_sums_one_step_changed_repaired_along_its_paths() {
    reset();
    let n = 2000u64;
    let mut lp = Loop::new(sym!(sums), 0, items(n), 0, add_step);
    assert_eq!(lp.run(), n * (n - 1) / 2);
    STEPPED.with(|s| s.set(0));
    reset_stats();
    lp.replace(1500, 0);
    assert_eq!(lp.run(), n * (n - 1) / 2 - 1500, "repaired");
    assert_eq!(stepped(), (n - 1500) as usize, "every step after it re-ran, none before");
    assert!((stats().reevaluations as i64) - (stepped() as i64) < 80, "the tree's own repairs are few");
}

#[test]
fn a_chunked_loop_the_same_sums_fewer_thunks_the_edited_chunk_rerun_whole() {
    reset();
    let n = 2000u64;
    let mut lp = Loop::new(sym!(chunky), 3, items(n), 0, add_step);
    assert_eq!(lp.run(), n * (n - 1) / 2);
    assert!(lp.chunk_count() > (n / 20) as usize && lp.chunk_count() < (n / 4) as usize, "about n / 8 chunks");
    STEPPED.with(|s| s.set(0));
    lp.replace(1500, 0);
    assert_eq!(lp.run(), n * (n - 1) / 2 - 1500, "repaired");
    let s = stepped();
    assert!((500..700).contains(&s), "the edited chunk from its start, and every step after ({s})");
}

#[test]
fn a_loop_a_step_whose_value_is_unchanged_stops_the_repair() {
    reset();
    let n = 2000u64;
    let mut lp = Loop::new(sym!(parity), 0, items(n), 0, parity_step);
    let before = lp.run();
    STEPPED.with(|s| s.set(0));
    reset_stats();
    lp.replace(700, 702);
    assert_eq!(lp.run(), before, "same");
    assert_eq!(stepped(), 1, "only that step re-ran");
    assert!(stats().reevaluations < 60, "and a path of the tree");
}
