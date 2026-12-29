"""Probe propagation with a separate CHECK_WORK build. One worker only."""
import os
import subprocess
import sys

os.environ['PARLAY_NUM_THREADS']='1'
n=1<<20
cases = [('same block',1), ('neighbor',1024), ('opposite half',n//2), ('cancel',0)]
for label,pos in cases:
    data=bytes(n)
    v=0 if pos==0 else 1
    cmd=[sys.argv[1],'--batch','direct','0','1024','2','0','1',str(pos),str(v)]
    result=subprocess.run(cmd,input=data,capture_output=True,check=True)
    counts=[tuple(map(int,r.split(b','))) for r in result.stderr.splitlines()]
    answers=[int(r.split(b',')[1]) for r in result.stdout.splitlines()]
    expected=(pow(257,n-1,1<<30)+pow(257,n-1-pos,1<<30))%(1<<30) if pos else 0
    assert answers==[0,expected]*2
    assert counts[0]==(1024,1023) and counts[:2]==counts[2:]
    print(label,*counts[1])
