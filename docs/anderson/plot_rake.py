"""Run from docs/anderson. Render comparisons and print Markdown tables."""
import csv
import sys
long_run="--long" in sys.argv
count=256 if long_run else 32
from collections import defaultdict
from itertools import accumulate
from math import log10, ceil, floor
from statistics import median, mean
from chart import parts, path, label, dot, ink, grid, teal, orange, save

sizes=[65536] if long_run else [4096,16384,65536]
panels=[(s,q) for s in ['comb','binary'] for q in (8,256)]
series=[('psac','PSAC++','#7546a2'), ('dd','Demanded',orange),
        ('rebuild','Rust rebuild',teal), ('cpp','C++ walk','#60778f'), ('rs','Rust walk',ink)]
data=defaultdict(list)
answers={}
with open('psac/rake-long.csv' if long_run else 'psac/rake.csv') as f:
    for n,s,q,t,p,m,i,a,ns in list(csv.reader(f))[1:]:
        assert answers.setdefault((n,s,q,i),a)==a
        r=data[int(n),s,int(q),p if m=='walk' else m,int(t)]
        assert len(r)==int(i)
        r.append(int(ns))
assert len(data)==(100 if long_run else 300) and all(len(r)==count+1 for r in data.values())


def trials(n,s,q,m):
    return [data[n,s,q,m,t] for t in range(5)]


def curve(*k):
    return [median(v)/1e6 for v in zip(*(accumulate(r) for r in trials(*k)))]


def steps(*k):
    return [sum(r[1:])/(count*1000) for r in trials(*k)]


def speed(n,s,q,m,base):
    return [x/y for x,y in zip(steps(n,s,q,base),steps(n,s,q,m))]


def cross(n,s,q,m,base):
    a=curve(n,s,q,m)
    b=curve(n,s,q,base)
    c=1+max((i for i in range(count+1) if a[i]>=b[i]),default=-1)
    return c if c<=count else '—'


def walk(m):
    return 'cpp' if m in ('cpp','psac') else 'rs'


print('# Unequal-depth swaps and component roots\n')
print(f'Five trials. Step time is the median of trial means over {count} swaps including queries. Speedups divide the stated baseline time by policy time over those swaps, paired by trial. Walk uses the same language. Rebuild is the flat Rust contraction. Cross-over gives the first sustained lead through step {count} on median cumulative curves. A dash means no lead.')
for s,q in panels:
    print(f'\n## {s.title()} · {q} queries\n')
    print('| Vertices | Policy | Startup ms | Step µs | Walk speedup | Walk cross-over | Rebuild speedup [range] | Rebuild cross-over | Total ms |')
    print('|---:|---|---:|---:|---:|---:|---:|---:|---:|')
    for n in sizes:
        for m,title,_ in series:
            k=n,s,q,m
            a=curve(*k)
            r=speed(*k,'rebuild')
            print(f'| {n:,} | {title} | {a[0]:.4f} | {median(steps(*k)):.3f} | {median(speed(*k,walk(m))):.4g}× | {cross(*k,walk(m))} | {median(r):.3f}× [{min(r):.3f}, {max(r):.3f}] | {cross(*k,"rebuild")} | {a[-1]:.4f} |')

if not long_run:
    print('\n## Vertex transitions in a separate run\n')
    print('One transition evaluates one live vertex for one round. Counts omit root lookup, memo hits and dependency bookkeeping. Step columns average the 32 swaps.\n')
    print('| Vertices | Shape | Queries | Rebuild startup | Demanded startup | Rebuild step | Demanded step |')
    print('|---:|---|---:|---:|---:|---:|---:|')
    work=defaultdict(list)
    with open('psac/rake-work.csv') as f:
        for n,s,q,i,a,b in list(csv.reader(f))[1:]:
            row=work[n,s,q]
            assert len(row)==int(i)
            row.append((int(a),int(b)))
    assert len(work)==12
    for (n,s,q),row in work.items():
        assert len(row)==33
        a,b=zip(*row)
        print(f'| {int(n):,} | {s} | {q} | {a[0]:,} | {b[0]:,} | {mean(a[1:]):,.1f} | {mean(b[1:]):,.1f} |')

for plot in (['crossover'] if long_run else ['speedup','walk-speedup','crossover']):
    ratio=plot!='crossover'
    walks=plot=='walk-speedup'
    parts[:]=['<svg xmlns="http://www.w3.org/2000/svg" width="1440" height="1060" font-family="DejaVu Sans"><rect width="100%" height="100%" fill="white"/>']
    label(40,54,'Speedup' if ratio else 'Cross-over',34,weight=700)
    lines=series[:2] if ratio else series
    for x,(m,title,col) in zip([380,610,810,1010,1200],lines):
        path([(x,46),(x+24,46)],col,4,extra='stroke-dasharray="6 4"' if walk(m)=='cpp' else '')
        label(x+30,52,title,17)
    if ratio:
        for mid,port,policy in [(365,'C++','PSAC++'),(1065,'Rust','Demanded')]:
            label(mid,108,port+' walk time' if walks else 'Rust contraction rebuild time',22,'middle',weight=700)
            path([(mid-185,119),(mid+185,119)],ink,2)
            label(mid,150,policy+' step time',22,'middle')
    else:
        label(40,128,f'65,536 vertices · cumulative milliseconds from startup through {count} swaps',24)
    plots=[]
    for s,q in panels:
        plots.append([(m,col,[log10(x) for x in ([median(speed(n,s,q,m,walk(m) if walks else 'rebuild')) for n in sizes] if ratio else
                      curve(sizes[-1],s,q,m))]) for m,_,col in lines])
    values=[v for panel in plots for m,col,row in panel for v in row]
    lo,hi=floor(min(values)),ceil(max(values))
    for j,((s,q),panel) in enumerate(zip(panels,plots)):
        x=125+700*(j%2)
        bottom=495+401*(j//2)
        label(x,bottom-283,f'{"Combs" if s=="comb" else "Binary trees"} · {q} queries',23,weight=700)
        def y(v):
            return bottom-250*(v-lo)/(hi-lo)
        for v in range(lo,hi+1):
            path([(x,y(v)),(x+530,y(v))],ink if ratio and v==0 else grid)
            label(x-10,y(v)+5,f'{10**v:g}'+('×' if ratio else ''),16,'end')
        ticks=['4K','16K','64K'] if ratio else [count*i//4 for i in range(5)]
        for i,t in enumerate(ticks):
            label(x+i*530/(len(ticks)-1),bottom+30,str(t),17,'middle')
        for m,col,row in panel:
            points=[(x+i*530/(len(row)-1),y(v)) for i,v in enumerate(row)]
            path(points,col,3,extra='stroke-dasharray="8 5"' if walk(m)=='cpp' else '')
            if ratio:
                for a,b in points:
                    dot(a,b,col)
    label(40,1014,'One worker · log vertical scale · '+('vertices (binary K) · above 1× beats '+('walking' if walks else 'rebuilding') if ratio else 'swap number · step 0 includes startup · lower is faster'),20)
    save(('psac/rake-long-' if long_run else 'psac/rake-')+plot)
