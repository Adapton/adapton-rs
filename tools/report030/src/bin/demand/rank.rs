use super::*;
use lt::LevelTree;
fn level_lte(level:u64,parent:Option<u64>)->bool {parent.is_none_or(|p|level<=p)}
fn out_leaf(s:&Symbol,a:&OutChunk<Key>)->Tree<OutChunk<Key>> {
    let intact=a.iter().all(|((_,i,mark),sym)|!mark && matches!(sym.kind(),Kind::Nat(n) if *n==(*i+1)as u64));
    let element=if intact {a.clone()} else {
        let mut v=Vec::with_capacity(a.len());
        for &(x,ref name) in a.iter() {
            if !x.2 { v.push((x,if matches!(name.kind(),Kind::Nat(_)){name.clone()}else{sym(x.1+1)})); }
        }
        Rc::new(v)
    };
    cell(s.tag("oelement"),Element{symbol:s.clone(),element})
}
type RankKey = (u64, usize, bool);
type Published = Tree<OutChunk<RankKey>>;
type Step = (Published,ChunkList<RankKey>,usize);
fn live(a:&OutChunk<RankKey>)->usize { a.len()-usize::from(a[0].0.2) }
#[derive(Clone,Debug,Eq,PartialEq,Hash)]
struct SizedTree {
    out: Published, count: usize,
    fork: Option<Rc<(Symbol,SizedTree,SizedTree)>>,
}
fn single(cl:&ChunkCell<RankKey>)->SizedTree{
    SizedTree{out:out_leaf(&cl.name,&cl.chunk),count:live(&cl.chunk),fork:None}
}
fn join(tag:&str,s:&Symbol,left:Published,right:Published)->Published{
    cell(s.tag(tag),LevelTree::Binary{symbol:s.clone(),level:s.level(),left,right})
}
type Built=(SizedTree,ChunkList<RankKey>);
fn complete((c,left,parent):&(ChunkList<RankKey>,SizedTree,u64))->Built {
    let Some(cl)=c else{return (left.clone(),None)};
    if cl.name.level()>*parent {return (left.clone(),c.clone())}
    let (right,next)=memo(cl.name.tag("orec1"),descend,(cl.clone(),single(cl)));
    let node=SizedTree{out:join("obinary",&cl.name,left.out.clone(),right.out.clone()),
        count:left.count+right.count,fork:Some(Rc::new((cl.name.clone(),left.clone(),right)))};
    memo(cl.name.tag("orec2"),complete,(next,node,*parent))
}
fn descend((cl,leaf):&(ChunkCell<RankKey>,SizedTree))->Built{
    complete(&(force(&cl.next),leaf.clone(),cl.name.level()))
}
fn trim((tree,need):&(SizedTree,usize))->Published{
    let Some(parts)=&tree.fork else{return tree.out.clone()};
    let (s,l,r)=parts.as_ref();
    if *need<=l.count {memo(s.tag("takeL"),trim,(l.clone(),*need))}
    else {join("prefix",s,l.out.clone(),memo(s.tag("takeR"),trim,(r.clone(),need-l.count)))}
}
// High gaps carry rank. A low gap's whole right subtree is also low.
type Budget=(usize,u64);
fn limited((c,left,parent,(need,limit)):&(ChunkList<RankKey>,Published,Option<u64>,Budget))->Step {
    let Some(cl)=c else{return (left.clone(),None,*need)};
    let s=&cl.name;
    if !level_lte(s.level(),*parent){return (left.clone(),c.clone(),*need)}
    let leaf=single(cl);
    let (right,next,rest)=if *need<=leaf.count {(leaf.out,None,0)}
    else if s.whole_level()>=*limit {
        memo(s.tag("guide"),guide,(cl.clone(),leaf.out,(*need-leaf.count,*limit)))
    } else {
        let (part,next)=memo(s.tag("orec1"),descend,(cl.clone(),leaf));
        if *need<=part.count {(memo(s.tag("takeR"),trim,(part,*need)),None,0)}
        else {(part.out,next,*need-part.count)}
    };
    let tree=join("prefix",s,left.clone(),right);
    if rest==0 {(tree,None,0)}
    else {memo(s.tag("spine"),limited,(next,tree,*parent,(rest,*limit)))}
}
fn guide((cl,leaf,budget):&(ChunkCell<RankKey>,Published,Budget))->Step{
    limited(&(force(&cl.next),leaf.clone(),Some(cl.name.level()),*budget))
}
pub fn limited_prefix(c:&ChunkList<RankKey>,rank:usize,limit:u64)->Option<Published>{
    let cl=c.as_ref()?;
    let first=single(cl);
    if rank<=first.count {return Some(first.out)}
    let (tree,_,rest)=limited(&(force(&cl.next),first.out,None,(rank-first.count,limit)));
    if rest==0 {Some(tree)}else{None}
}
type Limit=(u64,usize);
fn filtered((s,b,k,stop):&(Symbol,Leaf,u64,Limit))->ChunkList<Key>{
    let start=match s.kind(){Kind::Nat(i)=>*i as usize-1,_=>unreachable!()};
    let mut changed;
    let values=if b.1.is_none(){&*b.0}else{
        changed=(*b.0).clone();
        let mut patches=vec![];
        let mut it=b.1.as_ref();
        while let Some(p)=it{patches.push((p.0,p.1));it=p.2.as_ref();}
        for (i,x) in patches.into_iter().rev(){changed[i]=x}
        &changed
    };
    let moved=s.whole_level()>=*k && values[0]!=b.0[0];
    let mut v=Vec::new();
    for (j,&x) in values.iter().enumerate(){
        let slot=start+j;
        if (x,slot)>=*stop {continue}
        let name=if moved && j==0{
            (1..).map(|i| s.call(&sym(i))).find(|u|u.whole_level()<*k).unwrap()
        }else{sym(slot+1)};
        v.push(((x,slot,false),name));
    }
    if moved && (b.0[0],start)<*stop {v.push(((b.0[0],start,true),s.clone()));}
    if v.is_empty(){return None}
    v.sort_unstable_by_key(|x|x.0);
    Some(ChunkCell{chunk:Rc::new(v),name:s.clone(),next:thunk_at(label("(nilChunks)"))})
}
fn split_sort(input:&Tree<Leaf>, k:u64, stop:Limit)->ChunkList<Key>{
    match get(input){
        Element{symbol,element}=>memo(symbol.tag("leafSort"),filtered,(symbol,element,k,stop)),
        Binary{symbol,left,right,..}=>memo(symbol.tag("fork"),fork,(symbol,left,right,k,stop)),
        _=>unreachable!()
    }
}
fn fork((symbol,left,right,k,stop):&(Symbol,Tree<Leaf>,Tree<Leaf>,u64,Limit))->ChunkList<Key>{
    let x=split_sort(left,*k,*stop);
    let y=split_sort(right,*k,*stop);
    within_space(&symbol.tag("merge"),||{
        lt::chunk_merge_by_for(&(x,0,y,0,*k,thunk_at(label("(nilChunks)")),le))
    })
}
pub(super) fn sorted((t,k,rank,stop):&(Tree<Leaf>,u64,usize,Limit))->Option<Tree<OutChunk<Key>>>{
    let ask=|bound|limited_prefix(&split_sort(t,*k,bound),*rank,k+1);
    let result=within_space(&label("filtered"),||ask(*stop));
    if result.is_some(){return result}
    within_space(&label("fallback"),||ask((u64::MAX,usize::MAX)))
}
fn le(a:&Key,b:&Key)->bool{a<=b}
