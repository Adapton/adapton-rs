#![expect(clippy::enum_variant_names)]
//! The type-checking experiment in adapton-rs: adapton-ml/experiments/typecheck.ml ported step for step (the language, the
//! checker, the programs, the edits, the order of operations and the OUT lines), so that its history agrees item for
//! item with adapton-ml's. See typecheck.ml for the language and the incremental program; in short, the context is a
//! hash trie (adapton_rs::hash_trie), the definitions the steps of a loop (adapton_rs::loops), each definition's check
//! a thunk of its own, `check-x`, whose lookups are projected gets.
//!
//!   typecheck history NAME SHAPE N K EDITS history.json
//!       N pairs of definitions [a_i = i; b_i = ...], SHAPE small or large, chunked at K; EDITS a list of i:kind (kind
//!       same, new or orig), each made then repaired. History mode. After the first run and after each repair, prints
//!       "OUT [...]": for each definition in order, its type's code times 100 plus its errors (Int 0, Float 1, Bool 2,
//!       Unknown 3), as tools/typecheck_ref.py computes it from scratch. Writes the history to the file named.
//!
//!   typecheck study SHAPE N K trie|shallow|direct|shared `[CYCLES]`
//!       Performance experiment with full result checks. See tools/tc3.
//!   typecheck bench SHAPE N K `[DEPTH]`
//!       Performance mode, no history: one JSON line per edit, as typecheck.ml's bench prints.
use std::cell::Cell as StdCell;
use std::rc::Rc;

use adapton_rs::hash_trie::{self as h, HashTrie};
use adapton_rs::loops::Loop;
use adapton_rs::proj::Project;
use adapton_rs::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Ty {
    TInt,
    TFloat,
    TBool,
    TUnknown,
}
use Ty::*;
impl Project for Ty {}

/// (a float literal, by its bits: what the checker needs of it is that it is a float, and the graph that it compares)
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Exp {
    Int(i64),
    Float(u64),
    Var(String),
    Bin(String, Box<Exp>, Box<Exp>),
    Gt(Box<Exp>, Box<Exp>),
    If(Box<Exp>, Box<Exp>, Box<Exp>),
}
use Exp::*;
fn float(f: f64) -> Exp {
    Float(f.to_bits())
}
fn bin(op: &str, a: Exp, b: Exp) -> Exp {
    Bin(op.into(), Box::new(a), Box::new(b))
}

fn ty_code(t: Ty) -> i64 {
    match t {
        TInt => 0,
        TFloat => 1,
        TBool => 2,
        TUnknown => 3,
    }
}

// ---- the checker: a definition's type and errors, from a lookup of its variables

fn check(look: &dyn Fn(&str) -> Option<Ty>, e: &Exp) -> (Ty, i64) {
    let arith = |t: Ty| match t {
        TFloat | TBool => 1,
        TInt | TUnknown => 0,
    };
    match e {
        Int(_) => (TInt, 0),
        Float(_) => (TFloat, 0),
        Var(x) => match look(x) {
            Some(t) => (t, 0),
            None => (TUnknown, 1),
        },
        Bin(_, a, b) => {
            let (ta, ea) = check(look, a);
            let (tb, eb) = check(look, b);
            (TInt, ea + eb + arith(ta) + arith(tb))
        }
        Gt(a, b) => {
            let (ta, ea) = check(look, a);
            let (tb, eb) = check(look, b);
            (TBool, ea + eb + arith(ta) + arith(tb))
        }
        If(c, a, b) => {
            let (tc, ec) = check(look, c);
            let (ta, ea) = check(look, a);
            let (tb, eb) = check(look, b);
            let ecnd = if matches!(tc, TInt | TFloat) { 1 } else { 0 };
            let ebr = if ta != tb && ta != TUnknown && tb != TUnknown { 1 } else { 0 };
            (if ta == TUnknown { tb } else { ta }, ec + ea + eb + ecnd + ebr)
        }
    }
}

