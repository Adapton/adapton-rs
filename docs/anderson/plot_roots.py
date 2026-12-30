"""Run from docs/anderson. Print tables and render root query comparisons."""
import csv
from collections import defaultdict
from itertools import accumulate
from math import log10,ceil,floor
from statistics import median
from chart import parts, path, label, dot, ink, grid, teal, orange, save

sizes=[4096,16384,65536]
panels=[(s,q) for s in ['comb','binary'] for q in (8,256)]
series=[('psac','PSAC++','#7546a2'), ('4','Demanded jumps · 4',orange),
        ('64','Demanded comb · 64',teal), ('walk','C++ Fresh','#60778f'),
        ('0','Rust Fresh',ink)]
names={m:name for m,name,_ in series}
names.update({'8':'Demanded jumps · 8','16':'Demanded comb · 16','256':'Demanded comb · 256'})
data=defaultdict(list)
answers={}
with open('psac/roots.csv') as f:
    for n,s,q,t,p,m,i,a,ns in list(csv.reader(f))[1:]:
        assert answers.setdefault((n,s,q,i),a)==a
        r=data[int(n),s,int(q),m,int(t)]
        assert len(r)==int(i)
        r.append(int(ns))
assert len(data)==390 and all(len(r)==33 for r in data.values())


def fresh(m):
    return 'walk' if m in ('walk','psac') else '0'


def trials(n,s,q,m):
    return [data[n,s,q,m,t] for t in range(5)]


def curve(n,s,q,m):
    return [median(v)/1e6 for v in zip(*(accumulate(r) for r in trials(n,s,q,m)))]


def steps(n,s,q,m):
    return [sum(v[1:])/32000 for v in trials(n,s,q,m)]


def speed(n,s,q,m):
    return [a/b for a,b in zip(steps(n,s,q,fresh(m)),steps(n,s,q,m))]


def cross(n,s,q,m):
    a=curve(n,s,q,m)
    b=curve(n,s,q,fresh(m))
    return 1+max((i for i in range(33) if a[i]>=b[i]),default=-1)


print('# Root queries after paired cuts and links\n')
print('Five trials. Startup includes the initial queries. Step time is the median of trial means over 32 swaps. Speedup divides same-language Fresh walk time by policy time over those swaps, paired by trial. Cross-over is the first sustained lead on median cumulative curves. A dash means none through 32 swaps. Jump numbers are base rank thresholds. Comb numbers are layers per block.')
for s,q in panels:
    print(f'\n## {s.title()} · {q} queries\n')
    print('| Vertices | Policy | Startup ms | Step µs | Speedup [range] | Cross-over | Total ms |')
    print('|---:|---|---:|---:|---:|---:|---:|')
    for n in sizes:
        for m in ['walk','0','psac','4','8']+(['16','64','256'] if s=='comb' else []):
            key=n,s,q,m
            a=curve(*key)
            r=speed(*key)
            c=cross(*key)
            print(f'| {n:,} | {names[m]} | {a[0]:.4f} | {median(steps(*key)):.3f} | {median(r):.3f}× [{min(r):.3f}, {max(r):.3f}] | {c if c<=32 else "—"} | {a[-1]:.4f} |')
print('\n## Comb block choices\n')
print('| Vertices | Queries | Least total through 32 | Earliest cross-over (all ties) |')
print('|---:|---:|---:|---:|')
for n in sizes:
    for q in [8,256]:
        widths=['16','64','256']
        totals=[curve(n,'comb',q,m)[-1] for m in widths]
        leads=[cross(n,'comb',q,m) for m in widths]
        winners=', '.join(m for m,c in zip(widths,leads) if c==min(leads))
        print(f'| {n:,} | {q} | {widths[totals.index(min(totals))]} | {winners if min(leads)<=32 else "—"} |')

for ratio in [True,False]:
    parts[:]=['<svg xmlns="http://www.w3.org/2000/svg" width="1440" height="1060" font-family="DejaVu Sans"><rect width="100%" height="100%" fill="white"/>']
    label(40,54,'Speedup' if ratio else 'Cross-over',34,weight=700)
    lines=series[:3] if ratio else series
    for x,(m,title,col) in zip([310,485,773,1080,1260],lines):
        path([(x,46),(x+24,46)],col,4,extra='stroke-dasharray="6 4"' if fresh(m)=='walk' else '')
        label(x+30,52,title,17)
    if ratio:
        for mid,port,policy in [(365,'C++','PSAC++'),(1065,'Rust','Demanded')]:
            label(mid,108,port+' Fresh walk time',22,'middle',weight=700)
            path([(mid-165,119),(mid+165,119)],ink,2)
            label(mid,150,policy+' step time',22,'middle')
    else:
        label(40,128,'65,536 vertices · cumulative milliseconds from startup through 32 swaps',24)
    plots=[]
    for s,q in panels:
        plots.append([(m,col,[log10(x) for x in ([median(speed(n,s,q,m)) for n in sizes] if ratio else
                        curve(sizes[-1],s,q,m))]) for m,_,col in lines if m!='64' or s=='comb'])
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
        ticks=['4K','16K','64K'] if ratio else [0,8,16,24,32]
        for i,t in enumerate(ticks):
            label(x+i*530/(len(ticks)-1),bottom+30,str(t),17,'middle')
        for m,col,row in panel:
            points=[(x+i*530/(len(row)-1),y(v)) for i,v in enumerate(row)]
            path(points,col,3,extra='stroke-dasharray="8 5"' if fresh(m)=='walk' else '')
            if ratio:
                for a,b in points:
                    dot(a,b,col)
    label(40,1014,'One worker · log vertical scale · '+('vertices (binary K) · above 1× beats a fresh walk' if ratio else 'swap number · step 0 includes startup · lower is faster'),20)
    save('psac/roots-'+('speedup' if ratio else 'crossover'))

