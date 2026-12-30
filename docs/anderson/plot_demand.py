"""From docs/anderson, python3 -B plot_demand.py > blocks/demand.md."""
import csv
import sys
from collections import defaultdict
from itertools import accumulate
from math import log2, ceil, floor
from statistics import median
from chart import parts, path, dot, label, save, ink, orange, teal, grid

times = defaultdict(list)
work = defaultdict(list)
run = 'performance' if '--performance' in sys.argv else 'demand'
with open('blocks/'+run+'.csv') as f:
    for r in csv.DictReader(f):
        key = r['case'],int(r['n']),int(r['period']),r['mode']
        t = int(r['trial'])
        if t == 5:
            work[key].append((int(r['leaves']),int(r['joins'])))
        else:
            times[key,t].append(int(r['ns']))
cases=['List','Filter']
sizes=[16384,65536,262144,1048576]
periods=[1,8,32]
colors={'direct':orange,'group':'#7553ad','region':teal}
if any(k[-1]=='pair' for k in work):
    colors['pair']='#275daa'

def trials(k):
    rows=[times[k,t] for t in range(5)]
    assert all(len(row)==33 for row in rows)
    return rows

def ratio(k,base='direct'):
    return [sum(a[1:])/sum(b[1:]) for a,b in zip(trials(k[:-1]+(base,)),trials(k))]

def curve(k):
    return [median(t)/1e6 for t in zip(*(accumulate(r) for r in trials(k)))]

print('# Whole result plus an optional left-half result\n')
print('Ratios above one favor the row policy. Total includes startup through edit 16. Cross-over is the first strict cumulative median lead sustained through edit 32. Counts exclude startup.\n')
for c in cases:
    print('## '+c+'\n')
    print('| Elements | Period | Policy | Repair µs | Demanded / policy [range] | Fresh speedup | Startup ms | Total ms | Cross-over | Leaves | Joins |')
    print('|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|')
    for n in sizes:
        for p in periods:
            fresh=curve((c,n,p,'fresh'))
            for m in colors:
                k=c,n,p,m
                r=ratio(k)
                cum=curve(k)
                t=median(sum(a[1:]) for a in trials(k))/32000
                lead=1+max((i for i,(a,b) in enumerate(zip(cum,fresh)) if a>=b),default=-1)
                assert len(work[k])==33
                l,j=map(sum,zip(*work[k][1:]))
                print(f'| {n:,} | {p} | {"Demanded" if m=="direct" else m} | {t:.3f} | {median(r):.2f}× [{min(r):.2f}, {max(r):.2f}] | {median(ratio(k,"fresh")):.2f}× | {cum[0]:.4f} | {cum[16]:.4f} | {lead if lead<=32 else "—"} | {l} | {j} |')
    if c!=cases[-1]:
        print()

for baseline,title,numerator,control,suffix in [
    ('fresh','Speedup over Fresh','Fresh recomputation time','Fresh','-fresh'),
    ('direct','Gain over Demanded','Demanded repair time','Demanded',''),
]:
    parts[:]=['<svg xmlns="http://www.w3.org/2000/svg" width="1410" height="920" font-family="DejaVu Sans">','<rect width="100%" height="100%" fill="white"/>']
    label(42,53,title,33,weight=700)
    label(42,105,'Whole result every edit',22)
    label(42,137,'Left half as indicated below',22)
    label(708,88,numerator,26,'middle',teal,700)
    path([(480,102),(936,102)],ink,3)
    label(708,136,'Policy repair time',26,'middle',ink,700)
    label(990,100,'Above 1× favors the policy',20)
    label(990,132,'Below 1× favors '+control,20)

    for i,(m,col) in enumerate(colors.items()):
        x=650+182*i
        path([(x,42),(x+26,42)],col,4)
        label(x+32,48,dict(direct='Demanded',group='Group',region='Bundled',pair='Pair')[m],18)
    values={k:log2(median(ratio(k,baseline))) for k in work if k[-1] in colors}
    lo=min(0 if baseline=="fresh" else -1,floor(min(values.values())))
    hi=max(1,ceil(max(values.values())))
    for i,c in enumerate(cases):
        for j,p in enumerate(periods):
            x,y=86+462*j,240+i*329
            label(x,y-28,c+' · '+['every edit','every eighth edit','final edit only'][j],20,weight=700)
            def yy(v):
                return y+223*(hi-v)/(hi-lo)
            for v in range(lo,hi+1,2 if hi-lo>=10 else 1):
                path([(x,yy(v)),(x+360,yy(v))],ink if v==0 else grid)
                label(x-9,yy(v)+5,f'{2**v:g}×',15,'end')
            for b,t in enumerate(['16K','64K','256K','1M']):
                label(x+b*120,y+250,t,16,'middle')
            for m,col in colors.items():
                points=[(x+120*b,yy(values[c,n,p,m])) for b,n in enumerate(sizes)]
                path(points,col,3)
                for a,b in points:
                    dot(a,b,col)
    label(42,884,'Input size (binary K and M) · width 1,024 · log scale · median of five paired ratios over 32 edits · startup excluded',18)
    save('blocks/'+run+suffix)