// the variables an expression uses, once each, in the order first used
fn vars_of(e: &Exp) -> Vec<String> {
    fn go(acc: &mut Vec<String>, e: &Exp) {
        match e {
            Int(_) | Float(_) => {}
            Var(x) => {
                if !acc.contains(x) {
                    acc.push(x.clone())
                }
            }
            Bin(_, a, b) | Gt(a, b) => {
                go(acc, a);
                go(acc, b)
            }
            If(c, a, b) => {
                go(acc, c);
                go(acc, a);
                go(acc, b)
            }
        }
    }
    let mut acc = vec![];
    go(&mut acc, e);
    acc
}

// ---- the programs and the edits

// b_i's definition: small, [a_i + b_{i-1}]; large, six conditional terms over them, summed (as Hazel report 98's)
fn b_body(large: bool, i: usize) -> Exp {
    let a = Var(format!("a{}", i));
    let prev = if i == 0 { Int(0) } else { Var(format!("b{}", i - 1)) };
    if !large {
        return bin("+", a, prev);
    }
    let term = |j: i64| {
        If(
            Box::new(Gt(Box::new(a.clone()), Box::new(Int(j)))),
            Box::new(bin("-", bin("*", a.clone(), Int(j + 2)), prev.clone())),
            Box::new(bin("+", prev.clone(), Int(j))),
        )
    };
    [1, 2, 3, 4, 5].into_iter().fold(term(0), |acc, j| bin("+", acc, term(j)))
}

fn program(large: bool, n: usize) -> Vec<(String, Exp)> {
    (0..2 * n)
        .map(|j| {
            let i = j / 2;
            if j % 2 == 0 {
                (format!("a{}", i), Int(i as i64))
            } else {
                (format!("b{}", i), b_body(large, i))
            }
        })
        .collect()
}

// an edit to a_i: [same] keeps its type (i + 1000), [new] makes it a Float (1.5), [orig] puts back [i]
fn edit_exp(i: usize, kind: &str) -> Exp {
    match kind {
        "same" => bin("+", Int(i as i64), Int(1000)),
        "new" => float(1.5),
        "orig" => Int(i as i64),
        k => panic!("typecheck: no edit kind {}", k),
    }
}

// ---- the incremental program

thread_local!(static CHECKS: StdCell<u64> = const { StdCell::new(0) });

fn version_name(x: &str) -> Symbol {
    Symbol::text(&format!("ctx-{}", x))
}
fn version(depth: u32, x: &str) -> HashTrie<Ty> {
    HashTrie { name: version_name(x), depth, root: cell_at(h::node_name(&version_name(x), "/")) }
}
fn errors_cell(x: &str) -> Cell<i64> {
    cell_at(Symbol::text("errors").call(&Symbol::text(x)))
}

fn check_def(args: &(HashTrie<Ty>, Exp)) -> (Ty, i64) {
    let (trie, e) = args;
    CHECKS.with(|c| c.set(c.get() + 1));
    let found: Vec<(String, Option<Ty>)> = vars_of(e).into_iter().map(|x| {
        let t = h::find(trie, &Symbol::text(&x));
        (x, t)
    }).collect();
    check(&|x| found.iter().find(|(y, _)| y == x).and_then(|(_, t)| *t), e)
}

fn step(before: &Cell<HashTrie<Ty>>, _: &Symbol, xe: &(String, Exp)) -> HashTrie<Ty> {
    let (x, e) = xe;
    let prev = get(before);
    let (t, errs) = memo(Symbol::text(&format!("check-{}", x)), check_def, (prev.clone(), e.clone()));
    put(&errors_cell(x), errs);
    h::add(&prev, version_name(x), &Symbol::text(x), t);
    version(prev.depth, x)
}

struct Run {
    defs: Vec<(String, Exp)>,
    lp: Loop<(String, Exp), HashTrie<Ty>>,
}

fn setup(k: u64, defs: Vec<(String, Exp)>, depth: Option<u32>) -> Run {
    let depth = depth.unwrap_or_else(|| h::depth_for(None, defs.len()));
    let empty = h::empty(Symbol::text("ctx"), depth);
    let items = defs.iter().map(|(x, e)| (Symbol::text(&format!("def-{}", x)), (x.clone(), e.clone()))).collect();
    let lp = Loop::new(Symbol::text("defs"), k, items, empty, step);
    lp.run();
    Run { defs, lp }
}

