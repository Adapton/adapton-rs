"""Run from docs/anderson. Plot the one-worker comparison and produce Markdown."""
import csv,sys
inline = "--inline" in sys.argv
from collections import defaultdict
from itertools import accumulate
from math import log10,ceil,floor
from statistics import median
from chart import ink,teal,orange,grid,parts,label,path,dot,save

cases = ['List contraction','BST filter']
sizes = [4096,16384,65536,262144,1048576]
lines = [('cpp','direct'),('rs','direct'),('rs','region'),('cpp','adapter'),('rs','adapter')]
legend = ['PSAC++','Demanded','Region','PSAC++ + buffer','Standing block API']
colors = ['#7546a2',orange,'#437ca9','#c62263',teal]
samples=defaultdict(list)
controls=defaultdict(list)
with open('psac/inline.csv' if inline else 'psac/samples.csv') as f:
    for r in csv.DictReader(f):
        key=(r['case'],int(r['n']),r['layout'])
        policy=r['port'],r['mode']
        index=key,policy,int(r['run']),int(r['trial'])
        ns=int(r['ns'])
        assert len(samples[index])==int(r['step'])
        samples[index].append(ns+int(r['gc_ns']))
        controls[index].append(ns)

def rows(k,p,run=1,raw=False):
    trial=[(controls if raw else samples)[k,p,run,t] for t in range(5 if inline else 3)]
    assert all(len(r)==33 for r in trial),(k,p,run)
    return trial

def repairs(k,p,run=1,raw=False):
    return [sum(r[1:]) for r in rows(k,p,run,raw)]

def ratios(k,p,base=None):
    fresh=repairs(k,base or (p[0],'fresh'))
    return [x/y for x,y in zip(fresh,repairs(k,p))]

def curve(k,p,run):
    return [median(t)/1e6 for t in zip(*(accumulate(r) for r in rows(k,p,run)))]

def cross(k,p,run):
    fresh=curve(k,(p[0],'fresh'),run)
    i=1+max((i for i,(a,b) in enumerate(zip(curve(k,p,run),fresh)) if a>=b),default=-1)
    return i if i<=32 else '—'

print('# One-worker measurements\n')
print('First and second runs build new graphs. Timings include measured PSAC++ collection except in the column marked excluding GC. Repair times are medians of trial means over 32 batches. Ratios pair trials. A dash in a cross-over column means no sustained lead.\n')
for c in cases:
    print('## '+c+'\n')
    for l in ['single','cluster','spread']:
        print('### '+l.title()+'\n')
        print('| n | Port | Policy | First startup ms | Second startup ms | First cross-over | Second cross-over | First repair µs | Second repair µs | Second excluding GC µs | Second Fresh speedup [range] | Second total ms through 16 |')
        print('|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|')
        for n in (sizes if l=='single' else sizes[1:]):
            k=c,n,l
            for p in [('cpp','fresh'),('rs','fresh')]+lines+[('cpp','buffered'),('rs','buffered')]:
                r=ratios(k,p)
                print(f'| {n:,} | {p[0]} | {"Demanded" if p==("rs","direct") else "per write" if p==("cpp","direct") else p[1]} | {curve(k,p,0)[0]:.4f} | {curve(k,p,1)[0]:.4f} | {cross(k,p,0)} | {cross(k,p,1)} | {median(repairs(k,p,0))/32000:.3f} | {median(repairs(k,p))/32000:.3f} | {median(repairs(k,p,1,True))/32000:.3f} | {median(r):.2f}× [{min(r):.2f}, {max(r):.2f}] | {curve(k,p,1)[16]:.4f} |')
        if c!=cases[-1] or l!='spread':
            print()

