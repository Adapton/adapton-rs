"""Run in docs/anderson. Print the measurement table and render two figures."""
import csv
from collections import defaultdict
from itertools import accumulate
from math import log10
from statistics import median
from chart import parts, path, label, dot, ink, grid, teal, orange, save

sizes = [16384, 65536, 262144, 1048576]
widths = [1024, 4096]
series = [('cpp','psac','PSAC++','#7546a2'), ('rs','dd','Demanded',orange),
          ('cpp','walk','C++ walk','#2276aa'), ('rs','walk','Rust walk',teal),
          ('cpp','fresh','C++ Fresh','#986637'), ('rs','fresh','Rust Fresh',ink)]
samples = defaultdict(list)
answers = {}
with open('psac/splice.csv') as f:
    for n,w,t,p,m,b,i,a,ns in list(csv.reader(f))[1:]:
        key = int(n),int(w),p,m,int(b),int(t)
        assert len(samples[key]) == int(i)
        assert answers.setdefault((n,i), a) == a
        samples[key].append(int(ns))
assert len(samples) == 480 and all(len(v)==33 for v in samples.values())


def rows(n,w,p,m,b):
    return [samples[n,w,p,m,b,t] for t in range(5)]


def curve(n,w,p,m,b):
    return [median(x)/1e6 for x in zip(*(accumulate(r) for r in rows(n,w,p,m,b)))]


def repairs(n,w,p,m,b):
    return [sum(r[1:])/32000 for r in rows(n,w,p,m,b)]


def ratios(n,w,p,m,b):
    return [x/y for x,y in zip(repairs(n,w,p,'fresh',b), repairs(n,w,p,m,b))]


print('# Cut and splice\n')
print('Five repetitions per row. Startup and cumulative times are medians. Repair is the median of trial means across 32 edits. Speedup divides same-language Fresh time by policy time across those edits, paired by trial. Cross-over is the first sustained lead over Fresh through step 32. A dash means no lead.\n')
for b in [0,1]:
    print(f'## Build {b+1}\n')
    print('| Bytes | Width | Policy | Startup ms | Repair µs | Speedup [range] | Cross-over | Total ms |')
    print('|---:|---:|---|---:|---:|---:|---:|---:|')
    for n in sizes:
        for w in widths:
            for p,m,title,_ in series:
                a = curve(n,w,p,m,b)
                fresh = curve(n,w,p,'fresh',b)
                cross = 1+max((i for i in range(33) if a[i]>=fresh[i]),default=-1)
                r = ratios(n,w,p,m,b)
                print(f'| {n:,} | {w} | {title} | {a[0]:.4f} | {median(repairs(n,w,p,m,b)):.3f} | {median(r):.2f}× [{min(r):.2f}, {max(r):.2f}] | {cross if cross<=32 else "—"} | {a[-1]:.4f} |')
    if b == 0: print()

for speed in [True,False]:
    parts[:]=['<svg xmlns="http://www.w3.org/2000/svg" width="1400" height="720" font-family="DejaVu Sans"><rect width="100%" height="100%" fill="white"/>']
    label(40,52,'Speedup' if speed else 'Cross-over',34,weight=700)
    lines = series[:4] if speed else series
    for j,(p,m,title,col) in enumerate(lines):
        x = 300+180*j
        path([(x,45),(x+30,45)],col,4,extra='stroke-dasharray="7 4"' if p=='cpp' else '')
        label(x+37,51,title,18)
    for j,w in enumerate(widths):
        x = 110+j*675
        if speed:
            mid=350+j*680
            label(mid,100,['C++ Fresh time','Rust Fresh time'][j],22,'middle',weight=700)
            path([(mid-180,111),(mid+180,111)],ink,2)
            label(mid,140,['PSAC++ or C++ walk time','Demanded or Rust walk time'][j],22,'middle')
        elif j==0:
            label(40,125,'1M bytes · cumulative milliseconds from startup through 32 edits · lower is faster',24)
        label(x,202,f'{w:,} bytes per node',23,weight=700)
        data = [[log10(median(ratios(n,w,p,m,1))) for n in sizes] if speed else
                curve(sizes[-1],w,p,m,1) for p,m,_,_ in lines]
        lo = -2 if speed else 0
        hi = 3 if speed else 1.06*max(map(max,data))
        assert lo <= min(map(min,data)) and max(map(max,data)) <= hi
        def y(v):
            return 590-350*(v-lo)/(hi-lo)
        for v in range(lo,hi+1) if speed else [i*hi/5 for i in range(6)]:
            path([(x,y(v)),(x+545,y(v))],ink if v==0 else grid)
            label(x-10,y(v)+5,f'{10**v:g}×' if speed else f'{v:.2f}',17,'end')
        ticks = ['16K','64K','256K','1M'] if speed else [0,8,16,24,32]
        for i,t in enumerate(ticks):
            label(x+i*545/(len(ticks)-1),622,str(t),18,'middle')
        for (p,m,_,col),row in zip(lines,data):
            points=[(x+i*545/(len(row)-1),y(v)) for i,v in enumerate(row)]
            path(points,col,3,extra='stroke-dasharray="8 5"' if p=='cpp' else '')
            if speed:
                for a,b in points:
                    dot(a,b,col)
    label(40,683,'Cut and splice · second build · five trials · '+('log scale · input bytes (binary K and M) · above 1× beats Fresh' if speed else 'edit 0 includes startup · see tables for first build'),20)
    save('psac/splice-'+('speedup' if speed else 'crossover'))
