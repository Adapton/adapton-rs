"""Run from workspace root after building both clients. See ceal44/README.md."""
import json, subprocess, sys
from pathlib import Path

samples=[]
folder=Path(sys.argv[1])
folder.mkdir(exist_ok=True)
def measure(task,n,seed,c,edits):
    ceal=c=='ceal'
    base=['../ceal/filter44/run',str(n),str(seed)] if ceal else ['target/release/filter44',str(n),str(edits),str(seed),c]
    row=dict(task=task,n=n,seed=seed,client=c,edits=edits)
    for mode in ['timing','verify']+([] if ceal or c=='fresh' else ['counts']):
        cmd=base+(([] if mode=='timing' else ['verify']) if ceal else [mode,task])
        path=folder/(f'ceal-{n}-{seed}-{mode}' if ceal else f'{task}-{c}-{n}-{seed}-{mode}')
        if not path.exists():
            path.write_bytes(subprocess.check_output(cmd))
        i,ns,v,*counts=zip(*(map(int,line.split(',')) for line in path.read_text().splitlines()))
        assert list(i)==list(range(edits+1))
        if mode=='timing':
            row.update(ns=ns,initial=v[0])
        if mode=='counts':
            row.update(bodies=counts[0],signals=counts[1])
        assert all(x==row['initial']+j*(99999 if task=='sum' else 1) for j,x in enumerate(v))
    samples.append(row)
    return row['initial']

for task,n,edits in [('filter',x,16) for x in (1000,5000,10000)]+[('filter',100000,512),('sum',100000,2048)]:
    for j,seed in enumerate([12345,12346,12347]):
        clients=['fresh','k4','k7','k10']
        if n==100000 and task=='filter': clients+=['mrope','level']
        if n<100000: clients+=['ceal','mrope','level']
        assert len({measure(task,n,seed,c,edits) for c in clients[j:]+clients[:j]})==1
print(json.dumps(samples,separators=(',',':')))
