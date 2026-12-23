//! Report 027 deferred first chunk and filtered prefix at a live rank.
mod first;
mod rank;
use std::sync::Arc;
use salsa::Setter;
use adapton_rs::{
    level_tree as lt,
    level_tree::{ChunkCell, ChunkList, LevelTree::*, OutChunk, Tree},
    list_tree as ls, *,
};
use std::{hint::black_box, rc::Rc, time::Instant};
fn sym(i: usize) -> Symbol {
    Symbol::nat(i as u64)
}
fn label(s: &str) -> Symbol {
    Symbol::text(s)
}
fn schedule(n: usize, seed: u32) -> Vec<usize> {
    let mut rng = random::FastRandIter::new(None, seed + 71);
    let mut ids: Vec<_> = (0..n).collect();
    for i in 0..128 {
        let j = i + (rng.next().unwrap() as usize) % (n - i);
        ids.swap(i, j)
    }
    ids
}
// Leave prepared input, cut selection and peer adapters unchanged.
type RawKey = (u64, usize, bool);
mod packed;
use packed::Key;
#[derive(Clone, Debug, Eq, PartialEq, Hash)]
struct Patch(usize, u64, Option<Rc<Patch>>);
type Leaf = (Rc<Vec<u64>>, Option<Rc<Patch>>);
// Newest patch wins. Walk the original leaf without cloning its values.
fn visit_values(b: &Leaf, mut emit: impl FnMut(usize, u64)) {
    let Some(head) = b.1.as_deref() else {
        for (i, &v) in b.0.iter().enumerate() { emit(i, v); }
        return;
    };
    if head.2.is_none() {
        for (j, &x) in b.0[..head.0].iter().enumerate() { emit(j, x); }
        emit(head.0, head.1);
        let next = head.0 + 1;
        for (j, &x) in b.0[next..].iter().enumerate() { emit(next + j, x); }
        return;
    }
    let mut edits = vec![];
    let mut p = Some(head);
    while let Some(e) = p {
        edits.push((e.0, e.1));
        p = e.2.as_deref();
    }
    edits.sort_by_key(|e| e.0);
    edits.dedup_by_key(|e| e.0);
    let mut start = 0;
    for (i, v) in edits {
        for (j, &x) in b.0[start..i].iter().enumerate() { emit(start + j, x); }
        emit(i, v);
        start = i + 1;
    }
    for (j, &x) in b.0[start..].iter().enumerate() { emit(start + j, x); }
}

#[test]
fn newest_wins_without_changing_base() {
    let base = Rc::new(vec![8, 2, 5, 9]);
    let mut leaf = (base.clone(), None);
    for (i, x) in [(0, 4), (3, 7), (0, 3)] {
        leaf.1 = Some(Rc::new(Patch(i, x, leaf.1.take())));
    }
    let mut a = Vec::new();
    visit_values(&leaf, |i, x| { assert_eq!(i, a.len()); a.push(x); });
    assert_eq!(a, [3, 2, 5, 7]);
    assert_eq!(*base, [8, 2, 5, 9]);
}

fn input_tree<X: Data>(xs: &[(Symbol, Tree<X>)], balance: bool) -> Tree<X> {
    let n = xs.len();
    if n == 1 {
        return xs[0].1.clone();
    }
    let m = if balance { 1.max(n / 3) } else { 1 };
    let cut = (m..=n - m)
        .max_by_key(|&j| (xs[j].0.level(), if balance { j } else { n - j }))
        .unwrap();
    let symbol = xs[cut].0.clone();
    cell(
        symbol.tag("gap"),
        Binary {
            symbol: symbol.clone(),
            level: symbol.level(),
            left: input_tree(&xs[..cut], balance),
            right: input_tree(&xs[cut..], balance),
        },
    )
}

