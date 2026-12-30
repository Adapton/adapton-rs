"""Show both chunk objectives on the same measured layouts."""
from chart import ink, teal, orange, grid, parts, label, path, dot, save
from collections import defaultdict
import csv
from itertools import accumulate
from statistics import median

runs = defaultdict(list)
with open("chunk-traces.csv") as source:
    for row in csv.DictReader(source):
        if row["blocks"] == "1048576":
            key = row["case"], int(row["group"]), int(row["trial"])
            runs[key].append(int(row["ns"]))

parts[:] = ['<svg xmlns="http://www.w3.org/2000/svg" width="1340" height="674" font-family="DejaVu Sans">',
            '<rect width="100%" height="100%" fill="white"/>']
label(42,46,"Chunk size",30,weight=700)
label(42,83,"Median of three trials per layout. Total includes startup and 16 edits. Cross-over counts edits until a sustained lead over Fresh.",17)
for case,left,title,units in [("hash",105,"String fingerprint · 256 MiB","KiB"), ("spell",770,"Spellcheck · 1,048,576 words","words")]:
    curves = []
    groups = [0,1,4,16,64,256,1024,4096]
    for g in groups:
        traces = [list(accumulate(runs[case,g,t])) for t in range(3)]
        assert all(len(s)==17 for s in traces)
        curves.append(list(map(median,zip(*traces))))
    fresh = curves[0]
    costs = [c[-1]/1e6 for c in curves[1:]]
    held = [1+max((i for i in range(17) if c[i]>=fresh[i]),default=-1) for c in curves[1:]]
    x = lambda i: left + 500*i/6
    label(left,135,title,22,weight=700)
    for data,base,name,color in [(costs,354,"Cumulative time (ms)",teal),(held,565,"Cross-over (edits)",orange)]:
        label(left,base-170,name,18,weight=700)
        peak = max(max(data),1)
        y = lambda v: base - 134*v/peak
        for v in (0,peak):
            path([(left,y(v)),(left+500,y(v))],grid)
            label(left-10,y(v)+5,f"{v:,.0f}",15,"end")
        path([(x(i),y(v)) for i,v in enumerate(data)],color,2)
        for i,v in enumerate(data):
            dot(x(i),y(v),color)
            if v == min(data) or data is held:
                caption = f"{v:,.1f}" if data is costs else (str(v) if v<=16 else ">16")
                label(x(i),y(v)-12,caption,16,"middle",color,700 if v == min(data) else 400)
    for i,g in enumerate(groups[1:]):
        label(x(i),596,f"{g/4 if case=='hash' else g:g}",16,"middle")
    label(left+250,636,f"Chunk size ({units})",18,"middle")
save("chunks")
