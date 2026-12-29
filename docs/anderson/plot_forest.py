"""Run from docs/anderson. Report both tuning objectives and fixed-width curves."""
import argparse
import csv
import math
from collections import defaultdict
from itertools import accumulate
from statistics import median
from chart import ink, teal, orange, grid, parts, label, path, dot, save

parser = argparse.ArgumentParser()
parser.add_argument("--trees",action="store_true",help="use the general branching forest")
trees = parser.parse_args().trees
directory = "trees" if trees else "forest"
units = "vertices" if trees else "spine vertices"
actions = "edits" if trees else "exchanges"
sizes = [16384,65536,262144,1048576]
layouts = {"position":"#ad4e17", "vertex":"#60718e", "local":"#7a4ab8", "round":teal}
names = {"position":"Position", "vertex":"Vertex leaves", "local":"Private rounds", "round":"Shared rounds"}
times = defaultdict(list)
work = defaultdict(list)
with open(f"{directory}/samples.csv") as source:
    for r in csv.DictReader(source):
        n,d,t,s,w,i = (int(r[k]) for k in ("vertices" if trees else "spine","demand","trial","random","width","step"))
        key = n,d,s,r["policy"],w
        if t == 3:
            assert len(work[key]) == i
            work[key].append(tuple(int(r[k]) for k in ("gets","misses","reevals","checks")))
        else:
            assert len(times[key,t]) == i
            times[key,t].append(int(r["ns"]))


def elapsed(key):
    trials = [times[key,t] for t in range(3)]
    assert all(len(row) == 33 for row in trials), key
    totals = list(map(median,zip(*(accumulate(row) for row in trials))))
    return [x/1e6 for x in totals], [sum(row[1:]) for row in trials]


def lead(a,b):
    return 1+max((i for i in range(33) if a[i]>=b[i]),default=-1)


def record(n,d,s,policy,w):
    key = n,d,s,policy,w
    assert len(work[key]) == 33
    fresh,f = elapsed((n,d,s,"fresh",w))
    scan,b = elapsed((n,d,0,"scan",0))
    curve,a = elapsed(key)
    ratio = lambda baseline: [x/y for x,y in zip(baseline,a)]
    return curve,ratio(f),ratio(b),lead(curve,fresh),lead(curve,scan),tuple(map(sum,zip(*work[key][1:])))


def fmt(x):
    return str(x) if x<=32 else "—"


def best(rows,j):
    value = min(row[j] for row in rows.values())
    if value>32:
        return "—"
    return f"{value} ("+", ".join(str(w) for w,row in rows.items() if row[j]==value)+")"


