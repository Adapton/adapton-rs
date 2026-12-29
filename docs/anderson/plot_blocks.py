"""From docs/anderson, python3 -B plot_blocks.py > blocks/results.md."""
from collections import defaultdict
import csv
from itertools import accumulate
import math
from statistics import median
from chart import ink, teal, orange, grid, parts, label, path, dot, save

cases = ['List contraction','BST filter','Local material','Global light']
sizes = [4096,16384,65536,262144,1048576]
colors = {0:ink,64:orange,256:'#8555a6',1024:teal,4096:'#3475cd'}
samples = defaultdict(list)
with open('blocks/samples.csv') as f:
    for c,n,t,w,i,ns,a in list(csv.reader(f))[1:]:
        row = samples[c,int(n),int(w),int(t)]
        assert len(row)==int(i)
        row.append(int(ns))

def stats(c,n,w):
    trials = [samples[c,n,w,t] for t in range(3)]
    assert all(len(r)==33 for r in trials)
    total = [median(col)/1e6 for col in zip(*(accumulate(r) for r in trials))]
    ratios = [sum(samples[c,n,0,t][1:])/sum(r[1:]) for t,r in enumerate(trials)]
    return total, ratios

print('# Two chunk objectives\n')
for c in cases:
    print(f'## {c}\n')
    print('| Size | Width | Startup ms | Total ms through 16 | Sustained lead | Speedup [range] |')
    print('|---:|---:|---:|---:|---:|---:|')
    for n in sizes:
        fresh = stats(c,n,0)[0]
        rows = {}
        for w in colors:
            total,ratios = stats(c,n,w)
            lead = 1+max((i for i,(a,b) in enumerate(zip(total,fresh)) if a>=b),default=-1)
            rows[w] = total,ratios,lead
        for w,(total,r,lead) in rows.items():
            cost = f'{total[16]:.4f}'
            first = str(lead) if lead<=32 else '—'
            if w and total[16]==min(v[0][16] for j,v in rows.items() if j):
                cost=f'**{cost}**'
            if lead<=32 and lead==min(v[2] for v in rows.values()):
                first=f'**{first}**'
            speed = f'{median(r):.3f}× [{min(r):.3f}, {max(r):.3f}]'
            print(f'| {n:,} | {w or "Fresh"} | {total[0]:.4f} | {cost} | {first} | {speed} |')
    if c != cases[-1]:
        print()

for speed in (True,False):
    parts[:] = ['<svg xmlns="http://www.w3.org/2000/svg" width="1400" height="930" font-family="DejaVu Sans">',
                '<rect width="100%" height="100%" fill="white"/>']
    label(42,52,'Speedup' if speed else 'Cross-over',34,weight=700)
    label(42,89,'Fresh / repair over 32 edits · log scale · higher is better' if speed else
          'Cumulative milliseconds at 1,048,576 units · startup at edit 0 · lower is better',21)
    for j,(w,color) in enumerate(colors.items()):
        x=655+142*j
        path([(x,43),(x+28,43)],color,4)
        label(x+36,49,str(w) if w else ('1×' if speed else 'Fresh'),18)
    for j,c in enumerate(cases):
        x=110+675*(j%2)
        y=173+378*(j//2)
        label(x,y-28,c,23,weight=700)
        lines={w:([math.log10(median(stats(c,n,w)[1])) for n in sizes] if speed
                  else stats(c,sizes[-1],w)[0]) for w in colors}
        vals=sum(lines.values(),[])
        lo=min(-1,math.floor(min(vals))) if speed else 0
        hi=max(1,math.ceil(max(vals))) if speed else max(vals)*1.05
        def yy(v):
            return y+265*(hi-v)/(hi-lo)
        ticks=range(lo,hi+1) if speed else [hi*t/4 for t in range(5)]
        for v in ticks:
            path([(x,yy(v)),(x+555,yy(v))],grid)
            label(x-11,yy(v)+6,f'{10**v:g}×' if speed else f'{v:.3g}',16,'end')
        for i,t in enumerate(['4K','16K','64K','256K','1M'] if speed else [0,8,16,24,32]):
            label(x+i*555/4,y+294,str(t),17,'middle')
        for w,row in lines.items():
            points=[(x+i*555/(len(row)-1),yy(v)) for i,v in enumerate(row)]
            path(points,colors[w],3)
            if speed and w:
                for a,b in points:
                    dot(a,b,colors[w])
    label(42,905,'Line labels give elements or pixels per chunk. Three trials per size. '+('K and M denote binary multiples.' if speed else 'See the tables for ties and sustained leads.'),17)
    save('blocks/'+('speedup' if speed else 'crossover'))
