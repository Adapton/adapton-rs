//! General and Bespoke from Report 027. One edit and one complete answer per step.
use adapton_rs::{hash_trie as ht, *};
use std::{hint::black_box, rc::Rc, time::Instant};
fn label(s: &str) -> Symbol {
    Symbol::text(s)
}
fn chunks(names: &[Symbol], k: u64) -> (Vec<(usize, usize)>, Vec<(usize, usize)>) {
    let mut cuts: Vec<_> = names
        .iter()
        .enumerate()
        .filter(|(i, s)| *i == 0 || s.whole_level() >= k)
        .map(|(i, _)| i)
        .collect();
    cuts.push(names.len());
    let ranges: Vec<_> = cuts.windows(2).map(|x| (x[0], x[1])).collect();
    let mut owners = vec![(0, 0); names.len()];
    for (j, &(a, b)) in ranges.iter().enumerate() {
        for i in a..b {
            owners[i] = (j, i - a)
        }
    }
    (ranges, owners)
}
struct Trial {
    n: usize,
    k: u64,
    seed: u32,
    inc: bool,
    check: bool,
}
impl Trial {
    fn run<S>(
        &self,
        build: impl FnOnce() -> S,
        mut ask: impl FnMut(&mut S, usize),
        mut verify: impl FnMut(&S, usize),
    ) {
        set_mode(Mode::Timing);
        let mut times = [0u128; 129];
        let start = Instant::now();
        let mut state = build();
        for i in 0..129 {
            ask(&mut state, i);
            times[i] = start.elapsed().as_nanos();
            if self.check { verify(&state, i) }
        }
        if !self.check { println!("{:?}", times) }
    }
}

