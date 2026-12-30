"""Run from docs/anderson. Read original and Standing trials."""
import csv
import sys

publisher = "--publisher" in sys.argv
study = "publisher" if publisher else "standing"
from collections import defaultdict
from itertools import accumulate
from statistics import median
from math import log10, floor, ceil
from chart import ink, teal, orange, grid, parts, label, path, dot, save

sizes = [4096,16384,65536,262144,1048576]
cases = ['List contraction','BST filter']
modes = ['direct','region','buffered','adapter'] if publisher else ['direct','group','region','buffered','eager']
samples = defaultdict(list)
old = {}
with open('blocks/samples.csv') as f:
    for c,n,t,w,i,ns,a in list(csv.reader(f))[1:]:
        old[c,int(n),int(w),int(t),int(i)] = int(ns),int(a)
with open(f'blocks/{study}.csv') as f:
    for c,n,w,l,b,t,m,i,ns,a in list(csv.reader(f))[1:]:
        n,w,b,t,i = map(int,(n,w,b,t,i))
        key = c,n,w,l,b
        if b==1:
            assert int(a)==old[c,n,w,t,i][1]
        row = samples[key,m,t]
        assert len(row)==i
        row.append(int(ns))

def values(key,m,t):
    c,n,w,_,_=key
    if m in ('prior','control'):
        return [old[c,n,0 if m=='control' else w,t,i][0] for i in range(33)]
    r=samples[key,m,t]
    assert len(r)==33,key
    return r

def ratios(key,m,base=None):
    base=base or ('control' if m=='prior' else 'fresh')
    return [sum(values(key,base,t)[1:])/sum(values(key,m,t)[1:]) for t in range(3)]

def curve(key,m):
    return [median(col)/1e6 for col in zip(*(accumulate(values(key,m,t)) for t in range(3)))]

def lead(key,m):
    fresh=curve(key,'control' if m=='prior' else 'fresh')
    i=1+max((i for i,(x,y) in enumerate(zip(curve(key,m),fresh)) if x>=y),default=-1)
    return i if i<33 else '—'

print('# ByteBlocks measurements' if publisher else '# Standing measurements')
if publisher:
    print()
    print('## Publisher relative to both region policies')
    print()
    print('Each ratio divides the named control time by adapter time. Above one favors the adapter.')
    print()
    print('| Client | Size | Width | History | Writes | Region / API | Buffered / API | Buffered / API through 16 |')
    print('|---|---:|---:|---|---:|---:|---:|---:|')
    for key in sorted({key for key,m,t in samples}):
        c,n,w,l,b=key
        total=median(sum(values(key,'buffered',t)[:17])/sum(values(key,'adapter',t)[:17]) for t in range(3))
        reg=median(ratios(key,'adapter','region'))
        buf=median(ratios(key,'adapter','buffered'))
        print(f'| {c} | {n:,} | {w} | {l} | {b} | {reg:.2f}× | {buf:.2f}× | {total:.2f}× |')
for c in cases:
    print(f'\n## {c}\n')
    print('| Size | Width | History | Writes | Mode | Fresh speedup [range] | Demanded / mode | Startup ms | Total ms through 16 | Cross-over |')
    print('|---:|---:|---|---:|---|---:|---:|---:|---:|---:|')
    for key in sorted({key for key,m,t in samples if key[0]==c}):
        _,n,w,l,b=key
        for m in (['prior'] if b==1 and not publisher else [])+['fresh']+modes:
            r=ratios(key,m)
            total=curve(key,m)
            comparison='—' if m in ('prior','fresh') else f'{median(ratios(key,m,"direct")):.2f}×'
            print(f'| {n:,} | {w} | {l} | {b} | {"Demanded" if m=="direct" else m} | {median(r):.2f}× [{min(r):.2f}, {max(r):.2f}] | {comparison} | {total[0]:.4f} | {total[16]:.4f} | {lead(key,m)} |')

colors=dict(adapter='#a62164',prior='#748290',direct=orange,group='#8055aa',region=teal,buffered='#3475cd',eager='#aa4266',fresh=ink)
names=dict(adapter='Block API',prior='Earlier DCG',direct='Demanded',group='Group',region='Region',buffered='Buffered',eager='Per write',fresh='Fresh')
for plot in ['speedup','crossover','batches']:
    batch=plot=='batches'
    cross=plot=='crossover'
    modes_here=modes if batch or publisher else ['prior','direct','group','region']
    if cross:
        modes_here=['fresh']+(modes_here if publisher else modes_here[1:])
    parts[:]=['<svg xmlns="http://www.w3.org/2000/svg" width="1400" height="930" font-family="DejaVu Sans">',
              '<rect width="100%" height="100%" fill="white"/>']
    label(42,52,'Cross-over' if cross else 'Speedup',34,weight=700)
    subtitle=('Cumulative ms at 1,048,576 elements · one edit per demand · lower is better' if cross else
              'Fresh / repair over 32 batches · log scale · '+('256 writes · width 1,024' if batch else 'one edit per demand'))
    label(42,89,subtitle,21)
    for j,m in enumerate(modes_here):
        x=455+181*j
        path([(x,43),(x+28,43)],colors[m],4)
        label(x+36,49,names[m],18)
    for j in range(4):
        c=cases[j//2]
        w=1024 if batch or j%2==0 else 4096
        l=('cluster' if j%2==0 else 'spread') if batch else 'single'
        x,y=110+675*(j%2),173+378*(j//2)
        label(x,y-28,c+' · '+(l if batch else f'width {w:,}'),23,weight=700)
        ns=sizes[1:] if batch else sizes
        keys=[(c,n,w,l,256 if batch else 1) for n in ns]
        lines={m:(curve(keys[-1],m) if cross else [log10(median(ratios(k,m))) for k in keys]) for m in modes_here}
        vals=sum(lines.values(),[])
        lo=0 if cross else min(0,floor(min(vals)))
        hi=max(vals)*1.04 if cross else max(1,ceil(max(vals)))
        def yy(v):
            return y+265*(hi-v)/(hi-lo)
        ticks=[hi*t/4 for t in range(5)] if cross else range(lo,hi+1)
        for v in ticks:
            path([(x,yy(v)),(x+555,yy(v))],ink if not cross and v==0 else grid)
            label(x-11,yy(v)+6,f'{v:.3g}' if cross else f'{10**v:g}×',16,'end')
        labels=[0,8,16,24,32] if cross else ['4K','16K','64K','256K','1M'][int(batch):]
        for i,t in enumerate(labels):
            label(x+i*555/(len(labels)-1),y+294,str(t),17,'middle')
        for m,row in lines.items():
            points=[(x+i*555/(len(row)-1),yy(v)) for i,v in enumerate(row)]
            path(points,colors[m],3,extra='stroke-dasharray="7 5"' if m in ('group','prior','buffered') else '')
            if not cross:
                for a,b in points:
                    dot(a,b,colors[m])
    label(42,905,'Three trials. '+('Startup at edit zero. See tables for sustained leads.' if cross else 'K and M denote binary multiples. Higher is better. See tables for overlapping curves.'),17)
    save('blocks/'+study+'-'+plot)
