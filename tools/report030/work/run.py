"""Instrument disposable copies only. Use the same inputs for timing and counts."""
import json
from pathlib import Path
import subprocess
import tempfile

root = Path.cwd()
def run(*args, **kw):
    subprocess.run(args, check=True, **kw)

def copy_tree(tmp):
    with tempfile.TemporaryFile() as archive:
        # Report 031 measures the original tuple and copied-leaf driver.
        # Keep testing the current library with that exact client.
        run('git', 'archive', 'HEAD', stdout=archive)
        archive.seek(0)
        run('tar', '-x', '-C', tmp, stdin=archive)
        archive.seek(0)
        archive.truncate()
        run('git','archive','204f900e785ae47cde45350bfd048dcf6c3b0571',
            'tools/report030/src/bin/demand', stdout=archive)
        archive.seek(0)
        run('tar', '-x', '-C', tmp, stdin=archive)

def change(file, old, new, count=1):
    s = file.read_text()
    assert s.count(old) == count, (file, old, s.count(old))
    file.write_text(s.replace(old,new))

def trials(exes, mode):
    clients = list(exes)
    for seed in range(12345,12352):
        for rep in range(len(clients) if mode == 'time' else 1):
            start = (seed + rep) % len(clients)
            for client in clients[start:]+clients[:start]:
                exe, arg = exes[client]
                output = subprocess.check_output([exe,str(seed),'10',arg,mode],text=True)
                if mode == 'check':
                    values = [list(map(int,line.split()[1:])) for line in output.splitlines() if line.startswith('EDIT ')]
                    assert len(values)==128 and all(len(v)==9 for v in values)
                else:
                    values = list(map(int,output.strip().strip('[]').replace(',',' ').split()))
                    assert len(values)==129 and sorted(values)==values
                print('REPLAY',json.dumps([mode,seed,rep,client,values],separators=(',',':')),flush=True)

def alternative(d):
    change(d,'let state=IncrState::','let identity=std::env::args().nth(3).unwrap()=="physical"; let state=IncrState::')
    change(d,'nodes.push(node)','''if identity {
                            node.set_cutoff_fn(Arc::ptr_eq);
                        }
                        nodes.push(node)''')
    change(d,'"incremental"=>self.run','"incremental"|"physical"=>self.run')

def probe(t,d):
    lib=t/'src/lib.rs'
    with lib.open('a') as f:
        f.write("""
pub mod work {
    use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
    static METRICS: [AtomicUsize; 8] = [const { AtomicUsize::new(0) }; 8];
    pub fn add(k:usize,n:usize) {METRICS[k].fetch_add(n,Relaxed);}
    pub fn read()->[usize;8] {std::array::from_fn(|i| METRICS[i].swap(0,Relaxed))}
}
""")
    change(lib,'other.any().downcast_ref::<T>().is_some_and(|o| o == self)',
           'work::add(6,1); other.any().downcast_ref::<T>().is_some_and(|o| o == self)')
    change(lib,'&& o.args == self.args','&& { work::add(6,1); o.args == self.args }')
    lt=t/'src/level_tree.rs'
    change(lt,'let (xc0, i0, yc0, j0, k, nil, le) = args;', 'crate::work::add(0,1); let (xc0, i0, yc0, j0, k, nil, le) = args;')
    change(lt,'counters::add("chunkMerged", acc.len() as u64);','crate::work::add(1,acc.len());',2)
    change(d,'mod first;', '''mod first;
use std::alloc::{GlobalAlloc,Layout,System};
struct Alloc;
#[global_allocator]
static ALLOC:Alloc=Alloc;
// Forward each request unchanged. Counting uses only static atomics.
unsafe impl GlobalAlloc for Alloc {
    unsafe fn alloc(&self,l:Layout)->*mut u8 {
        work::add(7,l.size()); System.alloc(l)
    }
    unsafe fn alloc_zeroed(&self,l:Layout)->*mut u8 {
        work::add(7,l.size()); System.alloc_zeroed(l)
    }
    unsafe fn realloc(&self,p:*mut u8,l:Layout,n:usize)->*mut u8 {
        work::add(7,n); System.realloc(p,l,n)
    }
    unsafe fn dealloc(&self,p:*mut u8,l:Layout) { System.dealloc(p,l) }
}
fn test(a:&Run,b:&Run,identity:bool)->bool {
    let same=if identity {Arc::ptr_eq(a,b)} else {a==b};
    work::add(4,1);work::add(5,same as usize);same
}''')
    change(d,'node.set_cutoff_fn(Arc::ptr_eq);','''node.set_cutoff_fn(|a,b|test(a,b,true));
                        } else {
                            node.set_cutoff_fn(|a,b|test(a,b,false));''')
    change(d,'let mut a=(*input.0).clone();','work::add(3,input.0.len()); let mut a=(*input.0).clone();')
    change(d,'fn merge(a:&Run,b:&Run)->Run {','fn merge(a:&Run,b:&Run)->Run { work::add(0,1);')
    change(d,'let mut out=Vec::with_capacity(a.len()+b.len());','work::add(1,a.len()+b.len()); let mut out=Vec::with_capacity(a.len()+b.len());')
    change(d,'Arc::new(a[..m].to_vec())','work::add(2,m);Arc::new(a[..m].to_vec())')
    rank=d.with_name('rank.rs')
    change(rank,'let mut changed;','work::add(3,b.0.len()); let mut changed;')
    change(rank,'        Rc::new(v)','        work::add(2,v.len());Rc::new(v)')
    change(d,'step(&mut state,edit);','''work::read();
            step(&mut state,edit);
            let [m,n,c,l,e,h,q,b]=work::read();
            if let Some((p,_))=edit {
                println!("EDIT {p} {m} {n} {c} {l} {e} {h} {q} {b}");
            }''')

def build(t):
    path=t/'tools/report030'
    run('cargo','build','--locked','--release','--bin','demand',cwd=path)
    return path/'target/release/demand'

def clients(exe):
    return {c:(exe,c) for c in ['adapton','incremental','physical']}

if __name__ == '__main__':
    with tempfile.TemporaryDirectory() as tmp:
        t=Path(tmp)
        copy_tree(t)
        d=t/'tools/report030/src/bin/demand/main.rs'
        alternative(d)
        build(t).rename(t/'clean')
        probe(t,d)
        trials(clients(build(t)),'check')
        trials(clients(t/'clean'),'time')