fn edit(r: &mut Run, j: usize, e: Exp) {
    r.defs[j].1 = e;
    r.lp.replace(j, r.defs[j].clone());
    r.lp.run();
}

// the context after the last definition, and each definition's errors, read through the graph
fn out(r: &Run) {
    let last = get(r.lp.value_after(r.defs.len() - 1));
    let codes: Vec<String> = r
        .defs
        .iter()
        .map(|(x, _)| {
            let t = h::find(&last, &Symbol::text(x)).unwrap_or(TUnknown);
            let errs = get(&errors_cell(x));
            (100 * ty_code(t) + errs).to_string()
        })
        .collect();
    println!("OUT [{}]", codes.join(", "));
}

// ---- from scratch, without Adapton: one pass, the context an association list

fn scratch_check(defs: &[(String, Exp)]) -> i64 {
    let mut ctx: Vec<(String, Ty)> = vec![];
    let mut errs = 0;
    for (x, e) in defs {
        let (t, er) = check(&|y| ctx.iter().rev().find(|(z, _)| z == y).map(|(_, t)| *t), e);
        ctx.push((x.clone(), t));
        errs += er;
    }
    errs
}

fn parse_edits(s: &str) -> Vec<(usize, String)> {
    s.split(',')
        .filter_map(|p| {
            let v: Vec<&str> = p.split(':').collect();
            match v.as_slice() {
                [i, kind] => Some((i.parse().unwrap(), kind.to_string())),
                _ => None,
            }
        })
        .collect()
}

// Only for the generated, fixed-scope workload. Each name denotes exactly one
// earlier step and replacements are closed. Loop writes that step's type.
fn direct_check(e: &Exp) -> (Ty, i64) {
    CHECKS.with(|c| c.set(c.get() + 1));
    let found: Vec<_> = vars_of(e).into_iter().map(|x| {
        let name = loops::value_name(&Symbol::text("defs"), &Symbol::text(&format!("def-{x}")));
        (x, get(&cell_at::<Ty>(name)))
    }).collect();
    check(&|x| found.iter().find(|(y, _)| y == x).map(|(_, t)| *t), e)
}

fn direct_step(_: &Cell<Ty>, _: &Symbol, (x, e): &(String, Exp)) -> Ty {
    let (t, errs) = memo(Symbol::text(&format!("check-{x}")), direct_check, e.clone());
    put(&errors_cell(x), errs);
    t
}

fn shared_step(_: &Cell<Ty>, _: &Symbol, (x, e): &(String, Rc<Exp>)) -> Ty {
    let (t, errs) = memo(Symbol::text(&format!("check-{x}")), |arg: &Rc<Exp>| direct_check(arg), Rc::clone(e));
    put(&errors_cell(x), errs);
    t
}

fn fresh<E: std::borrow::Borrow<Exp>>(defs: &[(String, E)]) -> Vec<i64> {
    let mut env = std::collections::HashMap::with_capacity(defs.len());
    defs.iter().map(|(x, e)| {
        let (t, errors) = check(&|y| env.get(y).copied(), e.borrow());
        env.insert(x.as_str(), t);
        100 * ty_code(t) + errors
    }).collect()
}

enum Study {
    Trie(Run),
    Direct(Vec<(String, Exp)>, Loop<(String, Exp), Ty>),
    Shared(Vec<(String, Rc<Exp>)>, Loop<(String, Rc<Exp>), Ty>),
}

