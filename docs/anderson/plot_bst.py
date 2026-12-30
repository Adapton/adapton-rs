"""From docs/anderson, render the structural BST study and print its tables."""
import csv
import sys
from collections import defaultdict
from itertools import accumulate
from math import log10, floor, ceil
from statistics import median
from chart import parts, path, label, dot, ink, grid, teal, orange, save

sizes = [2**k-1 for k in (14,16,18,20)]
def capacities(n,k):
    return sorted({w for size,batch,w,*_ in data if (size,batch)==(n,k) and w})
series = [('cpp','psac','PSAC++','#7546a2'), ('rs','dd','Demanded',orange),
          ('cpp','set','std::set','#2276aa'), ('rs','set','BTreeSet',teal),
          ('cpp','fresh','C++ Fresh','#986637'), ('rs','fresh','Rust Fresh',ink)]
data = defaultdict(list)
answers = {}
with open(sys.argv[1] if len(sys.argv)>1 else 'psac/bst.csv') as f:
    for n,k,w,t,p,m,b,i,a,ns in list(csv.reader(f))[1:]:
        assert answers.setdefault((n,k,i),a)==a
        row=data[int(n),int(k),int(w),p,m,int(b),int(t)]
        assert len(row)==int(i)
        row.append(int(ns))
assert len(data)==660 and all(len(r)==33 for r in data.values())


def rows(n,k,w,p,m,b):
    return [data[n,k,w if m in ('psac','dd') else 0,p,m,b,t] for t in range(5)]


def costs(*key,lo=1,hi=33):
    return [sum(r[lo:hi])/((hi-lo)*1000) for r in rows(*key)]


def curve(*key):
    return [median(v)/1e6 for v in zip(*(accumulate(r) for r in rows(*key)))]


def speed(n,k,w,p,m,b):
    return [x/y for x,y in zip(costs(n,k,0,p,'fresh',b),costs(n,k,w,p,m,b))]


def cross(n,k,w,p,m,b):
    a=curve(n,k,w,p,m,b)
    f=curve(n,k,0,p,'fresh',b)
    return 1+max((i for i in range(33) if a[i]>=f[i]),default=-1)


print('# BST splits and inverse merges\n')
print('Five trials. Step times are medians of trial means. Speedup divides same-language Fresh time by policy time over 32 steps, paired by trial. Cross-over is the first sustained lead over Fresh through step 32 on median cumulative curves. A dash means none. Width is the maximum keys per leaf. Zero means inapplicable.\n')
for b in [0,1]:
    print(f'## Build {b+1}\n')
    print('| Initial keys | Batch | Width | Policy | Startup ms | Insert µs | Delete µs | Step µs | Speedup [range] | Cross-over | Total ms |')
    print('|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|')
    for n,k in [(n,1) for n in sizes]+[(sizes[-1],16)]:
        for p,m,title,_ in series:
            for w in (capacities(n,k) if m in ('psac','dd') else [0]):
                key=n,k,w,p,m,b
                a=curve(*key)
                r=speed(*key)
                c=cross(*key)
                print(f'| {n:,} | {k} | {w} | {title} | {a[0]:.4f} | {median(costs(*key,hi=17)):.3f} | {median(costs(*key,lo=17)):.3f} | {median(costs(*key)):.3f} | {median(r):.2f}× [{min(r):.2f}, {max(r):.2f}] | {c if c<=32 else "—"} | {a[-1]:.4f} |')
    print()
print('## Width choices at 1M\n')
print('All ties are listed. A dash means no width crosses within 32 steps.\n')
print('| Build | Batch | Policy | Least total through 32 | Earliest cross-over |')
print('|---:|---:|---|---:|---:|')
for b in [0,1]:
    for k in [1,16]:
        for p,m,title,_ in series[:2]:
            widths=capacities(sizes[-1],k)
            totals=[curve(sizes[-1],k,w,p,m,b)[-1] for w in widths]
            leads=[cross(sizes[-1],k,w,p,m,b) for w in widths]
            def best(values):
                return ', '.join(str(w) for w,v in zip(widths,values) if v==min(values))
            print(f'| {b+1} | {k} | {title} | {best(totals)} | {best(leads) if min(leads)<=32 else "—"} |')

