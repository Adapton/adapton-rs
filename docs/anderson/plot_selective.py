"""From docs/anderson run python3 -B plot_selective.py > blocks/selective.md."""
import csv
from collections import defaultdict
from itertools import accumulate
from math import log2, floor, ceil
from statistics import median
from chart import parts, path, label, dot, save, ink, teal, orange, grid

sizes = [102400,204800,409600,1024000]
shares = [1,5,10,25,50,100]
labels = {'fresh':'Fresh','direct':'Demanded','group':'Group (all)',
          'visible':'Group (visible)','region':'Region','deferred':'Region on read'}
colors = dict(zip(labels,[ink,orange,'#894ea4','#476ac3',teal,'#bd2767']))
rows = [(c,s) for c in ['List','Filter'] for s in ['fixed','moving']]
times = defaultdict(list)
rss = defaultdict(list)
counts = defaultdict(list)
with open('blocks/selective.csv') as f:
    for r in csv.DictReader(f):
        key = r['case'],r['schedule'],int(r['visible']),int(r['n']),r['mode']
        t,step = int(r['trial']),int(r['step'])
        if t==5:
            assert len(counts[key])==step
            counts[key].append((int(r['leaves']),int(r['joins']),int(r['observed'])))
        else:
            if not step:
                rss[key].append(int(r['rss_kib'])/1024)
            assert len(times[key,t])==step
            times[key,t].append(int(r['ns']))

def modes(s):
    return [m for m in labels if m!='visible' or s=='fixed']

def cross(a,b):
    start = max((i for i,(x,y) in enumerate(zip(a,b)) if x>=y),default=-1)+1
    return str(start) if start<=32 else '—'

repair, cumulative = {}, {}
for key in counts:
    runs = [times[key,t] for t in range(5)]
    assert all(len(t)==33 for t in [*runs,counts[key]])
    repair[key] = [sum(t[1:])/32000 for t in runs]
    cumulative[key] = [median(xs)/1e6 for xs in zip(*(accumulate(t) for t in runs))]

def ratio(k,base):
    return [a/b for a,b in zip(repair[k[:-1]+(base,)],repair[k])]

print('# Selective demand\n')
print('One hundred independent results. Visible is the percentage requested. Ratios are paired medians. The sustained lead includes startup and must last through edit 32. A dash means no lead. Counts exclude startup.\n')
for c,s in rows:
    print(f'## {c} · {s}\n')
    print('| Bytes | Visible | Policy | µs per edit | Fresh / policy | Demanded / policy [range] | DD beaten out of 5 | Startup ms | Total ms at 32 | First lead | Sustained lead | Peak MiB | Edits in view | Leaves | Joins | Dependency reads |')
    print('|---:'*2+'|---'+'|---:'*13+'|')
    for n in sizes:
        for v in shares:
            for m in modes(s):
                k = c,s,v,n,m
                curve = cumulative[k]
                l,j,seen = map(sum,zip(*counts[k][1:]))
                dd = ratio(k,'direct')
                wins = sum(x>1 for x in dd)
                baseline = cumulative[c,s,v,n,'fresh']
                first = next((i for i,(a,b) in enumerate(zip(curve,baseline)) if a<b),'—')
                lead = cross(curve,baseline)
                reads = str(l+2*j) if m!='fresh' else '—'
                print(f'| {n} | {v}% | {labels[m]} | {median(repair[k]):.3f} | {median(ratio(k,"fresh")):.2f}× | {median(dd):.3g}× [{min(dd):.3g}, {max(dd):.3g}] | {wins} | {curve[0]:.4f} | {curve[-1]:.4f} | {first} | {lead} | {median(rss[k]):.2f} | {seen} | {l} | {j} | {reads} |')
    if (c,s)!=rows[-1]:
        print()

