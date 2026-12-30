"""From docs/anderson, python3 -B plot_demand.py > blocks/demand.md."""
import csv
from collections import defaultdict
from itertools import accumulate
from math import log2, ceil, floor
from statistics import median
from chart import parts, path, dot, label, save, ink, orange, teal, grid

times = defaultdict(list)
work = defaultdict(list)
with open('blocks/demand.csv') as f:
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

print('# Secondary demand\n')
print('Ratios above one favor the row policy. Total includes startup through edit 16. Cross-over is the first strict cumulative median lead sustained through edit 32. Counts exclude startup.\n')
for c in cases:
    print('## '+c+'\n')
    print('| Elements | Period | Policy | Repair µs | Direct / policy [range] | Fresh speedup | Startup ms | Total ms | Cross-over | Leaves | Joins |')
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
                print(f'| {n:,} | {p} | {m} | {t:.3f} | {median(r):.2f}× [{min(r):.2f}, {max(r):.2f}] | {median(ratio(k,"fresh")):.2f}× | {cum[0]:.4f} | {cum[16]:.4f} | {lead if lead<=32 else "—"} | {l} | {j} |')
    if c!=cases[-1]:
        print()

parts[:]=['<svg xmlns="http://www.w3.org/2000/svg" width="1410" height="840" font-family="DejaVu Sans">','<rect width="100%" height="100%" fill="white"/>']
label(42,49,'Secondary demand',32,weight=700)
label(42,90,'Direct DCG time / policy time over 32 repairs · above 1× favors the policy · log scale',20)
for i,(m,col) in enumerate(colors.items()):
    x=650+182*i
    path([(x,42),(x+26,42)],col,4)
    label(x+32,48,dict(direct='Direct',group='Group',region='Bundled',pair='Pair')[m],18)
values={k:log2(median(ratio(k))) for k in work if k[-1] in colors}
lo=min(-1,floor(min(values.values())))
hi=max(1,ceil(max(values.values())))
for i,c in enumerate(cases):
    for j,p in enumerate(periods):
        x,y=86+462*j,168+i*327
        label(x,y-28,c+' · '+['every edit','every eighth edit','final edit only'][j],20,weight=700)
        def yy(v):
            return y+223*(hi-v)/(hi-lo)
        for v in range(lo,hi+1):
            path([(x,yy(v)),(x+360,yy(v))],ink if v==0 else grid)
            label(x-9,yy(v)+5,f'{2**v:g}×',15,'end')
        for b,t in enumerate(['16K','64K','256K','1M']):
            label(x+b*120,y+250,t,16,'middle')
        for m,col in colors.items():
            points=[(x+120*b,yy(values[c,n,p,m])) for b,n in enumerate(sizes)]
            path(points,col,3)
            for a,b in points:
                dot(a,b,col)
label(42,812,'Width 1,024 · median of five paired trials · whole input always demanded · binary K and M',17)
save('blocks/demand')
