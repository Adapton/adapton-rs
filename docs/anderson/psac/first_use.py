"""From psac/ pass wide, matched-wide and inline driver paths. See README."""
import csv
import os
import random
import subprocess
import sys
import time

sys.path.insert(0,'../blocks')
from standing import trace

os.environ['PARLAY_NUM_THREADS']='1'
rng=random.Random(4002)
variants=dict(zip(['wide','matched','inline'],sys.argv[1:],strict=True))
conditions=['fresh','cold','pool','leaf','mod','default','tiny']
n=1<<20
with open('first_use.csv','w') as f:
    writer=csv.writer(f,lineterminator='\n')
    writer.writerow('case,trial,variant,condition,step,ns,hash,gc,pre,setup,build,read,power,pre_faults,graph_faults,rss_kib,wall_ns'.split(','))
    for k,name in enumerate(['List','Filter']):
        data,edits,expected=trace(n,k,'single',1)
        args=[str(x) for e in edits for x in e]
        # Check the second component against the surviving length independently.
        limit=125 if k else 255
        current=bytearray(data)
        length=sum(x<limit for x in data)
        powers=[pow(257,length,1<<30)]
        for i,v in edits:
            length+=(v<limit)-(current[i]<limit)
            current[i]=v
            powers.append(pow(257,length,1<<30))
        assert current==data
        for trial in range(7):
            print(name,trial,flush=True)
            order=[(v,m) for v in variants for m in conditions]
            rng.shuffle(order)
            for variant,mode in order:
                cmd=['/usr/bin/time','-f','%M',variants[variant],'--batch','prime-'+mode,
                     str(k),'1024','1',*args]
                start=time.monotonic_ns()
                p=subprocess.run(cmd,input=data,capture_output=True)
                wall=time.monotonic_ns()-start
                if p.returncode:
                    raise RuntimeError((variant,mode,p.returncode,p.stderr[:200]))
                peak=int(p.stderr)
                rows=[tuple(map(int,line.split(b','))) for line in p.stdout.splitlines()]
                if [r[1] for r in rows]!=expected or [r[7] for r in rows]!=powers:
                    raise ValueError((name,variant,mode,trial))
                if mode!='fresh':
                    assert sum(rows[0][4:7])==rows[0][0]
                for step,row in enumerate(rows):
                    writer.writerow([name,trial,variant,mode,step,*row,peak,wall])
            f.flush()