for plot,title in [('speedup','Speedup over Fresh'),('crossover','Cross-over')]:
    parts[:]=['<svg xmlns="http://www.w3.org/2000/svg" width="1470" height="1400" font-family="DejaVu Sans">','<rect width="100%" height="100%" fill="white"/>']
    label(36,49,title,34,weight=700)
    total = plot=='crossover'
    if total:
        label(36,100,'Median cumulative milliseconds · startup at 0 · lower is faster',22)
    else:
        label(740,48,'Fresh recomputation time',25,'middle',teal,700)
        path([(525,60),(955,60)],ink,3)
        label(740,92,'Policy repair time',25,'middle',ink,700)
        label(1030,54,'Above 1× favors the policy',21)
        label(1030,87,'32 edits · startup excluded',19)
    label(36,145,'Policy',18,weight=700)
    legend = [m for m in labels if total or m!='fresh']
    for i,m in enumerate(legend):
        x = 120+220*i
        path([(x,139),(x+28,139)],colors[m],4)
        label(x+35,145,labels[m],19)
    for row,(c,s) in enumerate(rows):
        for col,v in enumerate([1,10,100]):
            x,y = 90+480*col,222+288*row
            label(x,y-22,f'{c} · {s} · {v}% read',21,weight=700)
            data = {}
            for m in modes(s):
                if m not in legend:
                    continue
                if total:
                    values = cumulative[c,s,v,sizes[-1],m]
                else:
                    values = [median(ratio((c,s,v,n,m),'fresh')) for n in sizes]
                data[m] = [log2(a) for a in values]
            low = floor(min(map(min,data.values())))
            high = ceil(max(map(max,data.values())))
            if not total:
                low,high = min(low,0),max(high,1)
            high = max(low+1, high)
            def yy(z):
                return y+193*(high-z)/(high-low)
            stride = ceil((high-low)/6)
            for power in range(low,high+1):
                if power%stride:
                    continue
                path([(x,yy(power)),(x+365,yy(power))],ink if power==0 and not total else grid)
                label(x-8,yy(power)+5,f'{2**power:.3g}'+('' if total else '×'),15,'end')
            for m,values in data.items():
                points=[(x+365*i/(len(values)-1),yy(z)) for i,z in enumerate(values)]
                path(points,colors[m],3)
                if not total:
                    for u,w in points:
                        dot(u,w,colors[m])
            ticks = [0,8,16,24,32] if total else [100,200,400,1000]
            for i,t in enumerate(ticks):
                label(x+365*i/(len(ticks)-1),y+219,t,16,'middle')
    axis = 'Completed edits · 1,024,000 bytes' if total else 'Input size in KiB · discrete sizes'
    label(36,1376,axis+' · log₂ y axes vary by panel · 100 roots · 1 KiB blocks · five paired trials · Group (visible) only in fixed panels',17)
    save('blocks/selective-'+plot)

# One common scale across all four panels for the selectivity comparison.
parts[:]=['<svg xmlns="http://www.w3.org/2000/svg" width="1400" height="935" font-family="DejaVu Sans">','<rect width="100%" height="100%" fill="white"/>']
label(40,53,'Gain over Demanded',32,weight=700)
label(689,45,'Demanded repair time',25,'middle',teal,700)
path([(488,57),(890,57)],ink,3)
label(689,88,'Standing policy repair time',24,'middle',ink,700)
label(944,48,'Above 1× favors Standing',21)
label(944,83,'Below 1× favors Demanded',21)
for i,m in enumerate(['group','visible','region','deferred']):
    x = 125+312*i
    path([(x,135),(x+36,135)],colors[m],4)
    label(x+46,141,labels[m],21)
curves = {(c,s,m): [log2(median(ratio((c,s,v,sizes[-1],m),'direct'))) for v in shares]
          for c,s in rows for m in modes(s) if m not in ('fresh','direct')}
lo = min(-1,floor(min(map(min,curves.values()))))
hi = max(1,ceil(max(map(max,curves.values()))))
for i,(c,s) in enumerate(rows):
    x,y = 106+i%2*676,224+i//2*337
    label(x,y-23,c+' · '+s,24,weight=700)
    def ypos(z):
        return y+241*(hi-z)/(hi-lo)
    for power in range(lo,hi+1):
        path([(x,ypos(power)),(x+540,ypos(power))],ink if power==0 else grid,2 if power==0 else 1)
        label(x-9,ypos(power)+6,f'{2**power:g}×',17,'end')
    for j,v in enumerate(shares):
        label(x+j*108,y+270,str(v)+'%',18,'middle')
    for m in modes(s):
        if (c,s,m) in curves:
            points = [(x+108*j,ypos(z)) for j,z in enumerate(curves[c,s,m])]
            path(points,colors[m],3)
            for u,w in points:
                dot(u,w,colors[m])
label(40,902,'Share read per edit · discrete levels · 1,024,000 bytes · log₂ scale · five paired trials · 32 edits · startup excluded',20)
save('blocks/selective-gain')

# Separately shuffled endpoint confirmation. Keep it out of the main plots.
repeat = defaultdict(list)
with open('blocks/selective-confirm.csv') as f:
    for r in csv.DictReader(f):
        k = r['case'],r['schedule'],int(r['visible']),int(r['n']),r['mode']
        i,t = int(r['trial']),int(r['step'])
        if i==5:
            assert counts[k][t] == (int(r['leaves']),int(r['joins']),int(r['observed']))
        else:
            assert t==len(repeat[k,i])
            repeat[k,i].append(int(r['ns']))
print('\n## Independently shuffled endpoints at 1,024,000 bytes\n')
print('| Client | Schedule | Visible | Policy | Demanded / policy, original | Repeat [range] | Repeat wins vs DD | Repeat total ms at 32 |')
print('|---|---|---:|---|---:|---:|---:|---:|')
for c,s in rows:
    for v in (1,100):
        for m in modes(s):
            k = c,s,v,sizes[-1],m
            runs = [repeat[k,i] for i in range(5)]
            assert all(len(t)==33 for t in runs)
            ratios = [sum(repeat[k[:-1]+('direct',),i][1:])/sum(t[1:]) for i,t in enumerate(runs)]
            print(f'| {c} | {s} | {v}% | {labels[m]} | {median(ratio(k,"direct")):.3g}× | {median(ratios):.3g}× [{min(ratios):.3g}, {max(ratios):.3g}] | {sum(a>1 for a in ratios)} | {median(map(sum,runs))/1e6:.4f} |')
