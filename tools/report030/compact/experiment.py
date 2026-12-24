"""Run from the Rust repository root. Only disposable archives are modified."""
import json
import re
import sys
import subprocess
import tempfile
from pathlib import Path
here=Path(__file__).resolve().parent
sys.path.insert(0,str(here.parent/'work'))
from storage import instrument, copy_tree, change, build, seeds

clients=['original','compact','reuse','both','incremental']
driver='tools/report030/src/bin/demand/main.rs'

def specialize(t,c):
    d=t/driver
    rank=d.with_name('rank.rs')
    if c in ['reuse','both']:
        # Retain the same input table until the end of this one-session process.
        change(d,'names:Vec<Symbol>,','names:Rc<Vec<Symbol>>,')
        change(d,'Work{names,raw','Work{names:Rc::new(names),raw')
        change(d,'let leaves:Vec<_>=starts','rank::install(self.names.clone());let leaves:Vec<_>=starts')
        change(rank,'use lt::LevelTree;', '''use lt::LevelTree;
thread_local! {
    static INPUT: std::cell::OnceCell<Rc<Vec<Symbol>>> = const {std::cell::OnceCell::new()};
}
pub(super) fn install(names:Rc<Vec<Symbol>>) {
    INPUT.with(|v|assert!(v.set(names).is_ok()));
}
fn existing(i:usize)->Symbol { INPUT.with(|v|v.get().unwrap()[i].clone()) }''')
        change(rank,'sym(slot+1)','existing(slot)')
        change(rank,'sym(x.1+1)','existing(x.1)')
    if c in ['compact','both']:
        change(rank,'type RankKey = (u64, usize, bool);','type RankKey = Key;')
        change(rank,'|((_,i,mark),sym)|!mark','|(x,sym)|!x.marker()')
        change(rank,'(*i+1)as u64','(x.slot()+1)as u64')
        change(rank,'if !x.2','if !x.marker()')
        change(rank,'x.1','x.slot()')
        change(rank,'a[0].0.2','a[0].0.marker()')
        change(rank,'((x,slot,false),name)','(Key::pack(x,slot,false),name)')
        change(rank,'((b.0[0],start,true),s.clone())','(Key::pack(b.0[0],start,true),s.clone())')
        rank.write_text((here/'key.rs').read_text()+rank.read_text())
        change(d,'ls::make_nil::<Key>();','ls::make_nil::<rank::Key>();')
        change(d,'if rank==1 {thunk(label("sorted"),first::sorted,(tree,(lo,hi)))}','if rank==1 {panic!("10% only")}')
        change(d,'map(|x|x.0*n+x.1 as u64)','map(|x|x.key()*n+x.slot() as u64)')
    # Keep the timed driver unchanged except for a flag checked before the timer.
    change(d,'set_mode(Mode::Timing);','''let trace=args[4]=="trace";
    set_mode(if trace {Mode::History} else {Mode::Timing});''')
    change(d,'check:args[4]=="check"', 'check:trace || args[4]=="check"')
    change(d,'.measure(&args[3]);','''.measure(&args[3]);
    if trace {
        let h=history();
        eprintln!("TRACE {} {} {}",h.events.len(),h.nodes.len(),h.edges.len());
        std::fs::write(&args[5],adapton_rs::history::into_json(&h)).unwrap();
    }''')
    change(d,'let edits=schedule','let mut edits:Vec<_>=schedule')
    change(d,'let trace=args[4]', '''if args.len()>6 {
        // Move a demanded sticky boundary, then create a tie at its new key.
        let pivot=*packed.clone().select_nth_unstable(rank-1).1;
        let p=(0..n).find(|&i|names[i].whole_level()>=k && packed[i]<pivot && raw[i].0>0).unwrap();
        edits[0]=(p,0); edits[1]=((p+1)%n,0);
    }
    let trace=args[4]''')

def diagnose(t,c):
    instrument(t)
    d=t/driver
    lib=t/'src/lib.rs'
    sym=t/'src/symbol.rs'
    if c in ['compact','both']:
        change(d,'size_of::<(Key,Symbol)>','size_of::<(rank::Key,Symbol)>')
    change(sym,'fn new(kind: Kind) -> Symbol {','''fn new(kind: Kind) -> Symbol {
        crate::storage::made(match &kind {
            Kind::Nat(_)=>0, Kind::Text(_)=>1, Kind::Call(..)=>2, Kind::Tag(..)=>3,
        });''')
    change(lib,'pub fn begin() -> usize {','''static NAMES: [AtomicUsize; 4] = [const {AtomicUsize::new(0)};4];
pub fn made(i:usize){ NAMES[i].fetch_add(1,Relaxed); }
pub fn names()->[usize;4]{std::array::from_fn(|i| NAMES[i].load(Relaxed))}
pub fn begin() -> usize {
    for a in &NAMES {a.store(0,Relaxed);}''')
    change(d,'println!("BYTES [{slot},{m},{n},{c},{l},{e},{h},{q},{audit:?}]");',
           '''println!("BYTES [{slot},{m},{n},{c},{l},{e},{h},{q},{audit:?},{:?}]",storage::names());''')

def trace(t,c,stress):
    path=t/'history.json'
    subprocess.run([t/c,'12345','10','adapton','trace',path]+(['tie'] if stress else []),
                   check=True,stdout=subprocess.DEVNULL)
    data=path.read_bytes()
    # Function pointers in Debug output can vary with ASLR. There is one comparator.
    addresses=set(re.findall(rb'0x[0-9a-f]{8,16}',data))
    assert len(addresses)<=1,addresses
    if addresses: data=data.replace(addresses.pop(),b'COMPARATOR')
    reference=t/('tie.ref' if stress else 'ordinary.ref')
    if c=='original': reference.write_bytes(data)
    else: assert data==reference.read_bytes(),(c,stress)
    print('MATCH',c,stress,len(data),flush=True)

def emit(*row):
    print('SYMBOL',json.dumps(row,separators=(',',':')),flush=True)

def main(t):
    copy_tree(t)
    paths=[t/f for f in ['src/lib.rs','src/symbol.rs','src/level_tree.rs',driver,
                          'tools/report030/src/bin/demand/rank.rs']]
    originals={p:p.read_bytes() for p in paths}
    baseline={}
    for c in clients[:-1]:
        for p,b in originals.items():p.write_bytes(b)
        specialize(t,c)
        build(t).rename(t/c)
        for stress in [False,True]: trace(t,c,stress)
        diagnose(t,c)
        exe=build(t)
        for name in ([c,'incremental'] if c=='original' else [c]):
            for s in seeds:
                lines=subprocess.check_output([exe,str(s),'10','incremental' if name=='incremental' else 'adapton','check'],text=True).splitlines()
                assert lines[0]==('WIDTH 16 8' if c in ['compact','both'] else 'WIDTH 32 8')
                rows=[json.loads(x[6:]) for x in lines if x.startswith('BYTES ')]
                assert len(rows)==129
                if name!='incremental':
                    work=[x[:8] for x in rows]
                    assert baseline.setdefault(s,work)==work
                for j in range(0,len(rows),32):emit(name,s,-1-j,rows[j:j+32])
    for s in seeds:
        for r in range(5):
            i=(s+r)%5
            for c in clients[i:]+clients[:i]:
                inc=c=='incremental'
                a=json.loads(subprocess.check_output([t/('original' if inc else c),str(s),'10','incremental' if inc else 'adapton','time']))
                assert len(a)==129 and a==sorted(a)
                emit(c,s,r,a)

if __name__=='__main__':
    with tempfile.TemporaryDirectory() as tmp: main(Path(tmp))
