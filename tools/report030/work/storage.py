"""Attribute allocator requests in the Report 031 Rust replay. Run from the repository root."""
import json
import subprocess
import tempfile
from pathlib import Path
from run import build, change, copy_tree, probe, alternative

here = Path(__file__).resolve().parent
policies = ['original', 'keep', 'bounded', 'bounded_keep']
seeds = range(12345, 12352)

def customize(t, policy):
    lt = t/'src/level_tree.rs'
    if 'bounded' in policy:
        change(lt, 'Vec::with_capacity(1 << (*k).min(10));', '''Vec::with_capacity({
        let visible = xc.as_ref().map_or(0, |x| x.chunk.len()-i)
                    + yc.as_ref().map_or(0, |y| y.chunk.len()-j);
        visible.min(1 << (*k).min(10))
    });''')
    if 'keep' in policy:
        change(lt, 'acc.shrink_to_fit();', '// Keep spare capacity.', 2)

def instrument(t):
    d=t/'tools/report030/src/bin/demand/main.rs'
    alternative(d)
    probe(t,d)
    lib=t/'src/lib.rs'
    with lib.open('a') as f:
        f.write('\npub mod storage {\n'+(here/'meter.rs').read_text()+'\n}\n')
    for alloc in ('alloc','alloc_zeroed'):
        change(d, f'work::add(7,l.size()); System.{alloc}(l)',
               f'let p=System.{alloc}(l); if !p.is_null() {{storage::request(l.size(),0,false);}} p')
    change(d,'work::add(7,n); System.realloc(p,l,n)', '''let address=p as usize;
        let q=System.realloc(p,l,n);
        if !q.is_null(){storage::request(n,l.size(),address!=q as usize);}
        q''')
    change(d,'System.dealloc(p,l)','storage::release(l.size()); System.dealloc(p,l)')
    change(d,'let mut state=build();','let base=storage::begin(); let mut state=build();')
    change(d,'work::read();\n            step','let before=if i==0 {base} else {storage::begin()}; work::read();\n            step')
    change(d,'''let [m,n,c,l,e,h,q,b]=work::read();
            if let Some((p,_))=edit {
                println!("EDIT {p} {m} {n} {c} {l} {e} {h} {q} {b}");
            }''','''let audit=storage::end(before);
            let [m,n,c,l,e,h,q,_]=work::read();
            let slot=edit.map_or(usize::MAX,|x|x.0);
            println!("BYTES [{slot},{m},{n},{c},{l},{e},{h},{q},{audit:?}]");''')
    lt=t/'src/level_tree.rs'
    s=lt.read_text()
    start=s.index('Vec::with_capacity(',s.index('let mut acc: Vec<(X, Symbol)>'))
    stop=s.index(';\n    loop {',start)
    change(lt,s[start:stop],'crate::storage::during(1, || '+s[start:stop]+')')
    change(lt,'acc.push(e);','crate::storage::during(2, || acc.push(e));')
    if 'acc.shrink_to_fit();' in s:
        change(lt,'acc.shrink_to_fit();','crate::storage::during(3, || acc.shrink_to_fit());',2)
    rank=d.with_name('rank.rs')
    change(rank,'let mut changed;', 'let _leaf_phase = storage::Leaf::new(); let mut changed;')
    change(rank,'Vec::with_capacity(a.len())','storage::during(5, || Vec::with_capacity(a.len()))')
    change(lib,'static PHASE: AtomicUsize', '''pub struct Leaf(usize);
impl Leaf { pub fn new()->Self { Self(PHASE.swap(4,Relaxed)) } }
impl Drop for Leaf { fn drop(&mut self) { PHASE.store(self.0,Relaxed); } }
static PHASE: AtomicUsize''')
    change(d,'project(a,limit)','storage::during(4,||project(a,limit))')
    change(d,'Vec::with_capacity(a.len()+b.len())','storage::during(1,||Vec::with_capacity(a.len()+b.len()))')
    change(d,'Arc::new(a[..m].to_vec())','Arc::new(storage::during(5, || a[..m].to_vec()))')
    change(d,'let base=storage::begin();','''println!("WIDTH {} {}",std::mem::size_of::<(Key,Symbol)>(),std::mem::size_of::<u64>());
        let base=storage::begin();''')

def sample(exe, seed, client, check):
    args=[exe,str(seed),'10',client,'check' if check else 'time']
    lines=subprocess.check_output(args,text=True).splitlines()
    if not check:
        a=json.loads(lines[-1])
        assert len(a)==129 and a==sorted(a)
        return a
    assert lines[0]=='WIDTH 32 8',lines[0]
    rows=[json.loads(x[6:]) for x in lines if x.startswith('BYTES ')]
    assert len(rows)==129
    return rows

def emit(kind, name, seed, rep, values):
    print('ALLOC',json.dumps([kind,name,seed,rep,values],separators=(',',':')),flush=True)

def main(t):
    # Reuse the Cargo cache but restore every edited source for each build.
    copy_tree(t)
    paths=[t/p for p in ['src/lib.rs','src/level_tree.rs','tools/report030/src/bin/demand/main.rs',
                          'tools/report030/src/bin/demand/rank.rs']]
    originals={p:p.read_bytes() for p in paths}
    baseline={}
    for policy in policies:
        for p,b in originals.items():
            p.write_bytes(b)
        customize(t,policy)
        build(t).rename(t/policy)
        instrument(t)
        exe=build(t)
        for name in ([policy,'incremental'] if policy=='original' else [policy]):
            for seed in seeds:
                rows=sample(exe,seed,'incremental' if name=='incremental' else 'adapton',True)
                if name!='incremental':
                    signature=[r[:8] for r in rows[1:]]
                    assert baseline.setdefault(seed,signature)==signature
                for offset in range(0,len(rows),32):
                    emit('bytes',name,seed,offset,rows[offset:offset+32])
    names=policies+['incremental']
    for seed in seeds:
        for rep in range(len(names)):
            start=(seed+rep)%len(names)
            for name in names[start:]+names[:start]:
                inc=name=='incremental'
                emit('ns',name,seed,rep,sample(t/('original' if inc else name),seed,
                                               'incremental' if inc else 'adapton',False))

if __name__=='__main__':
    with tempfile.TemporaryDirectory() as tmp:
        main(Path(tmp))
