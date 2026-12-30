"""From docs/anderson, run python3 plot.py."""
import csv
import math
from statistics import median
from chart import ink, teal, orange, grid, parts, label, path, dot, save

runs = {}
with open("samples.csv") as source:
    for case, n, pair, step, f, g, answer in list(csv.reader(source))[1:]:
        run = runs.setdefault((case, int(n), int(pair)), [[], []])
        assert len(run[0]) == int(step)
        run[0].append(int(f))
        run[1].append(int(g))

if any(len(f) != (129 if n <= 4096 else 17) for (_, n, _), (f, _) in runs.items()):
    raise ValueError("incomplete trace")

def pairs(case, n):
    return [runs[case, n, i] for i in range(6)]


def ratios(case, n):
    return [sum(f[1:17]) / sum(g[1:17]) for f, g in pairs(case, n)]


def panel(case, left, speed):
    right = left + 515
    title = "String fingerprint" if case == "hash" else "Spellcheck"
    unit = "256-byte blocks" if case == "hash" else "16-byte candidates"
    label(left, 133, title, 22, weight=700)
    label(left+257, 567, unit if speed else "Edits", 18, "middle")
    if speed:
        values = [ratios(case, 2**i) for i in range(4, 21)]
        low = min(-1, math.floor(math.log2(min(map(min, values)))))
        high = max(1, math.ceil(math.log2(max(map(max, values)))))
        x = lambda i: left + 515*i/16
        y = lambda v: 505 - 320*(math.log2(v)-low)/(high-low)
        for i in range(low, high+1):
            if i % 2 and high-low > 9:
                continue
            path([(left,y(2**i)), (right,y(2**i))], grid if i else ink,
                 extra='stroke-dasharray="6 4"' if not i else "")
            label(left-10, y(2**i)+5, f"{2**i:g}×", 15, "end")
        for i in range(0, 17, 4):
            label(x(i), 532, f"{2**(i+4):,}", 16, "middle")
        points = lambda fn: [(x(i), y(fn(v))) for i,v in enumerate(values)]
        path(points(min)+points(max)[::-1], "none", fill="#bce5db")
        path(points(median), teal, 3)
        for a,b in points(median):
            dot(a,b,teal)
        label(right, 160, f"{median(values[-1]):,.1f}× at 1,048,576", 18, "end", teal, 700)
        return

    data = pairs(case, 2**20)
    costs = [[median(sum(run[j][:i+1]) for run in data)/1e9 for i in range(17)] for j in (0,1)]
    start = [c[0] for c in costs]
    slope = [median(sum(run[j][1:])/16 for run in data)/1e9 for j in (0,1)]
    held = 1 + max((i for i in range(17) if costs[1][i] >= costs[0][i]), default=-1)
    end = 16
    print(case, "held", held, "start s", start, "edit s", slope,
          "speedup", [round(median(ratios(case, 2**i)),2) for i in range(4,21)])
    label(left, 160, "256 MiB" if case == "hash" else "1,048,576 words", 16)
    label(right, 160, f"Lead from edit {held}" if held <= end else "No lead by edit 16", 17, "end", teal, 700)
    top = math.ceil(max(max(costs[j][end], start[j]+end*slope[j]) for j in (0,1))/5)*5
    x = lambda i: left + 515*i/end
    y = lambda v: 505 - 320*v/top
    for i in range(6):
        v = i*top/5
        path([(left,y(v)), (right,y(v))], grid)
        label(left-10, y(v)+5, f"{v:g} s", 15, "end")
    for i in range(0,end+1,end//4):
        label(x(i), 532, str(i), 16, "middle")
    if held <= end:
        path([(x(held),185),(x(held),505)], ink, extra='stroke-dasharray="4 4"')
    for j,color in enumerate([orange,teal]):
        path([(left,y(start[j])),(right,y(start[j]+end*slope[j]))],color,3)
        for i in range(end+1):
            dot(x(i), y(costs[j][i]), color)


for speed in [False, True]:
    parts[:] = ['<svg xmlns="http://www.w3.org/2000/svg" width="1340" height="600" font-family="DejaVu Sans">',
             '<rect width="100%" height="100%" fill="white"/>']
    title = "Speedup" if speed else "Cross-over"
    label(42, 46, title, 30, weight=700)
    if speed:
        label(42, 82, "Fresh ÷ Adapton over 16 edits, excluding startup. Median and range of six paired runs. Both axes use log scales.", 18)
    else:
        label(42, 82, "Fresh", 18, color=orange, weight=700)
        label(115, 82, "Adapton", 18, color=teal, weight=700)
        label(226, 82, "Dots show median cumulative times. Lines use median startup and per-edit costs. Six pairs.", 18)
    panel("hash", 105, speed)
    panel("spell", 770, speed)
    save("speedup" if speed else "crossover")
