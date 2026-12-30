"""From psac/, pass release anderson_rake then the C++ roots driver."""
import csv
import os
import random
import subprocess
import sys


long_run="--long" in sys.argv


def history(n,shape,q):
    size=n//8
    roots=list(range(0,n,size))
    half=size//2
    parent=[]
    for root in roots:
        for j in range(size):
            p=max(0,(j-1)//2) if shape=='binary' else max(0,j-1) if j<half else j-half
            parent.append(root+p)
    rng=random.Random(4015+n)
    tips=[root+size-1 for root in roots]
    queries=tips+random.Random(4016+n).sample([v for v in range(n) if v not in tips],q-8)
    coins=random.Random(4017+n)
    script=[n,q]+parent+queries+[coins.getrandbits(31) for _ in range(4*(n.bit_length()-1)+16)]
    answers=[]
    undo=[]
    for step in range(257 if long_run else 33):
        if step and (step-1)%32<16:
            while True:
                a,b=rng.sample(tips,2)
                if max(depth[a],depth[b])>1:
                    break
            da,db=0,0
            while da==db:
                da,db=rng.randint(1,depth[a]),rng.randint(1,depth[b])
            for _ in range(depth[a]-da):
                a=parent[a]
            for _ in range(depth[b]-db):
                b=parent[b]
            assert depth[a]!=depth[b]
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
        children=[[] for _ in parent]
        for v,p in enumerate(parent):
            if v!=p:
                children[p].append(v)
        labels=[None]*n
        depth=[0]*n
        for root in roots:
            stack=[root]
            while stack:
                v=stack.pop()
                assert labels[v] is None and len(children[v])<=2
                labels[v]=root
                for u in children[v]:
                    depth[u]=depth[v]+1
                    stack.append(u)
        assert None not in labels
        answers.append([labels[v] for v in queries])
        if step:
            assert sum(a!=b for a,b in zip(answers[-1][:8],answers[-2][:8]))==2
    assert parent==script[2:2+n]
    return ' '.join(map(str,script)),answers


def run(port,mode,script,answers,audit=False):
    exe=sys.argv[1 if port=='rs' else 2]
    cmd=[exe,mode]+(['audit'] if audit else ["long"] if long_run else ['matched'] if port=='cpp' else [])
    result=subprocess.check_output(cmd,input=script,text=True,timeout=120)
    for step,(line,want) in enumerate(zip(result.splitlines(),answers,strict=True)):
        *values,ns=map(int,line.split())
        assert values[:len(want)]==want,(port,mode,step,values[:8],want[:8])
        if not audit:
            assert len(values)==len(want)
        yield values,ns


os.environ['PARLAY_NUM_THREADS']='1'
if __name__ == "__main__":
    if '--audit' in sys.argv:
        for n in [512,2048,4096]:
            for shape in ['comb','binary']:
                print('audit',n,shape,flush=True)
                script,answers=history(n,shape,8)
                reference=[v[8:] for v,_ in run('cpp','psac',script,answers,True)]
                for mode in ['dd','rebuild']:
                    for i,(values,_) in enumerate(run('rs',mode,script,answers,True)):
                        got=values[8:]
                        assert len(got)==len(reference[i])==2*n
                        for j,(x,y) in enumerate(zip(got,reference[i])):
                            assert x==y,(n,shape,mode,i,j//2,j%2,x,y)
        sys.exit()

    if '--work' in sys.argv:
        with open('rake-work.csv','w') as f:
            write=csv.writer(f,lineterminator='\n').writerow
            write(['vertices','shape','queries','step','rebuild','dd'])
            for n in [4096,16384,65536]:
                for shape in ['comb','binary']:
                    for q in [8,256]:
                        script,answers=history(n,shape,q)
                        rows=[[count for _,count in run('rs',mode,script,answers)]
                              for mode in ['rebuild','dd']]
                        for step,counts in enumerate(zip(*rows)):
                            assert counts[0]>=n
                            write([n,shape,q,step,*counts])
        sys.exit()

    rng=random.Random(4019 if long_run else 4018)
    with open('rake-long.csv' if long_run else 'rake.csv','w') as f:
        write=csv.writer(f,lineterminator='\n').writerow
        write(['vertices','shape','queries','trial','port','mode','step','weighted_root_sum','ns'])
        for n in ([65536] if long_run else [4096,16384,65536]):
            for shape in ['comb','binary']:
                for q in [8,256]:
                    print(n,shape,q,flush=True)
                    script,answers=history(n,shape,q)
                    for trial in range(5):
                        jobs=[('cpp','psac'),('cpp','walk'),('rs','walk'),('rs','dd'),('rs','rebuild')]
                        rng.shuffle(jobs)
                        for port,mode in jobs:
                            for step,(got,ns) in enumerate(run(port,mode,script,answers)):
                                write([n,shape,q,trial,port,mode,step,sum((i+1)*v for i,v in enumerate(got)),ns])