def render(speed):
    parts[:] = ['<svg xmlns="http://www.w3.org/2000/svg" width="1400" height="970" font-family="DejaVu Sans">',
                '<rect width="100%" height="100%" fill="white"/>']
    label(40,45,"Speedup" if speed else "Cross-over",30,weight=700)
    subtitle = (f"Fresh ÷ Adapton over 32 {actions}, excluding startup. Median of three paired ratios. Log scales."
                if speed else f"Shared rounds at 1,048,576 {units}. Median cumulative time, including startup. Three paired trials.")
    label(40,83,subtitle + (" Target 1,024 events." if trees else " Target width 1,024."),18)
    colors = layouts if speed else {"Fresh":orange, "Direct walk":"#60718e", "Shared rounds":teal}
    for i,(key,color) in enumerate(colors.items()):
        x = 40+255*i
        path([(x,119),(x+32,119)],color,4)
        label(x+45,125,names.get(key,key),17,color=color,weight=700)
    for s in (0,1):
        for j,d in enumerate((1,8)):
            left,top = 110+690*j,205+390*s
            bottom,width = top+246,525
            title = ("Hashed" if s else "Deterministic") + (" · one query set" if d==1 else " · eight query sets")
            label(left,top-22,title,19,weight=700)
            if speed:
                lines = [[median(record(n,d,s,p,1024)[1]) for n in sizes] for p in colors]
                low = min(-1,math.floor(math.log2(min(map(min,lines)))))
                high = max(1,math.ceil(math.log2(max(map(max,lines)))))
                x = lambda i:left+width*i/3
                y = lambda v:bottom-246*(math.log2(v)-low)/(high-low)
                ticks = [2**e for e in range(low,high+1) if e%math.ceil((high-low)/5)==0]
                labels = [(x(i),f"{n:,}") for i,n in enumerate(sizes)]
                path([(left,y(1)),(left+width,y(1))],ink,extra='stroke-dasharray="5 4"')
            else:
                n = sizes[-1]
                a,_,_,held,_,_ = record(n,d,s,"round",1024)
                lines = [elapsed((n,d,s,"fresh",1024))[0],elapsed((n,d,0,"scan",0))[0],a]
                peak = max(row[-1] for row in lines)
                x = lambda i:left+width*i/32
                y = lambda v:bottom-246*v/peak
                ticks = [i*peak/4 for i in range(5)]
                labels = [(x(i),str(i)) for i in range(0,33,4)]
                if held<=32:
                    path([(x(held),top),(x(held),bottom)],ink,extra='stroke-dasharray="5 4"')
                label(left+width,top-22,f"vs Fresh: {fmt(held)}",15,"end")
            for v in ticks:
                if not speed or v!=1:
                    path([(left,y(v)),(left+width,y(v))],grid)
                label(left-9,y(v)+5,f"{v:g}×" if speed else f"{v:.1f} ms",15,"end")
            for xx,caption in labels:
                label(xx,bottom+25,caption,15,"middle")
            label(left+width/2,bottom+56,units.capitalize() if speed else actions.capitalize(),16,"middle")
            for color,line in zip(colors.values(),lines):
                points = [(x(i),y(v)) for i,v in enumerate(line)]
                path(points,color,3)
                if speed:
                    for xx,yy in points:
                        dot(xx,yy,color)
    save(directory + ("/speedup" if speed else "/crossover"))


render(True)
render(False)
print("# Dynamic rooted trees\n" if trees else "# Structural edits\n")
print(f"Minimum cumulative cost includes startup and 16 {actions}. Each cross-over column reports the first sustained lead through 32, with every tied width in parentheses. A dash indicates no lead.\n")
details = []
for n in sizes:
    print(f"## {n:,} {units}\n")
    print("| Demand | Schedule | Naming | Best width | Total (ms) | First vs Fresh | First vs walk |")
    print("|---:|---|---|---:|---:|---|---|")
    for d in (1,8):
        for s in (0,1):
            for p in layouts:
                rows = {w:record(n,d,s,p,w) for w in (64,256,1024,4096,16384) if (n,d,s,p,w) in work}
                width = min(rows,key=lambda w:rows[w][0][16])
                desc = f"{d} | {'Hashed' if s else 'Deterministic'} | {names[p]}"
                print(f"| {desc} | {width} | {rows[width][0][16]:.3f} | {best(rows,3)} | {best(rows,4)} |")
                for w,(curve,ratio,walk,h1,h2,counts) in rows.items():
                    span = f"{median(ratio):.2f}× [{min(ratio):.2f}, {max(ratio):.2f}]"
                    details.append(f"| {n:,} | {desc} | {w} | {curve[16]:.3f} | {fmt(h1)} | {fmt(h2)} | {span} | {median(walk):.2f}× | "+" | ".join(f"{v:,}" for v in counts)+" |")
    print()
print("## Timings and work by target width\n")
print(f"Speedup excludes startup. Brackets give the range of three trials. Work counts sum all 32 {actions} in a separate run.\n")
reads = "Page reads" if trees else "Link reads"
print(f"| n | Demand | Schedule | Naming | Width | Total (ms) | First vs Fresh | First vs walk | Fresh speedup | Walk speedup | {reads} | Misses | Reevaluations | Checks |")
print("|---:|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
print("\n".join(details))
