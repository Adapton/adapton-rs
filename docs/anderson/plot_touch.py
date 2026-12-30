"""From docs/anderson run python3 -B plot_touch.py > blocks/touch.md."""
import csv
from collections import defaultdict
from statistics import median
from math import log2, floor, ceil
from chart import parts,path,dot,label,save,ink,teal,orange,grid

samples=defaultdict(list)
rss=defaultdict(list)
counts={}
with open('blocks/touch.csv') as f:
    for r in csv.DictReader(f):
        d=int(r['blocks'])
        key=r['history'],d,r['mode']
        i=int(r['seed'])
        step=int(r['step'])
        assert len(samples[key,i])==step
        samples[key,i].append(int(r['ns']))
        if step==0:
            rss[key].append(int(r['rss_kib'])/1024)
        else:
            counts[key]=int(r['submitted']),int(r['payload_bytes'])//1024
sizes=[1<<i for i in range(9)]
colors={'region':orange,'buffered':'#4175bd','adapter':teal}
def times(key,total):
    rows=[samples[key,i] for i in range(5)]
    assert all(len(row)==33 for row in rows)
    return [sum(row[:17])/1e6 if total else sum(row[1:])/32000 for row in rows]
def ratios(h,d,total):
    return [a/b for a,b in zip(times((h,d,'region'),total),times((h,d,'adapter'),total))]
print('# Block publication by distinct blocks touched')
for h in ['change','restore']:
    print(f'\n## {h.title()}\n')
    print('| Blocks | Policy | Submitted | Payload KiB | Peak MiB | Repair µs | Total ms through 16 | Region / API [range] | API repair wins | API total wins |')
    print('|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|')
    for d in sizes:
        for mode in colors:
            k=h,d,mode
            a,b=counts[k]
            r=ratios(h,d,False)
            t=ratios(h,d,True)
            detail=f'{median(r):.3f}× [{min(r):.3f}, {max(r):.3f}] | {sum(x>1 for x in r)} | {sum(x>1 for x in t)}' if mode=='adapter' else '— | — | —'
            print(f'| {d} | {mode} | {a} | {b} | {median(rss[k]):.2f} | {median(times(k,False)):.3f} | {median(times(k,True)):.3f} | {detail} |')

parts[:]=['<svg xmlns="http://www.w3.org/2000/svg" width="1400" height="900" font-family="DejaVu Sans">','<rect width="100%" height="100%" fill="white"/>']
label(40,55,'Distinct blocks per batch',33,weight=700)
label(40,93,'256 assignments · 1,024 bytes per block · 1,048,576 elements · lower is faster',20)
for i,(mode,col) in enumerate(colors.items()):
    x=711+216*i
    path([(x,46),(x+28,46)],col,4)
    label(x+36,52,dict(region='Every write',buffered='Hand buffer',adapter='Block API')[mode],18)
for j in range(4):
    total=j>=2
    h=['change','restore'][j%2]
    x,y=91+677*(j%2),176+(j//2)*347
    label(x,y-28,h.capitalize()+' · '+('total through batch 16 (ms)' if total else 'repair per batch (µs)'),21,weight=700)
    series={m:[log2(median(times((h,d,m),total))) for d in sizes] for m in colors}
    lo=floor(min(sum(series.values(),[])))
    hi=ceil(max(sum(series.values(),[])))
    def yy(v):
        return y+235*(hi-v)/(hi-lo)
    for v in range(lo,hi+1,2 if hi-lo>6 else 1):
        path([(x,yy(v)),(x+555,yy(v))],grid)
        label(x-10,yy(v)+5,f'{2**v:g}',16,'end')
    for i,d in enumerate(sizes):
        label(x+555*i/8,y+264,str(d),16,'middle')
    for m,values in series.items():
        points=[(x+555*i/8,yy(v)) for i,v in enumerate(values)]
        path(points,colors[m],3,extra='stroke-dasharray="6 4"' if m=='buffered' else '')
        for a,b in points:
            dot(a,b,colors[m])
label(40,857,'Horizontal axis · distinct blocks touched. Medians of five traces. Both axes use binary log scales.',18)
save('blocks/touch')
