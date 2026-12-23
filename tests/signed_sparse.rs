//! Adapton-only counts pilot. Run cargo test --test signed_sparse -- --nocapture.
use adapton_rs::{cell, force, get, get_at, proj::{field, Proj}, put, reset, reset_stats,
                 set_mode, stats, thunk, Cell, Mode, Symbol, Thunk};
use std::rc::Rc;
const N: usize = 24;
const SIZE: usize = N*N;
type Entry = (i32, i32);
type Input = Rc<Vec<Cell<Entry>>>;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Strategy { Plain, Branch, Projected }
use Strategy::*;
thread_local! { static MULTS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }

fn entry(x: i32) -> Entry { (if (-1..=1).contains(&x) { x } else { 2 }, x) }
fn mul(x: i32, y: i32) -> i32 {
    MULTS.with(|m| m.set(m.get()+1));
    x*y
}
fn term(s: Strategy, a: &Cell<Entry>, b: &Cell<Entry>) -> i32 {
    if s == Plain { return mul(get(a).1, get(b).1); }
    let kind = |c: &Cell<Entry>| -> i32 {
        if s == Projected { get_at(c, &Proj(vec![field(0)])) } else { get(c).0 }
    };
    let value = |c: &Cell<Entry>| -> i32 {
        if s == Projected { get_at(c, &Proj(vec![field(1)])) } else { get(c).1 }
    };
    let x = kind(a);
    if x == 0 { return 0; }
    let y = kind(b);
    let decode = |k, c: &Cell<Entry>| if k == 2 { value(c) } else { k };
    match (x,y) {
        (_,0) => 0,
        (1,_) => decode(y,b),
        (-1,_) => -decode(y,b),
        (_,1) => value(a),
        (_,-1) => -value(a),
        _ => mul(value(a),value(b)),
    }
}
fn dot((s,c,i): &(Strategy,Input,usize)) -> i32 {
    (0..N).map(|k| term(*s, &c[i/N*N+k], &c[SIZE+k*N+i%N])).sum()
}
fn product(dots: &Rc<Vec<Thunk<i32>>>) -> Vec<i32> {
    dots.iter().map(force).collect()
}
fn run(seed: usize, s: Strategy) {
    reset();
    set_mode(Mode::Performance);
    let mut state = seed;
    let mut draw = |bound: usize| {
        state = state*48271 % 2147483647;
        state % bound
    };
    let mut input: Vec<_> = (0..2*SIZE).map(|_| match draw(32) {
        0..=2 => 1, 3..=5 => -1, 6 => 3, 7 => -4, _ => 0
    }).collect();
    input[SIZE..SIZE+N].fill(0);
    input[0] = 3;
    let cells: Input = Rc::new(input.iter().enumerate().map(|(i,&x)|
        cell(Symbol::nat(i as u64),entry(x))).collect());
    let dots = (0..SIZE).map(|i|
        thunk(Symbol::nat((2*SIZE+i) as u64),dot,(s,cells.clone(),i))).collect();
    let root = thunk(Symbol::nat((3*SIZE) as u64), product, Rc::new(dots));
    let check = |xs: &[i32]| {
        for (i,v) in force(&root).into_iter().enumerate() {
            assert_eq!(v,(0..N).map(|k| xs[i/N*N+k]*xs[SIZE+k*N+i%N]).sum::<i32>());
        }
    };
    check(&input);
    let edit = |xs: &mut [i32], i: usize, x: i32| {
        xs[i]=x;
        put(&cells[i],entry(x));
        check(xs);
    };
    reset_stats();
    edit(&mut input,0,5);
    if s == Projected { assert_eq!(stats().edge_signals,0); }
    else { assert_eq!(stats().aligned_repairs,1); }
    reset_stats();
    edit(&mut input,0,1);
    assert_eq!(stats().aligned_repairs,1);
    for (i,x) in [(0,3),(SIZE,-1),(0,5),(SIZE,0),(0,3)] { edit(&mut input,i,x); }
    reset_stats();
    MULTS.with(|m| m.set(0));
    for j in 0..64 {
        let i = j%2*SIZE + draw(SIZE);
        let old = input[i];
        let x = [0,1,-1,3,5][j/2%5];
        edit(&mut input,i,if old!=x { x } else { i32::from(x==0) });
        edit(&mut input,i,old);
    }
    let z=stats();
    println!("SIGNED {seed} {s:?} {} {} {} {} {} {}", MULTS.with(|m| m.get()),
             z.edge_signals,z.repair_checks,z.edge_alignments,z.aligned_repairs,z.reevaluations);
}
#[test]
fn signed_sparse() {
    for seed in [17,42,73] {
        for s in [Plain,Branch,Projected] { run(seed,s); }
    }
}
