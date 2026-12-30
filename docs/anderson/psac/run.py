"""From psac/, pass the absolute paths of the two release drivers, Rust then C++."""
import csv
import os
import random
import subprocess
import sys

sys.path.insert(0, '../blocks')
from standing import trace

inline = '--inline' in sys.argv[3:]
rng = random.Random(4003 if inline else 3903)
os.environ['PARLAY_NUM_THREADS']='1'
with open('inline.csv' if inline else 'samples.csv','w') as f:
    writer = csv.writer(f,lineterminator='\n')
    writer.writerow('case,n,layout,batch,trial,port,mode,run,step,ns,answer,gc_ns'.split(','))
    for n in [4096,16384,65536,262144,1048576]:
        for k,name in enumerate(['List contraction','BST filter']):
            jobs = [('single',1)]
            if n>=16384:
                jobs.extend([('cluster',256),('spread',256)])
            for layout,size in jobs:
                print(name,n,layout,flush=True)
                data,edits,expected=trace(n,k,layout,size)
                args=[str(v) for pair in edits for v in pair]
                for trial in range(5 if inline else 3):
                    order=[(p,m) for p in ('cpp','rs') for m in ('fresh','direct','buffered','adapter')]
                    order.append(('rs','region'))
                    rng.shuffle(order)
                    for p,m in order:
                        exe,mode=(sys.argv[1],'pair-'+m) if p=='rs' else (sys.argv[2],m)
                        cmd=[exe,'--batch',mode,str(k),'1024',str(size),*args]
                        raw=subprocess.check_output(cmd,input=data,timeout=30)
                        rows=[list(map(int,line.split(b','))) for line in raw.splitlines()]
                        if [r[1] for r in rows]!=expected*2:
                            raise ValueError((name,n,layout,p,m,trial))
                        for i,row in enumerate(rows):
                            writer.writerow([name,n,layout,size,trial,p,m,i//33,i%33,*row]+([0] if p=='rs' else []))
                f.flush()
