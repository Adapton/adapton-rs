"""From docs/anderson run python3 -B plot_session.py > blocks/session.md."""
import csv
import gzip
from collections import defaultdict
from itertools import accumulate
from math import ceil, floor, log2
from statistics import median
from chart import parts, label, path, save, ink, grid, teal, orange

widths = (256,1024,4096)
localities = (1,16,128,256)
horizons = (16,64,256,1024)
modes = ['region','adapter','buffered','copy-buffered']
names = dict(zip(modes,['Region','API','Hand','Hand + copy']))
trials = defaultdict(list)
answers = {}
with gzip.open('blocks/session.csv.gz','rt') as f:
    for r in csv.DictReader(f):
        d,seed,w,t = (int(r[k]) for k in ('blocks','seed','width','step'))
        sample = trials[d,w,r['mode'],seed]
        assert len(sample)==t
        answer = int(r['answer'])
        assert answers.setdefault((d,seed,t),answer)==answer
        sample.append(int(r['ns']))
assert len(trials)==260 and all(len(v)==1025 for v in trials.values())
assert all(answers[d,i,t]==answers[d,i,1024-t]
           for d in localities for i in range(5) for t in range(512))
totals = {k:list(accumulate(v)) for k,v in trials.items()}
curves = {k:[median(values) for values in zip(*(totals[k+(i,)] for i in range(5)))]
          for k in {k[:3] for k in totals}}

def leads(a,b):
    first = next((i for i,(x,y) in enumerate(zip(a,b)) if x<y),None)
    sustained = 1+max((i for i,(x,y) in enumerate(zip(a,b)) if x>=y),default=-1)
    return first, sustained if sustained<len(a) else None

def display(x):
    return '—' if x is None else str(x)

def ratio(d,w,h):
    return [totals[d,w,'region',i][h]/totals[d,w,'adapter',i][h] for i in range(5)]

def wins(xs):
    return sum(x>1 for x in xs)

def best(scores):
    valid = [v for v in scores.values() if v is not None]
    if not valid:
        return '—'
    return ', '.join(str(w) for w in widths if scores[w]==min(valid))

print('# Long publication sessions\n')
print('1,048,576 list bytes, 256 writes per batch. All times include startup except repair. First and sustained leads use strict pointwise median comparisons through 1,024 batches. A dash means no such lead.\n')
print('## Two tuning objectives for the API\n')
print('| Blocks | Best width at 16 | At 64 | At 256 | At 1,024 | Earliest sustained lead over Fresh, width(s) | Batch |')
print('|---:|---:|---:|---:|---:|---|---:|')
for d in localities:
    choices = [best({w:curves[d,w,'adapter'][h] for w in widths}) for h in horizons]
    crossings = {w:leads(curves[d,w,'adapter'],curves[d,0,'fresh'])[1] for w in widths}
    earliest = min((v for v in crossings.values() if v is not None),default=None)
    print(f'| {d} | '+ ' | '.join(choices)+f' | {best(crossings)} | {display(earliest)} |')

print('\n## Cumulative Region time divided by API time\n')
print('Each horizon shows median paired ratio [range] and API wins out of five. Median curves and majority wins can disagree. The final column requires a majority at every remaining prefix.\n')
print('| Blocks | Width | 16 | 64 | 256 | 1,024 | First vs Region | Sustained vs Region | Sustained majority |')
print('|---:|---:|---|---|---|---|---:|---:|---:|')
for d in localities:
    for w in widths:
        cells = []
        for h in horizons:
            xs = ratio(d,w,h)
            cells.append(f'{median(xs):.3f}× [{min(xs):.3f}, {max(xs):.3f}] · {wins(xs)}/5')
        first,lead = leads(curves[d,w,'adapter'],curves[d,w,'region'])
        votes = [wins(ratio(d,w,h)) for h in range(1025)]
        majority = leads([2]*1025,votes)[1]
        print(f'| {d} | {w} | '+' | '.join(cells)+f' | {display(first)} | {display(lead)} | {display(majority)} |')

print('\n## Time and leads over Fresh\n')
print('| Blocks | Width | Policy | Startup ms | Repair µs | 16 ms | 64 ms | 256 ms | 1,024 ms | First | Sustained |')
print('|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|')
for d in localities:
    for w,m in [(0,'fresh')]+[(w,m) for w in widths for m in modes]:
        c = curves[d,w,m]
        repair = median(sum(trials[d,w,m,i][1:])/1024000 for i in range(5))
        first,lead = leads(c,curves[d,0,'fresh'])
        values = ' | '.join(f'{c[h]/1e6:.3f}' for h in horizons)
        print(f'| {d} | {w or "—"} | {names.get(m,"Fresh")} | {c[0]/1e6:.3f} | {repair:.3f} | {values} | {display(first)} | {display(lead)} |')