impl Study {
    fn record(&self, start: std::time::Instant) {
        let elapsed = start.elapsed().as_nanos();
        let count = CHECKS.with(|c| c.get());
        let t = std::time::Instant::now();
        let (codes, chunks) = match self {
            Study::Trie(r) => (fresh(&r.defs), r.lp.chunk_count()),
            Study::Direct(defs, lp) => (fresh(defs), lp.chunk_count()),
            Study::Shared(defs, lp) => (fresh(defs), lp.chunk_count()),
        };
        let plain = t.elapsed().as_nanos();
        let mut line = format!("{elapsed} {plain} {count} {chunks} ");
        for (j, code) in codes.iter().enumerate() {
            let x = match self {
                Study::Trie(r) => &r.defs[j].0,
                Study::Direct(defs, _) => &defs[j].0,
                Study::Shared(defs, _) => &defs[j].0,
            };
            let ty = match self {
                Study::Trie(r) => {
                    let ctx = get(r.lp.value_after(codes.len() - 1));
                    h::find(&ctx, &Symbol::text(x)).unwrap()
                }
                Study::Direct(_, lp) => get(lp.value_after(j)),
                Study::Shared(_, lp) => get(lp.value_after(j)),
            };
            assert_eq!(*code, 100 * ty_code(ty) + get(&errors_cell(x)), "{x}");
            use std::fmt::Write;
            write!(line, "{code},").unwrap();
        }
        println!("{line}");
    }
}

fn study(shape: &str, n: usize, k: u64, variant: &str, cycles: usize) {
    assert!(n >= 2 && cycles > 0 && matches!(shape, "small" | "large"));
    set_history_mode(false);
    let defs = program(shape == "large", n);
    let start = std::time::Instant::now();
    let mut run = match variant {
        "direct" => {
            let items = defs.iter().map(|(x, e)| (Symbol::text(&format!("def-{x}")), (x.clone(), e.clone()))).collect();
            let lp = Loop::new(Symbol::text("defs"), k, items, TUnknown, direct_step);
            lp.run();
            Study::Direct(defs, lp)
        }
        "shared" => {
            let defs: Vec<_> = defs.into_iter().map(|(x, e)| (x, Rc::new(e))).collect();
            let items = defs.iter().map(|(x, e)| (Symbol::text(&format!("def-{x}")), (x.clone(), Rc::clone(e)))).collect();
            let lp = Loop::new(Symbol::text("defs"), k, items, TUnknown, shared_step);
            lp.run();
            Study::Shared(defs, lp)
        }
        "trie" | "shallow" => {
            let depth = (variant == "shallow").then(|| h::depth_for(None, defs.len()).saturating_sub(3));
            Study::Trie(setup(k, defs, depth))
        }
        _ => panic!("unknown variant {variant}"),
    };
    run.record(start);
    for i in (0..cycles).flat_map(|_| [0, n / 2, n - 1]) {
        for op in ["same", "new", "orig"] {
            CHECKS.with(|c| c.set(0));
            let e = edit_exp(i, op);
            let start = std::time::Instant::now();
            match &mut run {
                Study::Trie(r) => edit(r, 2*i, e),
                Study::Shared(defs, lp) => {
                    defs[2*i].1 = Rc::new(e);
                    lp.replace(2*i, defs[2*i].clone());
                    lp.run();
                }
                Study::Direct(defs, lp) => {
                    defs[2*i].1 = e;
                    lp.replace(2*i, defs[2*i].clone());
                    lp.run();
                }
            }
            run.record(start);
        }
    }
}

// Source variables carry both a resolved slot and the current spelling.
type Operand = (usize, usize);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Rhs {
    Integer,
    Real,
    Plus(Operand, Operand),
}

fn slot(i: usize) -> Symbol {
    Symbol::text(&format!("slot{i}"))
}

fn read_operand((i, spelling): Operand) -> Ty {
    let dest = loops::value_name(&Symbol::text("rename"), &slot(i));
    let (actual, code) = get(&cell_at::<(usize, i64)>(dest));
    assert_eq!(actual, spelling, "stale spelling");
    if code >= 100 { TFloat } else { TInt }
}

fn check_rhs(rhs: &Rhs) -> i64 {
    CHECKS.with(|c| c.set(c.get() + 1));
    match *rhs {
        Rhs::Integer => 0,
        Rhs::Real => 100,
        Rhs::Plus(a, b) => {
            let left = read_operand(a);
            let right = read_operand(b);
            check(&|x| Some(if x == "l" { left } else { right }),
                  &bin("+", Var("l".into()), Var("r".into()))).1
        }
    }
}

fn rename_step(_: &Cell<(usize, i64)>, s: &Symbol, input: &(usize, Rhs)) -> (usize, i64) {
    (input.0, memo(s.tag("check"), check_rhs, input.1))
}