# Separate sweep at a common width. Change the denominator to the same
# computation rebuilt in a flat heap, including its query phase.
data.clear()
with open('psac/roots-controls.csv') as f:
    for n,s,q,t,p,m,i,a,ns in list(csv.reader(f))[1:]:
        assert answers.setdefault((n,s,q,i),a)==a
        r=data[int(n),s,int(q),m,int(t)]
        assert len(r)==int(i)
        r.append(int(ns))
assert len(data)==200 and all(len(r)==33 for r in data.values())
sizes+=[262144,1048576]
names.update({'1':'Rebuild','2':'Manual repair','0':'Parent walk','64':'Demanded'})


def gains(n,q,m):
    return [x/y for x,y in zip(steps(n,'comb',q,'1'),steps(n,'comb',q,m))]


print('\n## Matched comb controls · 64 layers per block\n')
print('Separate sweep. The numerator is now a complete rebuild of the flat contraction. Each step includes the same queries. Cross-over also uses rebuild.\n')
print('| Vertices | Queries | Policy | Startup ms | Step µs | Rebuild speedup [range] | Cross-over | Total ms |')
print('|---:|---:|---|---:|---:|---:|---:|---:|')
for q in [8,256]:
    for n in sizes:
        for m in ['0','1','2','64']:
            a=curve(n,'comb',q,m)
            b=curve(n,'comb',q,'1')
            r=gains(n,q,m)
            c=1+max((i for i in range(33) if a[i]>=b[i]),default=-1)
            print(f'| {n:,} | {q} | {names[m]} | {a[0]:.4f} | {median(steps(n,"comb",q,m)):.3f} | {median(r):.3f}× [{min(r):.3f}, {max(r):.3f}] | {c if c<=32 else "—"} | {a[-1]:.4f} |')

for ratio in [True,False]:
    parts[:]=['<svg xmlns="http://www.w3.org/2000/svg" width="1440" height="760" font-family="DejaVu Sans"><rect width="100%" height="100%" fill="white"/>']
    label(40,54,'Speedup' if ratio else 'Cross-over',34,weight=700)
    lines=[('64',teal),('2',orange)]+([] if ratio else [('1',ink)])
    for x,(m,col) in zip([415,690,985],lines):
        path([(x,46),(x+28,46)],col,4)
        label(x+38,52,names[m],20)
    if ratio:
        label(720,110,'Full comb rebuild and queries',22,'middle',weight=700)
        path([(500,120),(940,120)],ink,2)
        label(720,152,'Repair and queries',22,'middle')
    else:
        label(40,125,'1,048,576 vertices · cumulative milliseconds including startup',24)
    plots=[[(col,[log10(x) for x in ([median(gains(n,q,m)) for n in sizes] if ratio else
                   curve(sizes[-1],'comb',q,m))]) for m,col in lines] for q in [8,256]]
    values=[v for panel in plots for col,row in panel for v in row]
    lo,hi=floor(min(values)),ceil(max(values))
    for j,panel in enumerate(plots):
        x=125+700*j
        label(x,211,f'Combs · {[8,256][j]} queries',23,weight=700)
        def yy(v):
            return 615-360*(v-lo)/(hi-lo)
        for v in range(lo,hi+1):
            path([(x,yy(v)),(x+530,yy(v))],ink if ratio and v==0 else grid)
            label(x-10,yy(v)+5,f'{10**v:g}'+('×' if ratio else ''),17,'end')
        for i,t in enumerate(['4K','16K','64K','256K','1M'] if ratio else [0,8,16,24,32]):
            label(x+i*530/4,648,str(t),18,'middle')
        for col,row in panel:
            points=[(x+i*530/(len(row)-1),yy(v)) for i,v in enumerate(row)]
            path(points,col,3)
            if ratio:
                for a,b in points:
                    dot(a,b,col)
    label(40,720,'64 layers per block · log vertical scale · '+('vertices (binary K and M) · above 1× beats rebuild' if ratio else 'swap number · step 0 includes startup · lower is faster'),20)
    save('psac/roots-control-'+('speedup' if ratio else 'crossover'))