if len(sys.argv)>1:
    sys.exit(0)

for plot in ['speedup','crossover','tuned-crossover','width']:
    crossplot=plot.endswith('crossover')
    ratio=plot=='speedup'
    parts[:]=['<svg xmlns="http://www.w3.org/2000/svg" width="1440" height="770" font-family="DejaVu Sans"><rect width="100%" height="100%" fill="white"/>']
    label(40,54,{'speedup':'Speedup','crossover':'Cross-over','tuned-crossover':'Cross-over','width':'Leaf capacity'}[plot],34,weight=700)
    lines=series if crossplot else series[:4] if ratio else series[:2]
    for j,(_,_,title,col) in enumerate(lines):
        x=330+175*j
        path([(x,46),(x+24,46)],col,4,extra='stroke-dasharray="6 4"' if j%2==0 else '')
        label(x+30,52,title,17)
    if ratio:
        for mid,port in [(365,'C++'),(1065,'Rust')]:
            label(mid,109,port+' Fresh step time',22,'middle',weight=700)
            path([(mid-165,120),(mid+165,120)],ink,2)
            label(mid,151,port+' policy step time',22,'middle')
    else:
        label(40,123,'1,048,575 initial keys · '+((('lowest total per graph' if plot=='tuned-crossover' else '127 keys per leaf') + ' · cumulative milliseconds including startup') if crossplot else 'milliseconds through 32 batches including startup'),24)
    panels=[]
    for j in range(2):
        panel=[]
        for p,m,_,_ in lines:
            if ratio:
                row=[median(speed(n,1,127,p,m,j)) for n in sizes]
            elif crossplot:
                k=[1,16][j]
                w=127
                if plot=='tuned-crossover' and m in ('psac','dd'):
                    w=min(capacities(sizes[-1],k),key=lambda z:curve(sizes[-1],k,z,p,m,1)[-1])
                row=curve(sizes[-1],k,w,p,m,1)
            else:
                row=[curve(sizes[-1],[1,16][j],w,p,m,1)[-1] for w in capacities(sizes[-1],[1,16][j])]
            panel.append([log10(v) for v in row])
        panels.append(panel)
    values=[v for panel in panels for row in panel for v in row]
    lo=floor(min(values))
    hi=ceil(max(values))
    if ratio:
        lo=min(lo,0)
    for j,panel in enumerate(panels):
        x=122+698*j
        label(x,209,(['First build','Second build'] if ratio else ['One key per step','16 keys per step'])[j],23,weight=700)
        def y(v):
            return 635-390*(v-lo)/(hi-lo)
        for v in range(lo,hi+1):
            path([(x,y(v)),(x+545,y(v))],ink if ratio and v==0 else grid)
            label(x-10,y(v)+5,f'{10**v:,}'+('×' if ratio else ''),17,'end')
        ticks=[0,8,16,24,32] if crossplot else ['16K','64K','256K','1M'] if ratio else capacities(sizes[-1],[1,16][j])
        for i,t in enumerate(ticks):
            label(x+i*545/(len(ticks)-1),668,str(t),18,'middle')
        for (p,m,_,col),row in zip(lines,panel):
            points=[(x+i*545/(len(row)-1),y(v)) for i,v in enumerate(row)]
            path(points,col,3,extra='stroke-dasharray="8 5"' if p=='cpp' else '')
            if not crossplot:
                for a,b in points:
                    dot(a,b,col)
    label(40,732,'Log vertical scale · '+('initial keys (rounded) · single edits · capacity 127 · above 1× beats Fresh' if ratio else
        'second build · '+('step 0 is startup · insert through 16, then delete' if crossplot else 'maximum keys per leaf')+' · lower is faster'),20)
    save('psac/bst-'+plot)
