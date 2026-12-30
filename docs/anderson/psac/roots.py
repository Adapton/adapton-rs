"""Compare upstream contraction, memoized jumps and fresh parent walks."""
import csv
import os
import random
import subprocess
import sys


def history(n,shape,q):
    size=n//8
    roots=list(range(0,n,size))
    half=size//2
    parent=[]
    for root in roots:
        for j in range(size):
            p=max(0,(j-1)//2) if shape=='binary' else max(0,j-1) if j<half else j-half
            parent.append(root+p)
    rng=random.Random(4011+n)
    tips=[root+size-1 for root in roots]
    queries=tips+random.Random(4012+n).sample([v for v in range(n) if v%size>=half and v not in tips],q-8)
    script=[n,q]+parent+queries
    answers=[]
    undo=[]
    for step in range(33):
        if 1<=step<=16:
            a,b=rng.sample(tips,2)
            distance=rng.randrange(1,half) if shape=='comb' else rng.randrange(size.bit_length()-2)
            for _ in range(distance):
                a,b=parent[a],parent[b]
            changes=[(a,parent[a],parent[b]),(b,parent[b],parent[a])]
            undo.append([(v,r,p) for v,p,r in changes])
        elif step:
            changes=undo.pop()
        else:
            changes=[]
        for v,p,r in changes:
            assert parent[v]==p and v!=p
            parent[v]=r
            script.extend((v,p,r))
        # The oracle labels descendants from each root, independently of parent walks.
        children=[[] for _ in parent]
        for v,p in enumerate(parent):
            if v!=p:
                children[p].append(v)
        labels=[None]*n
        for root in roots:
            stack=[root]
            while stack:
                v=stack.pop()
                assert labels[v] is None and len(children[v])<=2
                labels[v]=root
                stack.extend(children[v])
        assert None not in labels
        answers.append([labels[v] for v in queries])
        if step:
            assert sum(a!=b for a,b in zip(answers[-1][:8],answers[-2][:8]))==2
    assert parent==script[2:2+n]
    return ' '.join(map(str,script)),answers


if __name__ == "__main__":
    os.environ['PARLAY_NUM_THREADS']='1'
    controls='--controls' in sys.argv
    rng=random.Random(4014 if controls else 4013)
    with open('roots-controls.csv' if controls else 'roots.csv','w') as f:
        write=csv.writer(f,lineterminator='\n').writerow
        write(['vertices','shape','queries','trial','port','mode','step','weighted_root_sum','ns'])
        for n in ([4096,16384,65536,262144,1048576] if controls else [4096,16384,65536]):
            for shape in (['comb'] if controls else ['comb','binary']):
                for q in [8,256]:
                    print(n,shape,q,flush=True)
                    if q==8:
                        script,answers=history(n,shape,256)
                        full=script.split()
                        small=' '.join(full[:1]+['8']+full[2:n+10]+full[n+258:])
                        cases=[(small,[row[:8] for row in answers]),(script,answers)]
                    script,answers=cases[int(q==256)]
                    for trial in range(5):
                        jobs=[('cpp','psac'),('cpp','walk'),('rs','0'),('rs','4'),('rs','8')]
                        if shape=='comb':
                            jobs.extend(('rs',str(w)) for w in [16,64,256])
                        if controls:
                            jobs=[('rs',m) for m in ['0','1','2','64']]
                        rng.shuffle(jobs)
                        for port,mode in jobs:
                            exe=sys.argv[1 if port=='rs' else 2]
                            result=subprocess.check_output([exe,mode],input=script,text=True,timeout=90)
                            for step,(line,want) in enumerate(zip(result.splitlines(),answers,strict=True)):
                                *got,ns=map(int,line.split())
                                assert got==want,(n,shape,q,port,mode,step,got[:8],want[:8])
                                write([n,shape,q,trial,port,mode,step,sum((i+1)*v for i,v in enumerate(got)),ns])
