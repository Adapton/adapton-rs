"""Run from docs/anderson to draw the circuit experiments."""
import csv
import math
from itertools import accumulate
from statistics import median
from chart import ink, teal, orange, grid, parts, label, path, dot, save

sizes = [64, 256, 1024, 4096, 16384, 65536, 262144, 1048576]
crossover_size = 16384
samples = {}
names = []
with open("suite/runs.csv") as source:
    for row in csv.DictReader(source):
        name = row["case"]
        if name not in names:
            names.append(name)
        pair = samples.setdefault((name, int(row["n"]), int(row["pair"])), [[], []])
        assert len(pair[0]) == int(row["step"])
        for times,key in zip(pair, ("fresh_ns", "graph_ns")):
            times.append(int(row[key]))


def runs(name, size):
    return [samples[name, size, i] for i in range(3)]


def sizes_for(name):
    return sizes if name in ("Greedy tree", "Randomized tree", "List contraction", "BST filter") else sizes[:-1]


def stats(name):
    sizes = sizes_for(name)
    assert all(len(f) == len(g) and len(f) >= 33 for n in sizes for f,g in runs(name,n))
    ratios = [[sum(f[1:33])/sum(g[1:33]) for f,g in runs(name,n)] for n in sizes]
    curves = [list(map(median, zip(*(accumulate(r[j]) for r in runs(name, crossover_size)))))
              for j in (0, 1)]
    last = len(curves[0])-1
    held = 1 + max((i for i in range(last+1) if curves[0][i] <= curves[1][i]), default=-1)
    return ratios, curves, last, held


def panel(left, top, name, speed):
    ratios, curves, last, held = stats(name)
    label(left,top,name,20,weight=700)
    width, height = 490, 148
    bottom = top + 184
    if speed:
        sizes = sizes_for(name)
        low = min(-1, math.floor(math.log2(min(map(min,ratios)))))
        high = max(1, math.ceil(math.log2(max(map(max,ratios)))))
        x = lambda i: left + width*i/(len(sizes)-1)
        y = lambda v: bottom - height*(math.log2(v)-low)/(high-low)
        label(left+width,top,f"{median(ratios[-1]):,.3f}×",19,"end",teal,700)
        for e in (low,0,high):
            path([(left,y(2**e)),(left+width,y(2**e))],grid if e else ink,
                 extra='stroke-dasharray="5 4"' if e==0 else "")
            label(left-8,y(2**e)+5,f"{2**e:g}×",14,"end")
        for i,n in enumerate(sizes):
            label(x(i),bottom+22,f"{n:,}",12,"middle")
        points = lambda fn: [(x(i),y(fn(r))) for i,r in enumerate(ratios)]
        path(points(min)+points(max)[::-1],"none",fill="#bce5db")
        path(points(median),teal,3)
        for a,b in points(median):
            dot(a,b,teal)
    else:
        end = min(last,max(32,math.ceil(held*1.4/4)*4))
        peak = max(c[end] for c in curves)
        x = lambda i: left+width*i/end
        y = lambda v: bottom-height*v/peak
        caption = f"Edit {held}" if held <= last else f"No lead by {last}"
        label(left+width,top,caption,18,"end",ink,700)
        for k in (0,0.5,1):
            path([(left,y(peak*k)),(left+width,y(peak*k))],grid)
            label(left-8,y(peak*k)+5,f"{peak*k/1e6:.2f}",14,"end")
        for i in range(0,end+1,end//4):
            label(x(i),bottom+22,str(i),14,"middle")
        if held <= last:
            path([(x(held),top+36),(x(held),bottom)],ink,extra='stroke-dasharray="4 4"')
        for c,color in zip(curves,(orange,teal)):
            path([(x(i),y(c[i])) for i in range(end+1)],color,3)


for speed in (False, True):
    height = 134+252*((len(names)+1)//2)
    parts[:] = [f'<svg xmlns="http://www.w3.org/2000/svg" width="1340" height="{height}" font-family="DejaVu Sans">',
                '<rect width="100%" height="100%" fill="white"/>']
    label(42,43,"Speedup" if speed else "Cross-over",30,weight=700)
    if speed:
        label(42,80,"Fresh ÷ Adapton over 32 batches. Median and range of three pairs. Both axes use log scales. Labels show speedup at the last size.",17)
    else:
        label(42,80,"Fresh",18,color=orange,weight=700)
        label(115,80,"Adapton",18,color=teal,weight=700)
        label(220,80,"Median cumulative milliseconds by batch at n = 16,384. Markers show the first sustained lead.",17)
    for i,name in enumerate(names):
        panel(108+(i%2)*655,134+(i//2)*252,name,speed)
    save("suite/speedup" if speed else "suite/crossover")

print("# Speedup by input size")
print()
print("Each cell is the median Fresh / Adapton time ratio for the first 32 batches, excluding startup. "
      "Growth compares 262,144 to 16,384 for every row. A dash means the larger input was not measured.")
print()
print("| Case | " + " | ".join(f"{n:,}" for n in sizes) + " | Growth |")
print("|---|" + "---:|" * (len(sizes)+1))
for name in names:
    ratios = stats(name)[0]
    speeds = [median(values) for values in ratios]
    growth = speeds[sizes.index(262144)] / speeds[sizes.index(crossover_size)]
    cells = [f"{v:,.3f}×" for v in speeds] + ["—"]*(len(sizes)-len(speeds))
    print(f"| {name} | " + " | ".join(cells) + f" | {growth:.2f}× |")
print()
print(f"## Cross-over at {crossover_size:,}")
print()
print("| Case | First sustained lead | Batches observed |")
print("|---|---:|---:|")
for name in names:
    _, _, last, held = stats(name)
    print(f"| {name} | {held if held <= last else 'Unreached'} | {last} |")