fn rename(spec: &str, k: u64, edits: &str, output: &str) {
    use std::time::Instant;
    let perf = output == "-";
    set_history_mode(!perf);
    let operand = |s: &str| {
        let i: usize = s.parse().unwrap();
        (i, i + 1)
    };
    let mut defs: Vec<_> = spec.split(',').enumerate().map(|(i, term)| {
        let rhs = match term {
            "I" => Rhs::Integer,
            "F" => Rhs::Real,
            _ => {
                let (a, b) = term.split_once('.').unwrap();
                Rhs::Plus(operand(a), operand(b))
            }
        };
        (i + 1, rhs)
    }).collect();
    let start = Instant::now();
    let items = defs.iter().enumerate().map(|(i, d)| (slot(i), *d)).collect();
    let mut lp = Loop::new(Symbol::text("rename"), k, items, (0, 0), rename_step);
    for (turn, edit) in std::iter::once(None).chain(edits.split(',').map(Some)).enumerate() {
        let mut repair = start;
        let mut rewrite = 0;
        if let Some(index) = edit {
            CHECKS.with(|c| c.set(0));
            let t = Instant::now();
            let target: usize = index.parse().unwrap();
            let old = defs[target].0;
            let fresh = defs.len() + turn;
            let update = |(i, x)| (i, if x == old { fresh } else { x });
            let mut changed = Vec::new();
            for (j, (x, rhs)) in defs.iter_mut().enumerate() {
                let body = match *rhs {
                    Rhs::Plus(a, b) => Rhs::Plus(update(a), update(b)),
                    other => other,
                };
                if target == j || body != *rhs {
                    if target == j { *x = fresh; }
                    *rhs = body;
                    changed.push(j);
                }
            }
            repair = Instant::now();
            rewrite = repair.duration_since(t).as_nanos();
            for j in changed { lp.replace(j, defs[j]); }
        }
        lp.run();
        let elapsed = repair.elapsed().as_nanos();
        if perf {
            let t = Instant::now();
            let mut env = std::collections::HashMap::with_capacity(defs.len());
            let codes: Vec<_> = defs.iter().map(|(name, rhs)| {
                let (ty, errors) = match *rhs {
                    Rhs::Integer => (TInt, 0),
                    Rhs::Real => (TFloat, 0),
                    Rhs::Plus((_, a), (_, b)) => {
                        let (left, right) = (env[&a], env[&b]);
                        check(&|x| Some(if x == "l" { left } else { right }),
                              &bin("+", Var("l".into()), Var("r".into())))
                    }
                };
                env.insert(*name, ty);
                100 * ty_code(ty) + errors
            }).collect();
            let plain = t.elapsed().as_nanos();
            for (i, code) in codes.iter().enumerate() {
                assert_eq!(*code, get(lp.value_after(i)).1);
            }
            println!("TIME {rewrite} {elapsed} {plain} {}", CHECKS.with(|c| c.get()));
        }
        let mut row = Vec::new();
        for (i, (name, rhs)) in defs.iter().enumerate() {
            let (x, code) = get(lp.value_after(i));
            assert_eq!(x, *name);
            let (a, b) = match rhs {
                Rhs::Plus(a, b) => (a.1, b.1),
                _ => (0, 0),
            };
            row.push(format!("{x},{a},{b},{code}"));
        }
        println!("OUT [{}]", row.join(","));
    }
    if !perf { std::fs::write(output, history::into_json(&history())).unwrap(); }
}

// The fixture reads only x. Its binder and type travel together (SCOPE.md).
type Scope = ((u64, u64), (u64, u64, u64, u64));

fn scope_step(before: &Cell<Scope>, _: &Symbol, &tag: &u64) -> Scope {
    let (ctx @ (id, ty), _) = get(before);
    let cost = u64::from(ty != 1);
    match tag {
        0 | 7 => (ctx, (tag, 0, 0, 0)),
        1 | 2 => ((tag, 1), (tag, 0, 0, 0)),
        3 => ((2, 2), (tag, 0, 0, 100)),
        4 => (ctx, (tag, id, id, 2 * cost)),
        5 => ((3, 1), (tag, id, 0, cost)),
        6 => (ctx, (tag, id, 0, if id == 0 { 301 } else { (ty - 1) * 100 })),
        _ => panic!("invalid scope tag"),
    }
}

