"""Render batch-size curves and print the long-form median table."""
from collections import defaultdict
import csv
import math
from statistics import median
from chart import ink, teal, orange, grid, parts, label, path, dot, save

sizes = [4096, 16384, 65536, 262144]
colors = {"clustered":teal, "random":"#6350af", "scattered":orange}
data = defaultdict(list)
with open("suite/batches.csv") as source:
    for r in csv.DictReader(source):
        n, k = int(r["n"]), int(r["k"])
        if k:
            assert r["predicted"] == r["reevaluations"] and int(r["misses"]) == 0
            data[n,k,r["layout"]].append((int(r["fresh_ns"])/int(r["graph_ns"]),
                                        int(r["reevaluations"]), int(r["signals"]), int(r["checks"])))


def values(n, k, kind, field):
    trials = data[n,k,kind]
    assert len(trials) == 3
    return [row[field] for row in trials]


def draw(field, by_size=False):
    parts[:] = ['<svg xmlns="http://www.w3.org/2000/svg" width="1400" height="940" font-family="DejaVu Sans">',
                '<rect width="100%" height="100%" fill="white"/>']
    title = "Speedup by input size" if by_size else "Speedup by batch size"
    label(40,46,"Thunk reevaluations by batch size" if field else title,30,weight=700)
    subtitle = ("Fresh ÷ Adapton for one batch, excluding startup. Dashed line at parity." if field == 0
                else "Separate counter runs. Dashed reference shows k log₂(1 + n/k), with no fitted constant.")
    label(40,84,subtitle + " Median of three trials. Both axes use log scales.",18)
    for j,(kind,color) in enumerate(colors.items()):
        x = 40+200*j
        path([(x,120),(x+36,120)],color,4)
        label(x+47,126,kind.capitalize(),18,weight=700,color=color)
    label(1350,126,"n = spine vertices     ·     k = edited pendants",17,"end")
    for i,fixed in enumerate([8, 64, 256, 1024] if by_size else sizes):
        left = 110 + i%2*690
        top = 205 + i//2*385
        width, height = 545, 254
        xs = sizes if by_size else [2**j for j in range(fixed.bit_length()-2)]
        pairs = [(x,fixed) if by_size else (fixed,x) for x in xs]
        series = {kind:[median(values(n,k,kind,field)) for n,k in pairs] for kind in colors}
        all_y = sum(series.values(),[])
        reference = [k*math.log2(1+n/k) if field else 1 for n,k in pairs]
        low = math.floor(math.log2(min(all_y+reference)))
        high = math.ceil(math.log2(max(all_y+reference)))
        x = lambda k: left + width*math.log2(k/xs[0])/math.log2(xs[-1]/xs[0])
        y = lambda v: top + height*(high-math.log2(v))/(high-low)
        label(left,top-23,f"k = {fixed:,}" if by_size else f"n = {fixed:,}",21,weight=700)
        step = math.ceil((high-low)/5)
        for exp in range(low,high+1):
            if exp % step:
                continue
            v = 2**exp
            path([(left,y(v)),(left+width,y(v))],grid)
            label(left-9,y(v)+5,f"{v:,.0f}" if field else f"{v:.3g}×",15,"end")
        for k in xs:
            if by_size or math.log2(k)%4 == 0 or k==xs[-1]:
                label(x(k),top+height+25,f"{k:,}",15,"middle")
        label(left+width/2,top+height+53,"Input size (n)" if by_size else "Batch size (k)",16,"middle")
        path([(x(k),y(v)) for k,v in zip(xs,reference)],ink,1.5,extra='stroke-dasharray="6 5"')
        for kind,ys in series.items():
            points = [(x(k),y(v)) for k,v in zip(xs,ys)]
            path(points,colors[kind],3)
            for a,b in points:
                dot(a,b,colors[kind])
    name = "batch-scaling" if by_size else "batch-speedup"
    save("suite/" + ("batch-work" if field else name))


draw(0, by_size=True)
draw(0)
draw(1)
print("# Batch measurements\n")
print("Speedup is Fresh time divided by Adapton time. The bracketed interval spans the three trials. All other columns show medians.\n")
print("| n | k | Layout | Speedup [range] | Reevaluations | Signals | Checks | k log₂(1 + n/k) |")
print("|---:|---:|---|---:|---:|---:|---:|---:|")
for n,k,kind in sorted(data):
    t = values(n,k,kind,0)
    counts = " | ".join(f"{median(values(n,k,kind,j)):,}" for j in range(1,4))
    print(f"| {n:,} | {k:,} | {kind} | {median(t):.3f}× [{min(t):.3f}, {max(t):.3f}] | {counts} | {k*math.log2(1+n/k):,.1f} |")
