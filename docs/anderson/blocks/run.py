"""Run from blocks/ with a native driver."""
import csv
from pathlib import Path
import random
import subprocess
import sys

sys.path.insert(0, '../suite')
from cases import CASES, geometry, MASK

names = ['List contraction','BST filter','Local material','Global light']

def workload(k,n,hits):
    if k < 2:
        data = bytes((i*37+23)%251 for i in range(n))
        edits = [(i,250-data[i] if k else 255) for i in ((7919*t+3)%n for t in range(16))]
        undo = [(i,data[i]) for i,_ in edits]
        def oracle():
            h = 0
            for v in current:
                if v < (125 if k else 255):
                    h = (257*h+v)&MASK
            return h
        current = bytearray(data)
    else:
        data = bytes(0 if h is None else 1+4*h[0]+(3 if h[1]==5 else h[1]) for h in hits)
        current = [17,61,111,2,3,0]
        edits = [(k,t+4) for t in range(16)]
        undo = [(k,current[k])] + edits[:-1]
        def oracle():
            return sum(current[3]*(3*current[h[0]]+current[h[1]]) for h in hits if h)
    answers = [oracle()]
    for i,v in edits:
        current[i] = v
        answers.append(oracle())
    answers += answers[-2::-1]
    return data, [(0,0)]+edits+undo[::-1], answers

if __name__ == "__main__":
    files = [Path("samples.csv")]
    assert len(files)==len(sys.argv)-1
    for path in files:
        path.write_text('case,n,trial,width,step,ns,answer\n')
    rng = random.Random(39)
    for n in [4096,16384,65536,262144,1048576]:
        hits = list(geometry(n))
        for k,name in enumerate(names):
            print(n,name,flush=True)
            data,edits,expected = workload(k,n,hits)
            if n==4096:
                assert expected == CASES[name](name,n)[3]
            args = [str(v) for pair in edits for v in pair]
            for trial in range(3):
                widths = [0,64,256,1024,4096]
                rng.shuffle(widths)
                for w in widths:
                    for path,exe in zip(files, sys.argv[1:]):
                        raw = subprocess.check_output([exe,str(k),str(w),*args],input=data)
                        rows = [tuple(map(int,r.split(b','))) for r in raw.splitlines()]
                        assert [a for _,a in rows]==expected,(exe,k,n,w)
                        with path.open('a') as f:
                            csv.writer(f,lineterminator='\n').writerows(
                                [name,n,trial,w,i,t,a] for i,(t,a) in enumerate(rows))
