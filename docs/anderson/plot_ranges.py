"""From docs/anderson, render range comparisons and print Markdown."""
import csv
from collections import defaultdict
from itertools import accumulate
from math import log10
from statistics import median
from chart import parts, path, label, dot, ink, grid, teal, orange, save

counts = [1,16,64,256,1024]
widths = [1024,4096]
series = [('cpp','psac','PSAC++','#7546a2'), ('rs','dd','Demanded',orange),
          ('cpp','walk','C++ walk','#2276aa'), ('rs','walk','Rust walk',teal),
          ('cpp','index','C++ index','#ac2965'), ('rs','index','Rust index','#678620'),
          ('cpp','fresh','C++ Fresh','#986637'), ('rs','fresh','Rust Fresh',ink)]
data = defaultdict(list)
answers = {}
with open('psac/ranges.csv') as f:
    for q,n,w,t,p,m,b,i,a,ns in list(csv.reader(f))[1:]:
        assert int(n)==1048576 and answers.setdefault((q,i),a)==a
        row = data[int(q),int(w),p,m,int(b),int(t)]
        assert len(row)==int(i)
        row.append(int(ns))
assert len(data)==800 and all(len(r)==33 for r in data.values())


def trials(q,w,p,m,b=1):
    return [data[q,w,p,m,b,t] for t in range(5)]


def costs(*key):
    return [sum(r[1:])/32000 for r in trials(*key)]


def curve(*key):
    return [median(v)/1e6 for v in zip(*(accumulate(r) for r in trials(*key)))]


def speed(q,w,p,m,b=1):
    return [x/y for x,y in zip(costs(q,w,p,'fresh',b),costs(q,w,p,m,b))]


print('# Range queries per shuffle at 1 MiB')
print('\nFive trials. Startup includes the initial queries. Step cost includes one shuffle and all queries. Speedup divides same-language Fresh time by policy time over 32 steps per trial. Cross-over gives the first sustained lead over Fresh on median cumulative curves. A dash means no sustained lead. Wins count trials with a lower 32-step cost than the same-language cached walk.\n')
for b in [0,1]:
    print(f'## Build {b+1}\n')
    print('| Queries | Node bytes | Policy | Startup ms | Step µs | Speedup [range] | Cross-over | Total ms | Wins vs walk |')
    print('|---:|---:|---|---:|---:|---:|---:|---:|---:|')
    for w in widths:
        for q in counts:
            for p,m,title,_ in series:
                k=q,w,p,m,b
                a=curve(*k)
                f=curve(q,w,p,'fresh',b)
                cross=1+max((i for i in range(33) if a[i]>=f[i]),default=-1)
                r=speed(*k)
                wins=sum(x<y for x,y in zip(costs(*k),costs(q,w,p,'walk',b)))
                print(f'| {q} | {w} | {title} | {a[0]:.4f} | {median(costs(*k)):.3f} | {median(r):.2f}× [{min(r):.2f}, {max(r):.2f}] | {cross if cross<=32 else "—"} | {a[-1]:.4f} | {wins if m!="walk" else "—"} |')
    if not b:
        print()

print('\n## When does a graph recoup startup against its cached walk?\n')
print('At 1,024 queries per step, first sustained lead on the median cumulative curves. A dash means none through 32 shuffles.\n')
print('| Build | Node bytes | Policy | First shuffle ahead |')
print('|---:|---:|---|---:|')
for b in [0,1]:
    for w in widths:
        for p,m,title,_ in series[:2]:
            a=curve(1024,w,p,m,b)
            walk=curve(1024,w,p,'walk',b)
            cross=1+max((i for i in range(33) if a[i]>=walk[i]),default=-1)
            print(f'| {b+1} | {w} | {title} | {cross if cross<=32 else "—"} |')

for plot in ['speedup','crossover','time']:
    cross = plot=='crossover'
    ratio = plot=='speedup'
    parts[:]=['<svg xmlns="http://www.w3.org/2000/svg" width="1440" height="770" font-family="DejaVu Sans"><rect width="100%" height="100%" fill="white"/>']
    label(40,54,{'speedup':'Speedup','crossover':'Cross-over','time':'Step time'}[plot],34,weight=700)
    lines=series if cross else series[:6]
    for j,(p,m,title,col) in enumerate(lines):
        x=266+146*j
        path([(x,46),(x+24,46)],col,4,extra='stroke-dasharray="6 4"' if p=='cpp' else '')
        label(x+30,52,title,17)
    if ratio:
        for mid,port in [(365,'C++'),(1065,'Rust')]:
            label(mid,109,port+' Fresh step time',22,'middle',weight=700)
            path([(mid-165,120),(mid+165,120)],ink,2)
            label(mid,151,port+' policy step time',22,'middle')
    else:
        label(40,123,'1,024 queries per shuffle · cumulative milliseconds including startup' if cross else
              'Microseconds for one shuffle and all its queries · excludes startup',24)
    lo,hi=(-2,4) if cross else ((-2,4) if ratio else (-1,3))
    for j,w in enumerate(widths):
        x=122+698*j
        label(x,209,f'{1048576//w:,} nodes · {w:,} bytes each',23,weight=700)
        def y(v):
            return 635-390*(v-lo)/(hi-lo)
        for v in range(lo,hi+1):
            path([(x,y(v)),(x+545,y(v))],ink if ratio and v==0 else grid)
            label(x-10,y(v)+5,f'{10**v:,}'+('×' if ratio else ''),17,'end')
        for i,t in enumerate([0,8,16,24,32] if cross else counts):
            label(x+i*545/4,668,str(t),18,'middle')
        for p,m,_,col in lines:
            row=curve(1024,w,p,m) if cross else [
                median(speed(q,w,p,m) if ratio else costs(q,w,p,m)) for q in counts]
            assert min(row)>=10**lo and max(row)<=10**hi,(plot,p,m,min(row),max(row))
            points=[(x+i*545/(len(row)-1),y(log10(v))) for i,v in enumerate(row)]
            path(points,col,3,extra='stroke-dasharray="8 5"' if p=='cpp' else '')
            if not cross:
                for a,b in points:
                    dot(a,b,col)
    label(40,732,'1 MiB · second build · log vertical scale · '+('shuffle number' if cross else 'queries per shuffle (tested counts)')+' · '+('above 1× beats Fresh' if ratio else 'lower is faster'),20)
    save('psac/ranges-'+plot)