fn prefix(a:&[u64], cuts:&[u64], rank:usize)->Vec<u64>{
    let mut x=a.to_vec();
    let pivot=*x.select_nth_unstable(rank-1).1;
    let end=cuts.iter().copied().filter(|&c|c>pivot).min().unwrap_or(u64::MAX);
    let mut m=rank;
    for j in rank..x.len(){
        if x[j]<end { x[m]=x[j]; m+=1; }
    }
    x.truncate(m);
    x.sort_unstable();
    x
}
// Both peers merge stable packed (key,slot) runs under the same bound.
type Run=Arc<Vec<u64>>;
type Input=(Run,Option<Arc<Delta>>);
#[derive(Clone,Debug,Eq,PartialEq)]
struct Delta(usize,u64,Option<Arc<Delta>>);
fn project(input:&Input,limit:u64)->Run {
    let mut a=(*input.0).clone();
    let mut edits=input.1.as_ref();
    // The schedule replaces each position at most once.
    while let Some(p)=edits {a[p.0]=p.1; edits=p.2.as_ref();}
    a.retain(|x|*x<limit);
    a.sort_unstable();
    Arc::new(a)
}
fn merge(a:&Run,b:&Run)->Run {
    if a.is_empty(){return b.clone()}
    if b.is_empty(){return a.clone()}
    let mut out=Vec::with_capacity(a.len()+b.len());
    let (mut i,mut j)=(0,0);
    while i<a.len()&&j<b.len(){
        if a[i]<b[j]{out.push(a[i]);i+=1}else{out.push(b[j]);j+=1}
    }
    out.extend_from_slice(&a[i..]);out.extend_from_slice(&b[j..]);
    Arc::new(out)
}
fn take(a:&Run,cuts:&Run,rank:usize)->Run {
    let stop=cuts.iter().copied().filter(|&x|x>a[rank-1]).min().unwrap_or(u64::MAX);
    let m=a.partition_point(|&x|x<stop);
    if m==a.len(){a.clone()}else{Arc::new(a[..m].to_vec())}
}
#[salsa::db]
#[derive(Default,Clone)]
struct Db {storage:salsa::Storage<Self>}
#[salsa::db]
impl salsa::Database for Db {}
#[salsa::input]
struct Block { #[returns(ref)] value: Input }
#[salsa::input]
struct Plan {
    #[returns(ref)] blocks:Vec<Block>,
    #[returns(ref)] shape:Vec<(usize,usize)>,
    #[returns(ref)] cuts:Run,
}
#[salsa::tracked(returns(clone))]
fn sorted_run(db:&dyn salsa::Database,p:Plan,node:usize,limit:u64)->Run{
    let (l,r)=p.shape(db)[node];
    if l==r {project(p.blocks(db)[l].value(db),limit)}
    else {merge(&sorted_run(db,p,l,limit),&sorted_run(db,p,r,limit))}
}
#[salsa::tracked(returns(clone))]
fn demand(db:&dyn salsa::Database,p:Plan,rank:usize,limit:u64,backup:u64)->Run{
    let root=p.shape(db).len()-1;
    let mut run=sorted_run(db,p,root,limit);
    if run.len()<rank {run=sorted_run(db,p,root,backup)}
    take(&run,p.cuts(db),rank)
}
fn shape(names:&[Symbol],starts:&[usize],base:usize,out:&mut Vec<(usize,usize)>)->usize {
    let n=starts.len();
    let pair=if n==1{(base,base)}else{
        let m=1.max(n/3);
        let j=(m..=n-m).max_by_key(|&i|(names[starts[i]].level(),i)).unwrap();
        (shape(names,&starts[..j],base,out),shape(names,&starts[j..],base+j,out))
    };
    out.push(pair);out.len()-1
}
struct Work {
    names:Vec<Symbol>, raw:Vec<RawKey>, packed:Vec<u64>, cuts:Run,
    edits:Vec<(usize,u64)>, rank:usize,k:u64,check:bool,
}
impl Work {
    fn run<T>(&self,build:impl FnOnce()->T,mut step:impl FnMut(&mut T,Option<(usize,u64)>),read:impl Fn(&T)->Vec<u64>){
        let mut a=self.packed.clone();
        let mut times=[0;129];
        let start=Instant::now();
        let mut state=build();
        for i in 0..129 {
            let edit=if i==0{None}else{Some(self.edits[i-1])};
            step(&mut state,edit);
            times[i]=start.elapsed().as_nanos();
            if self.check {
                if let Some((p,x))=edit {a[p]=x*a.len() as u64+p as u64;}
                let mut expected=a.clone();expected.sort_unstable();
                let end=self.cuts.iter().copied().filter(|&c|c>expected[self.rank-1]).min().unwrap_or(u64::MAX);
                expected.retain(|&x|x<end);
                assert_eq!(read(&state),expected,"demand {i}");
            }
        }
        println!("{times:?}");
    }
    fn layout(&self)->(Vec<usize>,Vec<u32>,RawKey,RawKey){
        let mut starts=vec![0];let mut owner=vec![0u32;self.raw.len()];
        let mut lo=(u64::MAX,usize::MAX,false);let mut hi=lo;
        let pivot=if self.rank==1{0}else{*self.packed.clone().select_nth_unstable(self.rank-1).1};
        for (i,s) in self.names.iter().enumerate(){
            if s.whole_level()>=self.k {
                if i>0 { starts.push(i); }
                let v=self.raw[i];
                if self.rank==1 {
                    if v<lo {hi=lo;lo=v} else if v<hi {hi=v}
                } else if s.whole_level()>self.k && self.packed[i]>pivot {lo=lo.min(v)}
            }
            owner[i]=(starts.len()-1) as u32;
        }
        (starts,owner,lo,hi)
    }
    fn peers(&self)->(Vec<usize>,Vec<u32>,Vec<Input>,Vec<(usize,usize)>,u64,u64){
        let (starts,owner,lo,hi)=self.layout();
        let mut tree=vec![];shape(&self.names,&starts,0,&mut tree);
        let inputs=starts.iter().enumerate().map(|(j,&a)|{
            let b=starts.get(j+1).copied().unwrap_or(self.raw.len());
            (Arc::new(self.packed[a..b].to_vec()),None)
        }).collect();
        let pack=|x:RawKey|if x.0==u64::MAX{u64::MAX}else{x.0*self.raw.len() as u64+x.1 as u64};
        (starts,owner,inputs,tree,pack(lo),pack(hi))
    }
    fn measure(&self,client:&str){
        let n=self.raw.len() as u64;
        let rank=self.rank;
        let patch=|inputs:&mut Vec<Input>,j:usize,offset:usize,p:usize,x:u64|{
            let tail=inputs[j].1.take();
            inputs[j].1=Some(Arc::new(Delta(offset,x*n+p as u64,tail)));
            inputs[j].clone()
        };
        match client {
            "fresh"=>{let initial=self.packed.clone(); self.run(||(initial,vec![]),|(a,out),e|{
                if let Some((p,x))=e{a[p]=x*n+p as u64;}
                *out=black_box(prefix(a,&self.cuts,rank));
            },|(_,out)|out.clone())},
            "adapton"=>self.run(||{
                let (starts,owner,lo,hi)=self.layout();
                let leaves:Vec<_>=starts.iter().enumerate().map(|(j,&a)|{
                    let b=starts.get(j+1).copied().unwrap_or(n as usize);
                    let s=self.names[a].clone();
                    let element=(Rc::new(self.raw[a..b].iter().map(|x|x.0).collect()),None);
                    (s.clone(),cell(s.tag("leaf"),Element{symbol:s,element}))
                }).collect();
                let tree=input_tree(&leaves,true);
                ls::make_nil::<Key>();
                let root=if rank==1 {thunk(label("sorted"),first::sorted,(tree,(Key::cut(lo),Key::cut(hi))))}
                    else{thunk(label("sorted"),rank::sorted,(tree,self.k,rank,(lo.0,lo.1)))};
                (starts,owner,leaves,root)
            },|(starts,owner,leaves,root),e|{
                if let Some((p,x))=e{
                    let j=owner[p] as usize;
                    let c=&leaves[j].1;
                    let Element{symbol,element:(base,prev)}=peek(c).unwrap() else{unreachable!()};
                    put(c,Element{symbol,element:(base,Some(Rc::new(Patch(p-starts[j],x,prev))))});
                }
                black_box(force(root));
            },|(_,_,_,root)|ls::peek_out_vals(&peek_thunk(root).unwrap()).iter().map(|x|x.key()*n+x.slot() as u64).collect()),
            "salsa"=>self.run(||{
                let (starts,owner,inputs,tree,lo,hi)=self.peers();
                let db=Db::default();
                let blocks:Vec<_>=inputs.iter().map(|x|Block::new(&db,x.clone())).collect();
                let plan=Plan::new(&db,blocks.clone(),tree,self.cuts.clone());
                (db,plan,starts,owner,inputs,blocks,lo,hi,None)
            },|(db,plan,starts,owner,inputs,blocks,lo,hi,out),e|{
                if let Some((p,x))=e{
                    let j=owner[p] as usize;
                    blocks[j].set_value(db).to(patch(inputs,j,p-starts[j],p,x));
                }
                *out=Some(demand(db,*plan,rank,*lo,*hi));
            },|s|s.8.as_ref().unwrap().as_ref().clone()),
            "incremental"=>self.run(||{
                use incremental::{Incr,IncrState};
                let (starts,owner,inputs,tree,lo,hi)=self.peers();
                let state=IncrState::new_with_height(1024);
                let vars=Rc::new(inputs.iter().map(|x|state.var(x.clone())).collect::<Vec<_>>());
                let handles=vars.clone();
                let build=move |limit:u64|{
                    let mut nodes:Vec<Incr<Run>>=Vec::new();
                    for &(l,r) in &tree{
                        let node=if l==r {handles[l].map(move |a|project(a,limit))}
                            else{nodes[l].map2(&nodes[r],merge)};
                        nodes.push(node)
                    }
                    nodes.pop().unwrap()
                };
                let primary=build(lo);
                let cuts=self.cuts.clone();
                let answer=primary.map(move |a|if a.len()>=rank{Some(take(a,&cuts,rank))}else{None});
                let observer=answer.observe();
                let mut fallback=None;
                let backup=move ||fallback.get_or_insert_with(||build(hi)).clone();
                (state,vars,starts,owner,inputs,observer,backup,None)
            },|(state,vars,starts,owner,inputs,obs,backup,out),e|{
                if let Some((p,x))=e{
                    let j=owner[p] as usize;
                    vars[j].set(patch(inputs,j,p-starts[j],p,x));
                }
                state.stabilise();
                *out=Some(obs.value().unwrap_or_else(||{
                    let alt=backup().observe();state.stabilise();take(&alt.value(),&self.cuts,rank)
                }));
            },|s|s.7.as_ref().unwrap().as_ref().clone()),
            _=>panic!("unknown client")
        }
    }
}
fn main(){
    let args:Vec<_>=std::env::args().collect();
    let seed:u32=args[1].parse().unwrap();
    let n=100000usize;
    let (k,rank)=match args[2].as_str(){"first"=>(10,1),"10"=>(9,n/10),_=>panic!()};
    let names:Vec<_>=(1..=n).map(sym).collect();
    let raw:Vec<RawKey>=random::generate_random_input(seed,n as u32).into_iter().map(|(i,x)|(x,i as usize-1,false)).collect();
    let packed:Vec<_>=raw.iter().map(|x|x.0*n as u64+x.1 as u64).collect();
    let cuts=Arc::new((0..n).filter(|&i|names[i].whole_level()>=k).map(|i|packed[i]).collect());
    let edits=schedule(n,seed).into_iter().zip(random::FastRandIter::new(Some(128),seed+107))
        .map(|(p,x)|(p,x as u64%(137*n as u64))).collect();
    set_mode(Mode::Timing);
    Work{names,raw,packed,cuts,edits,rank,k,check:args[4]=="check"}.measure(&args[3]);
}
