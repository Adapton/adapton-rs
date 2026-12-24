use super::*;
// The two smallest sticky boundaries in original (key, slot) order.
type Cuts = (Key, Key);
type Run = Rc<Vec<Key>>;
fn filter_leaf((b,limit,base): &(Leaf,Key,usize)) -> Run {
    let mut v = Vec::new();
    visit_values(b, |j,key| {
        if key <= limit.key() {
            let item = Key::pack(key,base+j,false);
            if item < *limit { v.push(item); }
        }
    });
    v.sort_unstable();
    Rc::new(v)
}
fn first_reduce(t:&Tree<Leaf>, cuts:Cuts)->Run {
    match get(t){
        Element{symbol,element}=>memo(symbol.tag("leafSort"),filter_leaf,(element,cuts.1,match symbol.kind(){Kind::Nat(i)=>*i as usize-1,_=>unreachable!()})),
        Binary{symbol,left,right,..}=>memo(symbol.tag("fork"),first_combine,(left,right,cuts)),
        _=>unreachable!()
    }
}
fn first_combine((left,right,cuts):&(Tree<Leaf>,Tree<Leaf>,Cuts))->Run {
    let a=first_reduce(left,*cuts);
    let b=first_reduce(right,*cuts);
    if a.is_empty(){return b}
    if b.is_empty(){return a}
    let mut x=Vec::with_capacity(a.len()+b.len());
    let (mut i,mut j)=(0,0);
    while i<a.len() && j<b.len(){
        if a[i]<b[j]{ x.push(a[i]); i+=1; }else{ x.push(b[j]); j+=1; }
    }
    x.extend_from_slice(&a[i..]);
    x.extend_from_slice(&b[j..]);
    Rc::new(x)
}
pub(super) fn sorted((tree,cuts):&(Tree<Leaf>,Cuts))->Option<Tree<OutChunk<Key>>>{
    let a=within_space(&label("primary"),||first_reduce(tree,(cuts.0,cuts.0)));
    let a=if a.is_empty(){
        within_space(&label("fallback"),||first_reduce(tree,*cuts))
    }else{a};
    let chunk=Rc::new(a.iter().map(|&x|(x,sym(x.slot()+1))).collect());
    let symbol=sym(a.first().unwrap_or(&cuts.0).slot()+1);
    Some(cell(symbol.tag("oelement"),Element{symbol,element:chunk}))
}
