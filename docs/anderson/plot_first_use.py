"""From docs/anderson run python3 -B plot_first_use.py > psac/first_use.md."""
import csv
from collections import defaultdict
from itertools import accumulate
from statistics import median
from math import ceil
from chart import parts,label,path,save,ink,teal,orange,grid

runs=defaultdict(list)
with open('psac/first_use.csv') as f:
    for r in csv.DictReader(f):
        k=r['case'],r['variant'],r['condition'],int(r['trial'])
        assert len(runs[k])==int(r['step'])
        runs[k].append({field:int(value) for field,value in r.items()
                        if field not in ('case','variant','condition')})
cases=['List','Filter']
variants=['wide','matched','inline']
modes=['fresh','cold','pool','leaf','mod','tiny','default']
assert len(runs)==294 and all(len(rows)==33 for rows in runs.values())
for case in cases:
    assert len({tuple((r['hash'],r['power']) for r in rows)
                for k,rows in runs.items() if k[0]==case})==1

def trials(key):
    return [runs[key+(i,)] for i in range(7)]

def curve(key):
    return [median(samples)/1e6 for samples in zip(*(
        accumulate(row['ns']+row['gc']+(row['pre'] if i==0 else 0)
                   for i,row in enumerate(rows)) for rows in trials(key)))]

def lead(a,b):
    last=max((i for i,(x,y) in enumerate(zip(a,b)) if x>=y),default=-1)
    first=next((i for i,(x,y) in enumerate(zip(a,b)) if x<y),'—')
    return first,last+1 if last<32 else '—'

print('# First-use attribution\n')
print('Seven processes per row. Charged includes the prelude once. First and sustained leads compare pointwise median cumulative time against Fresh in the same binary through edit 32. A dash means no lead. See [protocol](README.md#first-use-attribution).')
for case in cases:
    print(f'\n## {case}\n')
    print('| Build | Prelude | Pre ms | Setup ms | Graph ms | Read ns | Charged initial ms [range] | Repair + GC µs | Total ms | First | Sustained | Pre minor faults | Setup + graph faults | Peak MiB | Process ms |')
    print('|---|---'+'|---:'*13+'|')
    for variant in variants:
        fresh=curve((case,variant,'fresh'))
        for mode in modes:
            k=case,variant,mode
            rows=trials(k)
            def phase(field):
                return median(run[0][field] for run in rows)
            initial=[(run[0]['ns']+run[0]['pre'])/1e6 for run in rows]
            repair=median(sum(t['ns']+t['gc'] for t in run[1:])/32000 for run in rows)
            c=curve(k)
            first,sustained=lead(c,fresh)
            faults='—' if mode=='fresh' else phase('graph_faults')
            print(f"| {variant} | {mode} | {phase('pre')/1e6:.3f} | {phase('setup')/1e6:.3f} | {phase('build')/1e6:.3f} | {phase('read')} | {c[0]:.3f} [{min(initial):.3f}, {max(initial):.3f}] | {repair:.3f} | {c[-1]:.3f} | {first} | {sustained} | {phase('pre_faults')} | {faults} | {phase('rss_kib')/1024:.1f} | {phase('wall_ns')/1e6:.1f} |")

parts[:]=['<svg xmlns="http://www.w3.org/2000/svg" width="1460" height="1100" font-family="DejaVu Sans">','<rect width="100%" height="100%" fill="white"/>']
label(40,53,'Where does the first build spend its time?',32,weight=700)
label(40,95,'Startup · median milliseconds by phase',21)
for x,s,col in [(645,'Prelude',orange),(902,'Editor setup','#6480ae'),(1170,'Graph + read',teal)]:
    path([(x,88),(x+35,88)],col,12)
    label(x+45,95,s,19)
bars=[('wide','cold','Wide · cold'),('wide','leaf','Wide · leaf only'),('wide','mod','Wide · one mod'),('wide','default','Wide · allocator'),('matched','cold','Matched · cold'),('inline','cold','Inline · cold'),('inline','default','Inline · allocator')]
lines=[('matched','fresh','Fresh (matched)',ink),('inline','fresh','Fresh (inline)','#457fa0'),('matched','cold','Wide (matched)',orange),('inline','cold','Inline',teal),('inline','default','Inline + allocator','#7856ad')]
for j,case in enumerate(cases):
    x=45+720*j
    label(x,155,case,25,weight=700)
    def phases(v,m):
        rows=trials((case,v,m))
        return [median(sum(r[0][k] for k in ks) for r in rows)/1e6 for ks in [('pre',),('setup',),('build','read')]]
    limit=ceil(max(sum(phases(v,m)) for v,m,_ in bars)/10)*10
    for i in range(6):
        a=x+205+85*i
        path([(a,177),(a,523)],grid)
        label(a,549,f'{limit*i/5:g}',17,'middle')
    for i,(v,m,name) in enumerate(bars):
        y=200+i*50
        label(x,y+6,name,18)
        start=x+205
        for z,col in zip(phases(v,m),[orange,'#6480ae',teal]):
            end=start+425*z/limit
            path([(start,y),(end,y)],col,24)
            start=end
    left=x+63
    top=ceil(max(curve((case,v,m))[-1] for v,m,_,_ in lines)/10)*10
    label(x,696,case,22,weight=700)
    for i in range(6):
        y=969-i*48
        path([(left,y),(left+560,y)],grid)
        label(left-10,y+6,f'{i*top/5:g}',17,'end')
    for i in range(5):
        label(left+i*140,999,8*i,17,'middle')
    for v,m,_,col in lines:
        path([(left+560*t/32,969-240*z/top) for t,z in enumerate(curve((case,v,m)))],col,3,extra='stroke-dasharray="9 6"' if m=='default' else 'stroke-dasharray="4 5"' if m=='fresh' else '')
label(40,602,'Cross-over · cumulative ms including the prelude and collection · lower is faster',24,weight=700)
for i,(_,m,name,col) in enumerate(lines):
    x=42+i*282
    path([(x,644),(x+38,644)],col,4,extra='stroke-dasharray="9 6"' if m=='default' else 'stroke-dasharray="4 5"' if m=='fresh' else '')
    label(x+50,650,name,19)
label(40,1060,'Completed edits · 1,048,576 bytes · one worker · seven process trials per condition · curves can overlap',20)
save('psac/first-use')
