"""Run from psac/ with release Rust and C++ executable paths."""
import csv
import os
import random
import subprocess
import sys


def capacities(n,batch):
    if n < 2**20-1:
        return [31,127,511]
    return [31,127,511,1023,2047,4095] + ([8191,16383] if batch==1 else [])


def history(n, batch):
    # One odd key in each selected largest leaf, so all widths split.
    rng = random.Random(4008+n+batch)
    block = max(capacities(n,batch))+1
    buckets = rng.sample(range((n+1)//block), 16*batch)
    keys = [2*block*i + 2*rng.randrange(block) + 1 for i in buckets]
    groups = [sorted(keys[i:i+batch]) for i in range(0,len(keys),batch)]
    total = 4*n*(n+1)*(2*n+1)//6
    answers = [total]
    edits = []
    for step,group in enumerate(groups+groups[::-1]):
        edits.extend(group)
        total += (1 if step<16 else -1)*sum(k*k for k in group)
        answers.append(total)
    assert answers[0]==answers[-1] and max(answers)<2**64
    return edits, answers*2


if __name__ == "__main__":
    os.environ['PARLAY_NUM_THREADS']='1'
    rng=random.Random(4009)
    with open('bst.csv','w') as out:
        write=csv.writer(out,lineterminator='\n').writerow
        write(['n','batch','width','trial','port','policy','build','step','answer','ns'])
        for n,batch in [(2**i-1,1) for i in (14,16,18,20)]+[(2**20-1,16)]:
            edits,expected=history(n,batch)
            for trial in range(5):
                print(n,batch,trial,flush=True)
                jobs=[(p,m,w) for p in ['rs','cpp'] for m in ['fresh','set','dd' if p=='rs' else 'psac']
                      for w in ([0] if m in ('fresh','set') else capacities(n,batch))]
                rng.shuffle(jobs)
                for port,mode,w in jobs:
                    script=' '.join(map(str,[n,w or 127,batch]+edits))
                    binary=sys.argv[1 if port=='rs' else 2]
                    lines=subprocess.check_output([binary,mode],input=script,text=True,timeout=60)
                    for i,(line,want) in enumerate(zip(lines.splitlines(),expected,strict=True)):
                        got,ns=map(int,line.split())
                        assert got==want,(port,mode,w,i,got,want)
                        write([n,batch,w,trial,port,mode,i//33,i%33,got,ns])