fn scope(spec: &str, k: u64, output: &str) {
    set_history_mode(true);
    let tags = |s: &str| s.bytes().map(|c| u64::from(c - b'0')).collect::<Vec<_>>();
    let mut defs = tags(spec.split(',').next().unwrap());
    let items = defs.iter().enumerate().map(|(i, &d)| (slot(i), d)).collect();
    let mut lp = Loop::new(Symbol::text("scope"), k, items, Scope::default(), scope_step);
    for state in spec.split(',') {
        for (i, tag) in tags(state).into_iter().enumerate() {
            if defs[i] != tag {
                lp.replace(i, tag);
                defs[i] = tag;
            }
        }
        lp.run();
        let mut row = Vec::new();
        for i in 0..defs.len() {
            let (_, (tag, a, b, code)) = get(lp.value_after(i));
            row.extend([tag, a, b, code]);
        }
        println!("OUT {row:?}");
    }
    std::fs::write(output, history::into_json(&history())).unwrap();
}

#[path = "typecheck/grid.rs"]
mod grid;
fn run() {
    let a: Vec<String> = std::env::args().collect();
    match a[1].as_str() {
        "grid" => grid::run(&a[2], &a[3]),
        "scope" => scope(&a[2], a[3].parse().unwrap(), &a[4]),
        "rename" => rename(&a[2], a[3].parse().unwrap(), &a[4], &a[5]),
        "study" => study(&a[2], a[3].parse().unwrap(), a[4].parse().unwrap(), &a[5], a.get(6).map_or(1, |s| s.parse().unwrap())),
        "history" => {
            let large = a[3] == "large";
            let (n, k): (usize, u64) = (a[4].parse().unwrap(), a[5].parse().unwrap());
            set_history_mode(true);
            let mut r = setup(k, program(large, n), None);
            out(&r);
            for (i, kind) in parse_edits(&a[6]) {
                edit(&mut r, 2 * i, edit_exp(i, &kind));
                out(&r);
            }
            std::fs::write(&a[7], history::into_json(&history())).expect("the history file");
        }
        "bench" => {
            let shape = a[2].as_str();
            let (n, k): (usize, u64) = (a[3].parse().unwrap(), a[4].parse().unwrap());
            let depth: Option<u32> = a.get(5).map(|d| d.parse().unwrap());
            set_history_mode(false);
            let defs = program(shape == "large", n);
            let t0 = std::time::Instant::now();
            let mut r = setup(k, defs, depth);
            let build = t0.elapsed().as_micros();
            for (i, kind) in [0, n / 2, n - 1].into_iter().flat_map(|i| ["same", "new", "orig"].map(|kd| (i, kd))) {
                CHECKS.with(|c| c.set(0));
                let t0 = std::time::Instant::now();
                edit(&mut r, 2 * i, edit_exp(i, kind));
                let repair = t0.elapsed().as_micros();
                let rechecked = CHECKS.with(|c| c.get());
                let t0 = std::time::Instant::now();
                std::hint::black_box(scratch_check(std::hint::black_box(&r.defs)));
                let scr = t0.elapsed().as_micros();
                println!(
                    "{{\"shape\": \"{}\", \"defs\": {}, \"k\": {}, \"depth\": {}, \"chunks\": {}, \"edit\": \"{}:{}\", \"build_us\": {}, \"rechecked\": {}, \"repair_us\": {}, \"scratch_us\": {}}}",
                    shape,
                    2 * n,
                    k,
                    depth.unwrap_or_else(|| h::depth_for(None, 2 * n)),
                    r.lp.chunk_count(),
                    i,
                    kind,
                    build,
                    rechecked,
                    repair,
                    scr
                );
            }
        }
        m => panic!("typecheck: no mode {}", m),
    }
}

fn main() {
    // (the graph's recursion runs deep: a big stack, as the merge sort's driver uses)
    std::thread::Builder::new().stack_size(1 << 30).spawn(run).unwrap().join().unwrap();
}
