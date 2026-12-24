"""Matched Report 030 replay. The two checkouts are never edited."""
from pathlib import Path
import io,json,os,shutil,subprocess as sp,tarfile,tempfile
root=Path(__file__).resolve().parents[2]
old='204f900e785ae47cde45350bfd048dcf6c3b0571'
counter=(root/'tools/input032/allocator.rs').read_text()
counter=counter.replace('struct Count;', 'static LIVE:AtomicU64=AtomicU64::new(0);\nstruct Count;')
counter=counter.replace('BYTES.fetch_add(l.size()', 'LIVE.fetch_add(l.size() as u64,Relaxed); BYTES.fetch_add(l.size()')
counter=counter.replace('{System.dealloc(p,l)}','{LIVE.fetch_sub(l.size() as u64,Relaxed);System.dealloc(p,l)}')
counter=counter.replace('BYTES.fetch_add(n as','LIVE.fetch_add(n as u64,Relaxed); LIVE.fetch_sub(l.size() as u64,Relaxed);BYTES.fetch_add(n as')
def instrument(p):
    text=p.read_text()
    def sub(a,b):
        nonlocal text
        assert text.count(a)==1
        text=text.replace(a,b)
    start='let start=Instant::now();' if p.name=='main.rs' else 'let start = Instant::now();'
    sub(start,'let mark=BYTES.load(Relaxed); let live=LIVE.load(Relaxed);'+start)
    sub('start.elapsed().as_nanos()', '(BYTES.load(Relaxed)-mark) as u128')
    sub('let mut state', 'black_box(start);let mut state')
    sub('if self.check {', '''if i==128 {
                let retained=LIVE.load(Relaxed) as i128-live as i128;
                black_box(&state);
                eprintln!("HEAP {retained}");
            }
            if self.check {''')
    p.write_text(text+'\n'+counter)
def build(d,label):
    path=d/label
    if label=='before':
        with tarfile.open(fileobj=io.BytesIO(sp.check_output(['git','archive',old],cwd=root))) as t:
            t.extractall(path,filter='data')
    else:
        shutil.copytree(root,path,ignore=shutil.ignore_patterns('.git','target'))
    cwd=path/'tools/report030'
    for mem in [False,True]:
        if mem:
            for f in ['demand/main.rs','scope.rs']:instrument(cwd/'src/bin'/f)
        sp.run(['cargo','build','--release','--locked','--bins','--target-dir',d/'target'],cwd=cwd,check=True)
        for exe in ['demand','scope']:
            shutil.copy(d/'target/release'/exe,d/(label+exe+str(mem)))
def replay(d,tag,c,exe,cmd,seeds,methods):
    for seed in seeds:
        for i in range(-2,len(methods)):
            off=(i+seed)%len(methods)
            for m in methods[off:]+methods[:off]:
                mode='check' if i==-2 else 'time'
                args=cmd.replace('S',str(seed)).replace('C',c if m in ('before','current') else m).split()
                binary=d/(('before' if m=='before' else 'current')+exe+str(i==-1))
                r=sp.run([binary,*args,mode],capture_output=True,text=True)
                if r.returncode:raise RuntimeError((binary,args,r.stderr[-1000:]))
                if i==-2:continue
                a=json.loads(r.stdout)
                assert len(a)==129 and a==sorted(a) and a[0]>0
                live=int(r.stderr.split('HEAP ')[1]) if i==-1 else None
                print(json.dumps([tag,seed,i,m,live,a],separators=(',',':')),flush=True)
with tempfile.TemporaryDirectory() as tmp:
    d=Path(tmp)
    for label in ['before','current']:build(d,label)
    for rank in ['first','10']:
        replay(d,'sort'+rank,'adapton','demand','S '+rank+' C',range(12345,12352),
               ['fresh','before','current','incremental','salsa'])
    # Scope and its library are unchanged across the two revisions.
    for w in ['1','8']:
        replay(d,'scope'+w,None,'scope',w+' 50000 9 S C',range(12345,12348),
               ['fresh','general','bespoke','incremental','peer'])
