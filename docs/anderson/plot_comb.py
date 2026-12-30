"""From docs/anderson, render the comb sweep and print its summary."""
import csv
import math
from collections import defaultdict
from itertools import accumulate
from statistics import median
from chart import ink, teal, orange, grid, parts, label, path, dot, save

sizes = (4096, 16384, 65536, 262144, 1048576)
colors = {"clustered":teal, "random":"#6350af", "scattered":orange}
samples = defaultdict(list)
startup = {}
with open("suite/comb-traces.csv") as f:
    for row in csv.DictReader(f):
        n, t, k, step, ns = (int(row[field]) for field in ("n","trial","k","step","ns"))
        layout = row["layout"]
        if step == 0:
            startup[n,t,layout] = ns
        else:
            run = samples[n,t,layout,k,row["kind"]]
            assert step == len(run)+1
            run.append(ns)


def curves(n,k,kind,layout):
    paired = []
    for t in range(3):
        run = samples[n,t,layout,k,kind]
        assert len(run) == 32
        paired.append(list(accumulate([startup[n,t,layout]]+run)))
    return list(map(median,zip(*paired))), [r[-1]-r[0] for r in paired]


def lead(a,b):
    return 1+max((i for i in range(33) if a[i]>=b[i]), default=-1)


def speedup(f,g):
    return median(x/y for x,y in zip(f,g))


def fmt(v):
    return str(v) if v <= 32 else "—"


summary = {}
for n in sizes:
    for k in (8,64):
        for kind in colors:
            fresh,ftime = curves(n,k,kind,"fresh")
            scan,stime = curves(n,k,kind,"scan")
            graph,gtime = curves(n,k,kind,"graph")
            rows = {}
            for e in range(n.bit_length()):
                width = 2**e
                cumulative,repair = curves(n,k,kind,str(width))
                rows[width] = (cumulative[16]/1e6,lead(cumulative,fresh),lead(cumulative,scan),
                               speedup(ftime,repair),speedup(stime,repair))
            best = min(rows,key=lambda w: rows[w][0])
            summary[n,k,kind] = (rows,best,graph[16]/1e6,lead(graph,fresh),fresh[16]/1e6,scan[16]/1e6)


def winners(rows,field):
    result = min(v[field] for v in rows.values())
    widths = [w for w,v in rows.items() if v[field]==result]
    if result > 32:
        return "—"
    return f"{result} ({', '.join(f'{w:,}' for w in widths)})"


print("# Comb chunk measurements\n")
print("Widths count spine vertices and their pendants. The total includes startup and 16 batches. The last two columns show the earliest sustained lead through batch 32, followed by every tied width in parentheses. A dash means no tested width held a lead.\n")
for n in sizes:
    print(f"## n = {n:,}\n")
    print("| k | Layout | Lowest-total width | Total (ms) | Fresh (ms) | Scan (ms) | Original graph (ms) | First vs Fresh | First vs scan |")
    print("|---:|---|---:|---:|---:|---:|---:|---|---|")
    for k in (8,64):
        for kind in colors:
            rows,best,old,_,fresh,scan = summary[n,k,kind]
            print(f"| {k} | {kind} | {best:,} | {rows[best][0]:.3f} | {fresh:.3f} | {scan:.3f} | {old:.3f} | {winners(rows,1)} | {winners(rows,2)} |")
    print()
print("## Every tested width\n")
print("Speedups exclude startup and use the median ratio of total times for 32 batches. Cross-over includes startup.\n")
print("| n | k | Layout | Width | Total (ms) | Cross-over vs Fresh | Cross-over vs scan | Speedup vs Fresh | Speedup vs scan |")
print("|---:|---:|---|---:|---:|---:|---:|---:|---:|")
for (n,k,kind),(rows,*_) in summary.items():
    for w,(total,f,s,sf,ss) in rows.items():
        print(f"| {n:,} | {k} | {kind} | {w:,} | {total:.3f} | {fmt(f)} | {fmt(s)} | {sf:.3f}× | {ss:.3f}× |")


def render(speed):
    parts[:] = ['<svg xmlns="http://www.w3.org/2000/svg" width="1400" height="960" font-family="DejaVu Sans">',
                '<rect width="100%" height="100%" fill="white"/>']
    label(40,45,"Speedup at a fixed width" if speed else "Chunk size and cross-over",30,weight=700)
    subtitle = ("256 spine vertices per chunk. Median of three paired ratios over 32 batches. Startup excluded. Dashed line at parity."
                if speed else "1,048,576 spine vertices. Total includes startup and 16 batches. Cross-over counts batches to a sustained lead through 32.")
    label(40,82,subtitle,18)
    for i,(kind,color) in enumerate(colors.items()):
        x = 40+205*i
        path([(x,117),(x+36,117)],color,3)
        label(x+48,123,kind.capitalize(),18,color=color,weight=700)
    for col,k in enumerate((8,64)):
        left = 105+col*690
        width, height = 535, 240
        for row in range(2):
            top = 206+390*row
            bottom = top+height
            if speed:
                title = ("Circuit Fresh" if row==0 else "Direct scan") + " ÷ Adapton"
                xs = sizes
                series = {kind:[summary[n,k,kind][0][256][3+row] for n in sizes] for kind in colors}
            else:
                title = "Cumulative time (ms)" if row==0 else "Cross-over against direct scan"
                xs = [2**i for i in range(sizes[-1].bit_length())]
                series = {kind:[summary[sizes[-1],k,kind][0][w][2*row] for w in xs] for kind in colors}
            label(left,top-26,f"{title}   ·   k = {k}",19,weight=700)
            x = lambda w: left + width*math.log2(w/xs[0])/math.log2(xs[-1]/xs[0])
            if not speed and row==1:
                ticks = [0,8,16,24,32,40]
                y = lambda v: bottom-height*(40 if v==33 else v)/40
                def tick(v):
                    return "None" if v==40 else str(v)
            else:
                vals = sum(series.values(),[]) + ([1] if speed else [])
                low = math.floor(math.log2(min(vals)))
                high = max(low+1,math.ceil(math.log2(max(vals))))
                y = lambda v: bottom-height*(math.log2(v)-low)/(high-low)
                ticks = [2**i for i in range(low,high+1) if i%math.ceil((high-low)/5)==0]
                def tick(v):
                    return f"{v:g}×" if speed else f"{v:g}"
            for v in ticks:
                path([(left,y(v)),(left+width,y(v))],grid)
                label(left-9,y(v)+5,tick(v),15,"end")
            if speed:
                path([(left,y(1)),(left+width,y(1))],ink,extra='stroke-dasharray="6 4"')
            for w in xs:
                if speed or math.log2(w)%4==0:
                    label(x(w),bottom+24,f"{w:,}",14,"middle")
            label(left+width/2,bottom+54,"Spine vertices" if speed else "Spine vertices per chunk",16,"middle")
            for j,(kind,ys) in enumerate(series.items()):
                points = [(x(w),y(v)) for w,v in zip(xs,ys)]
                if speed or row==0:
                    path(points,colors[kind],3)
                    for a,b in points:
                        dot(a,b,colors[kind])
                else:
                    # Separate coincident observations without joining censored values.
                    for a,b in points:
                        dot(a+(j-1)*8,b,colors[kind])
    save("suite/comb-speedup" if speed else "suite/comb-chunks")


render(False)
render(True)