for plot in ['speedup','crossover','batches']:
    crossplot=plot=='crossover'
    batch=plot=='batches'
    parts[:]=['<svg xmlns="http://www.w3.org/2000/svg" width="1400" height="930" font-family="DejaVu Sans">',
              '<rect width="100%" height="100%" fill="white"/>']
    label(42,52,'Cross-over' if crossplot else ('Repair time' if batch else 'Speedup'),34,weight=700)
    label(42,89,'Single edits at 1M · cumulative milliseconds including startup' if crossplot else
          ('256 writes · microseconds per batch · lower is better' if batch else 'Fresh / repair by language · higher is better'),20)
    if inline and plot=='speedup':
        parts[0]=parts[0].replace('930','1020')
        for center,top,bottom in [(355,'C++ Fresh time','PSAC++ repair time'),(1030,'Rust Fresh time','Adapton repair time')]:
            label(center,132,top,23,'middle',weight=700)
            path([(center-155,144),(center+155,144)],ink,2)
            label(center,173,bottom,23,'middle',weight=700)
    keys=lines if batch else (lines[:3] if crossplot else [])
    if crossplot:
        keys=[('cpp','fresh'),('rs','fresh')]+keys
    for x,p in zip([340,540,716,890,1140],keys or lines):
        if p in lines:
            t,col=legend[lines.index(p)],colors[lines.index(p)]
        else:
            t,col=('C++ Fresh','#687788') if p[0]=='cpp' else ('Rust Fresh',ink)
        path([(x,43),(x+24,43)],col,4)
        label(x+31,49,t,17)
    for j in range(4):
        c=cases[j//2]
        x,y=110+675*(j%2),173+378*(j//2)
        if inline and plot=='speedup':
            y+=90
        l=('cluster' if j%2==0 else 'spread') if batch else 'single'
        ns=sizes[1:] if batch else sizes
        desc=('first build' if j%2==0 else 'second build') if crossplot else (l if batch else ('single edit' if j%2==0 else '256 clustered writes'))
        if not batch and not crossplot and j%2:
            l='cluster'
            ns=sizes[1:]
        label(x,y-28,c+' · '+desc,22,weight=700)
        data={}
        for p in keys or lines:
            if crossplot:
                data[p]=curve((c,ns[-1],l),p,j%2)
            elif batch:
                data[p]=[log10(median(repairs((c,n,l),p))/32000) for n in ns]
            else:
                data[p]=[log10(median(ratios((c,n,l),p))) for n in ns]
        values=sum(data.values(),[])
        lo=0 if crossplot else floor(min(values))
        hi=max(values)*1.05 if crossplot else ceil(max(values))
        if plot=='speedup':
            lo=min(0,lo)
            hi=max(1,hi)
        def yy(v):
            return y+265*(hi-v)/(hi-lo)
        ticks=[hi*i/4 for i in range(5)] if crossplot else range(lo,hi+1)
        for v in ticks:
            path([(x,yy(v)),(x+555,yy(v))],ink if plot=='speedup' and v==0 else grid)
            t=f'{v:.3g}' if crossplot else f'{10**v:g}'+('' if batch else '×')
            label(x-11,yy(v)+6,t,16,'end')
        labels=[0,8,16,24,32] if crossplot else ['4K','16K','64K','256K','1M'][-len(ns):]
        for i,t in enumerate(labels):
            label(x+i*555/(len(labels)-1),y+294,str(t),17,'middle')
        for p,row in data.items():
            col=colors[lines.index(p)] if p in lines else ('#687788' if p[0]=='cpp' else ink)
            points=[(x+i*555/(len(row)-1),yy(v)) for i,v in enumerate(row)]
            path(points,col,3,extra='stroke-dasharray="7 5"' if p[0]=='cpp' else '')
            if not crossplot:
                for a,b in points:
                    dot(a,b,col)
    label(42,995 if inline and plot=='speedup' else 905,'One worker · width 1,024 · PSAC++ collection included · '+('edit 0 is startup' if crossplot else 'second build · log scale · binary K and M'),17)
    save(('psac/inline-' if inline else 'psac/')+plot)

if inline:
    print('\n## Paired repair comparisons at 1M\n')
    print('Trials where Adapton took less time over 32 repairs on the second graph, out of five. Both per-write columns compare with PSAC++ publishing each write. Editors compare the Standing block API with our C++ buffer.\n')
    print('| Client | Layout | Demanded | Standing Region | Editors |')
    print('|---|---|---:|---:|---:|')
    for c in cases:
        for layout in ['single','cluster','spread']:
            k=c,sizes[-1],layout
            def wins(rs,cpp):
                return sum(a<b for a,b in zip(repairs(k,('rs',rs)),repairs(k,('cpp',cpp))))
            print(f'| {c} | {layout} | {wins("direct","direct")} | {wins("region","direct")} | {wins("adapter","adapter")} |')
