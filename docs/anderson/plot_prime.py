"""Run from docs/anderson with python3 -B plot_prime.py > psac/prime.md."""
import csv
from collections import defaultdict
from itertools import accumulate
from statistics import median
from chart import parts,path,label,save,ink,teal,orange,grid

samples=defaultdict(list)
with open('psac/prime.csv') as f:
    for r in csv.DictReader(f):
        key=r['case'],r['system'],r['condition'],int(r['trial'])
        assert int(r['step'])==len(samples[key])
        samples[key].append({k:int(r[k]) for k in 'pre setup build read ns gc'.split()})
def curves(rows,charge):
    return [median(col)/1e6 for col in zip(*[
        list(accumulate(r['ns']+r['gc']+(r['pre'] if charge and i==0 else 0)
                        for i,r in enumerate(run))) for run in rows])]
def cross(x,f):
    start=max((i for i,(a,b) in enumerate(zip(x,f)) if a>=b),default=-1)+1
    return str(start) if start<len(f) else '—'
parts[:]=['<svg xmlns="http://www.w3.org/2000/svg" width="1320" height="840" font-family="DejaVu Sans">','<rect width="100%" height="100%" fill="white"/>']
label(42,50,'Cross-over  ·  1,048,576 bytes  ·  one worker',29,weight=700)
label(42,88,'Median cumulative ms vs completed single edits. Dashes charge the tiny graph to the session.',20)
print('# First use\n\nMedians of five processes per condition. Repair excludes collection here. Both cross-over columns include collection. A dash means no sustained lead through 32.\n')
print('| Input | System | Start | Pre ms | Setup ms | Graph ms | Read ns | Initial ms | Repair µs | GC µs | Cross | Charged |')
print('|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|')
for a,case in enumerate(['list','filter','d1','d128','d256']):
    for b,system in enumerate(['psac','region']):
        lines=[]
        for mode in ['fresh','cold','tiny']+(['pool'] if not b else []):
            rows=[samples[case,system,mode,i] for i in range(5)]
            assert all(len(run)==33 for run in rows)
            def phase(k):
                return median(run[0][k] for run in rows)
            def cost(k):
                return median(sum(r[k] for r in run[1:])/32000 for run in rows)
            x,y=curves(rows,False),curves(rows,True)
            if mode=='fresh':
                f=x
            print(f"| {case} | {system} | {mode} | {phase('pre')/1e6:.3f} | {phase('setup')/1e6:.3f} | {phase('build')/1e6:.3f} | {phase('read')} | {x[0]:.3f} | {cost('ns'):.3f} | {cost('gc'):.3f} | {cross(x,f)} | {cross(y,f)} |")
            if mode!='pool':
                lines.append(x)
                if mode=='tiny':
                    lines.append(y)
        if a>1:
            continue
        left,base=85+b*650,430+a*340
        top=max(map(max,lines))*1.06
        label(left,base-256,('Region' if b else 'PSAC++')+'  /  '+case,22,weight=700)
        for j in range(5):
            h=base-j*55
            path([(left,h),(left+550,h)],grid)
            label(left-8,h+5,f'{top*j/4:.1f}',15,'end')
            label(left+j*137.5,base+24,j*8,16,'middle')
        for j,(line,color,name) in enumerate(zip(lines,[ink,orange,teal,'#9155b6'],['Fresh','Cold','Primed','Primed + cost'])):
            extra='stroke-dasharray="7 6"' if j==3 else ''
            path([(left+i*550/32,base-220*t/top) for i,t in enumerate(line)],color,3,extra=extra)
            if not a and not b:
                path([(45+j*250,128),(88+j*250,128)],color,4,extra=extra)
                label(99+j*250,134,name,19)
save('psac/prime')