print('\n## Private input copy control\n')
print('Paired startup difference in milliseconds, Hand + copy minus Hand. Twenty pairs per width pool the four layouts.\n')
print('| Width | Median ms | Min | Max | Copy slower |')
print('|---:|---:|---:|---:|---:|')
for w in widths:
    delta = [(trials[d,w,'copy-buffered',i][0]-trials[d,w,'buffered',i][0])/1e6
             for d in localities for i in range(5)]
    print(f'| {w} | {median(delta):.3f} | {min(delta):.3f} | {max(delta):.3f} | {sum(x>0 for x in delta)}/20 |')

def canvas(height):
    parts[:]=[f'<svg xmlns="http://www.w3.org/2000/svg" width="1440" height="{height}" font-family="DejaVu Sans">',
              '<rect width="100%" height="100%" fill="white"/>']

canvas(1060)
label(42,53,'Buffering over time',32,weight=700)
label(730,43,'Region cumulative time',25,'middle',teal,700)
path([(506,55),(954,55)],ink,3)
label(730,88,'API cumulative time',25,'middle',ink,700)
label(1000,45,'Above 1× favors the API',21,color=teal)
label(1000,82,'Below 1× favors Region',21,color=orange)
label(42,102,'Including startup',22)
for i,title in enumerate(['Blocks','Width','16 batches','64 batches','256 batches','1,024 batches']):
    label([105,245,440,710,980,1250][i],162,title,21,'middle',ink,700)
for i,d in enumerate(localities):
    y=180+i*202
    label(105,y+98,str(d),28,'middle',ink,700)
    for j,w in enumerate(widths):
        v=y+62*j
        label(245,v+36,f'{w:,} B',19,'middle')
        for k,h in enumerate(horizons):
            x=440+270*k
            xs=ratio(d,w,h)
            value=median(xs)
            strength=min(1,abs(log2(value)))
            fill=teal if value>1 else orange
            parts.append(f'<rect x="{x-132}" y="{v}" width="264" height="57" rx="5" fill="{fill}" opacity="{0.05+0.4*strength}"/>')
            label(x-24,v+36,f'{value:.2f}×' if abs(value-1)>.01 else f'{value:.3f}×',22,'middle',ink,700)
            label(x+81,v+36,f'{wins(xs)}/5',17,'middle')
    path([(45,y+191),(1382,y+191)],grid)
label(45,1026,'Median paired ratio and API wins · 256 writes per batch · 1,048,576 bytes · same addresses across widths',20)
save('blocks/session-gain')

canvas(1280)
label(42,52,'Cross-over',32,weight=700)
label(42,96,'Cumulative ms including startup · lower is faster · log₂ axes · 1,048,576 bytes',21)
for i,(name,color) in enumerate([('Fresh',ink),('Region',orange),('API',teal),('Hand','#725ba8')]):
    x=650+185*i
    path([(x,44),(x+30,44)],color,4)
    label(x+39,51,name,20)
for i,d in enumerate(localities):
    for j,w in enumerate(widths):
        x,y=98+468*j,184+262*i
        label(x,y-22,f'{d} block'+('' if d==1 else 's')+f' · {w:,} B',21,weight=700)
        lines = [curves[d,0,'fresh']]+[curves[d,w,m] for m in modes[:3]]
        low=floor(log2(min(line[0] for line in lines)/1e6))
        high=ceil(log2(max(line[-1] for line in lines)/1e6))
        def height(power):
            return y+180*(high-power)/(high-low)
        def left(t):
            return x+344*log2(t+1)/log2(1025)
        for power in range(low,high+1):
            if power%2:
                continue
            path([(x,height(power)),(x+344,height(power))],grid)
            label(x-8,height(power)+5,f'{2**power:g}',15,'end')
        for t in (0,4,16,64,256,1024):
            label(left(t),y+203,str(t),16,'middle')
        for line,color in zip(lines,[ink,orange,teal,'#725ba8']):
            path([(left(t),height(log2(z/1e6))) for t,z in enumerate(line)],color,2.5)
label(42,1245,'Completed batches (log₂ of count + 1) · median of five histories · 512 forward batches followed by their inverses',19)
save('blocks/session-crossover')