fn main() {
    let a: Vec<_> = std::env::args().collect();
    assert_eq!(a.len(), 7, "scope WIDTH N K SEED CLIENT MODE");
    let width = a[1].parse().unwrap();
    assert!(matches!(width, 1 | 8));
    assert!(matches!(a[5].as_str(), "general" | "bespoke" | "peer" | "incremental" | "fresh"));
    assert!(matches!(a[6].as_str(), "check" | "time"));
    let t = Trial {
        n: a[2].parse().unwrap(),
        k: a[3].parse().unwrap(),
        seed: a[4].parse().unwrap(),
        inc: matches!(a[5].as_str(), "general" | "bespoke"),
        check: a[6] == "check",
    };
    scope(&t, width, a[5]=="general");
}
// Scope analysis. Positive values identify Int binders, negative values Bool.
type Lines = (usize, Rc<Vec<(usize, u8)>>, usize);
type Slots = (Cell<Lines>, Cell<Rc<Vec<i32>>>, Rc<Vec<Symbol>>);
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Env {
    Direct(Vec<Cell<i32>>),
    General(ht::HashTrie<i32>),
}
fn scan<B: std::ops::Deref<Target = Vec<(usize, u8)>>>((start, body, omit): &(usize, B, usize), read: impl Fn(usize) -> i32) -> ([i32; 8], u16, Vec<i32>) {
    let mut local = [0; 8];
    let mut mask = 0;
    let results = body
        .iter()
        .enumerate()
        .map(|(j, &(k, op))| {
            let i = start + j;
            if i == *omit {
                return 0;
            }
            if op == 0 {
                if local[k] == 0 {
                    local[k] = read(k)
                }
                local[k]
            } else {
                mask |= 1 << k;
                local[k] = if op == 1 {
                    i as i32 + 1
                } else {
                    -(i as i32) - 1
                };
                0
            }
        })
        .collect();
    (local, mask, results)
}
fn scope_step(before: &Cell<Env>, s: &Symbol, (input, out, names): &Slots) -> Env {
    let lines = get(input);
    let env = get(before);
    counters::add("work", lines.1.len() as u64);
    let (local, mask, results) = scan(&lines, |i| match &env {
        Env::Direct(a) => get(&a[i]),
        Env::General(h) => ht::find(h, &names[i]).unwrap(),
    });
    put(out, Rc::new(results));
    if mask == 0 {
        return env;
    }
    match env {
        Env::Direct(mut a) => {
            for (i, key) in names.iter().enumerate() {
                if mask & (1 << i) != 0 {
                    a[i] = cell(s.call(key), local[i])
                }
            }
            Env::Direct(a)
        }
        Env::General(h) => {
            use ht::Node::*;
            let name = s.tag("context");
            let Branch(mut n, l, r) = get(&h.root) else {
                unreachable!()
            };
            let mut batch = |side, old| {
                let changes = || {
                    names
                        .iter()
                        .enumerate()
                        .filter(|(i, key)| mask & (1 << i) != 0 && ht::bit(key, 0) == side)
                };
                if changes().next().is_none() {
                    return old;
                }
                let Leaf(count, mut xs) = get(&old) else {
                    unreachable!()
                };
                for (i, key) in changes() {
                    match xs.binary_search_by(|(k, _)| k.cmp(key)) {
                        Ok(p) => xs[p].1 = local[i],
                        Err(p) => xs.insert(p, (key.clone(), local[i])),
                    }
                }
                n += xs.len() - count;
                cell(
                    ht::node_name(&name, if side == 0 { "/0" } else { "/1" }),
                    Leaf(xs.len(), xs),
                )
            };
            let l = batch(0, l);
            let r = batch(1, r);
            let root = cell(ht::node_name(&name, "/"), Branch(n, l, r));
            Env::General(ht::HashTrie {
                name,
                depth: 1,
                root,
            })
        }
    }
}
fn scope(t: &Trial, width: usize, general: bool) {
    let mut rng = random::FastRandIter::new(None, t.seed);
    let mut rand = |n| rng.next().unwrap() as usize % n;
    let program: Vec<_> = (0..t.n)
        .map(|i| {
            if i < 8 {
                (i % width, 1u8)
            } else {
                let key = rand(8) % width;
                let op = if rand(8) == 0 { 1 + rand(2) as u8 } else { 0 };
                (key, op)
            }
        })
        .collect();
    let candidates: Vec<_> = (8..t.n).filter(|i| program[*i].1 != 0).collect();
    let ids: Vec<_> = (0..64)
        .map(|_| candidates[rand(candidates.len())])
        .collect();
    let names = Rc::new(
        (0..width)
            .map(|i| label(&format!("x{i}")))
            .collect::<Vec<_>>(),
    );
    let lines: Vec<_> = (1..=t.n).map(|i| label(&format!("L{i}"))).collect();
    let (ranges, owner) = chunks(&lines, t.k);
    let parts: Vec<_> = ranges
        .iter()
        .map(|&(a, b)| (a, Rc::new(program[a..b].to_vec()), usize::MAX))
        .collect();
    let omit = |i: usize| if i % 2 == 1 { ids[i / 2] } else { usize::MAX };
    let oracle = |i| {
        let mut env = [0; 8];
        program
            .iter()
            .enumerate()
            .map(|(p, &(key, op))| {
                if p == omit(i) {
                    0
                } else if op == 0 {
                    env[key]
                } else {
                    env[key] = (p as i32 + 1) * if op == 1 { 1 } else { -1 };
                    0
                }
            })
            .collect::<Vec<_>>()
    };
    if std::env::args().nth(5).unwrap()=="incremental" {
        use incremental::{Incr, IncrState};
        fn tree(xs: &[Incr<Arc<Results>>]) -> Incr<Arc<Results>> {
            if xs.len() == 1 { return xs[0].clone(); }
            let (left, right) = xs.split_at(xs.len()/2);
            tree(left).map2(&tree(right), |a,b| Arc::new(Results::Both(a.clone(), b.clone())))
        }
        t.run(
            || {
                let state = IncrState::new_with_height(4 * parts.len() + 32);
                let mut env = state.constant([0i32; 8]);
                let mut vars = Vec::new();
                let mut outputs = Vec::new();
                for part in &parts {
                    let input = state.var(part.clone());
                    let checked = input.map2(&env, |lines, prior| {
                        let mut next = *prior;
                        let (local, mask, result) = scan(lines, |key| prior[key]);
                        for j in 0..8 {
                            if mask & (1 << j) != 0 { next[j] = local[j]; }
                        }
                        (next, Arc::new(result))
                    });
                    vars.push(input);
                    env = checked.map(|pair| pair.0);
                    outputs.push(checked.map(|pair| Arc::new(Results::Leaf(pair.1.clone()))));
                }
                let observer = tree(&outputs).observe();
                (state, vars, observer, None)
            },
            |(state, vars, observer, out), i| {
                if i > 0 {
                    let j = owner[ids[(i - 1) / 2]].0;
                    let mut x = parts[j].clone();
                    x.2 = omit(i);
                    vars[j].set(x);
                }
                state.stabilise();
                *out = Some(observer.value());
            },
            |(_, _, _, out), i| {
                let mut values = Vec::new();
                out.as_ref().unwrap().read(&mut values);
                assert_eq!(values, oracle(i));
            },
        );
        return;
    }
    if std::env::args().nth(5).unwrap()=="peer" {
        // Salsa inputs must be Send + Sync. Prepare the same immutable chunks
        // with Arc in place of Rc, outside setup as for the other clients.
        let parts: Vec<_> = ranges.iter()
            .map(|&(a,b)| (a, Arc::new(program[a..b].to_vec()), usize::MAX))
            .collect();
        t.run(
            || {
                let db=Db::default();
                let mut blocks=Vec::new();
                for (a,body,x) in &parts {
                    blocks.push(BlockInput::new(&db,*a,body.clone(),*x,blocks.last().copied()));
                }
                let p=Program::new(&db,blocks.clone());
                (db,blocks,p,None)
            },
            |(db,blocks,p,out),i| {
                if i>0 {blocks[owner[ids[(i-1)/2]].0].set_omit(db).to(omit(i));}
                *out=Some(demand_range(db,*p,0,blocks.len()));
            },
            |(_,_,_,out),i| {
                let mut values=Vec::new();
                out.as_ref().unwrap().read(&mut values);
                assert_eq!(values,oracle(i));
            },
        );
        return;
    }
    if t.inc {
        t.run(
            || {
                let init = if general {
                    Env::General(ht::empty(label("context0"), 1))
                } else {
                    Env::Direct(names.iter().map(|k| cell(k.clone(), 0)).collect())
                };
                let slots: Vec<Slots> = parts
                    .iter()
                    .map(|x| {
                        (
                            cell(lines[x.0].tag("src"), x.clone()),
                            cell_at(lines[x.0].tag("out")),
                            names.clone(),
                        )
                    })
                    .collect();
                let lp = loops::Loop::new(
                    label("scope"),
                    0,
                    parts
                        .iter()
                        .zip(&slots)
                        .map(|(x, p)| (lines[x.0].clone(), p.clone()))
                        .collect(),
                    init,
                    scope_step,
                );
                (slots, lp)
            },
            |(slots, lp), i| {
                if i > 0 {
                    let j = owner[ids[(i - 1) / 2]].0;
                    let mut x = parts[j].clone();
                    x.2 = omit(i);
                    poke(&slots[j].0, x)
                }
                black_box(lp.run());
            },
            |(slots, _), i| {
                assert_eq!(
                    slots
                        .iter()
                        .flat_map(|p| peek(&p.1).unwrap().as_ref().clone())
                        .collect::<Vec<_>>(),
                    oracle(i)
                )
            },
        )
    } else {
        t.run(
            || vec![Vec::new(); parts.len()],
            |out, i| {
                let mut env = [0; 8];
                for (j, x) in parts.iter().enumerate() {
                    let mut input = x.clone();
                    input.2 = omit(i);
                    let (a, mask, r) = scan(&input, |key| env[key]);
                    for u in 0..width {
                        if mask & (1 << u) != 0 {
                            env[u] = a[u]
                        }
                    }
                    out[j] = r
                }
                black_box(out);
            },
            |out, i| assert_eq!(out.concat(), oracle(i)),
        )
    }
}
use salsa::Setter;
use std::sync::Arc;
#[salsa::db]
#[derive(Clone, Default)]
struct Db { storage: salsa::Storage<Self> }
#[salsa::db]
impl salsa::Database for Db {}
#[salsa::input]
struct BlockInput {
    start: usize,
    #[returns(ref)]
    body: Arc<Vec<(usize,u8)>>,
    omit: usize,
    prev: Option<BlockInput>,
}
#[salsa::input]
struct Program {
    #[returns(ref)]
    blocks: Vec<BlockInput>,
}
type Checked = ([i32;8],Arc<Vec<i32>>);
#[salsa::tracked(returns(clone))]
fn checked(db:&dyn salsa::Database, block:BlockInput) -> Checked {
    let mut env = block.prev(db).map(|p| exported(db,p)).unwrap_or([0;8]);
    let lines=(*block.start(db),block.body(db).clone(),*block.omit(db));
    let (local,mask,output)=scan(&lines,|key| env[key]);
    for j in 0..8 { if mask & (1<<j)!=0 {env[j]=local[j];} }
    (env,Arc::new(output))
}
#[salsa::tracked(returns(clone))]
fn exported(db:&dyn salsa::Database, block:BlockInput) -> [i32;8] {
    checked(db,block).0
}
// Like Loop.run, one root makes all result chunks current.
#[derive(Debug,Clone,PartialEq,Eq)]
enum Results { Leaf(Arc<Vec<i32>>), Both(Arc<Results>, Arc<Results>) }
impl Results {
    fn read(&self,out:&mut Vec<i32>) {
        match self {
            Results::Leaf(v)=>out.extend_from_slice(v),
            Results::Both(l,r)=>{l.read(out);r.read(out);}
        }
    }
}
#[salsa::tracked(returns(clone))]
fn demand_range(db:&dyn salsa::Database, p:Program, a:usize,b:usize) -> Arc<Results> {
    if b-a==1 { Arc::new(Results::Leaf(checked(db,p.blocks(db)[a]).1)) }
    else {
        let mid=(a+b)/2;
        Arc::new(Results::Both(demand_range(db,p,a,mid),demand_range(db,p,mid,b)))
    }
}
