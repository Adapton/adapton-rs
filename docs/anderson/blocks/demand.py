"""Run in blocks/ with the absolute driver path, adding --pair for OCaml."""
import csv
import random
import subprocess
import sys

rng = random.Random(4101)
modes = ['fresh','direct','group','region'] + (['pair'] if '--pair' in sys.argv else [])
mask = (1 << 30) - 1


def history(n,k):
    data = bytes((37*i+23)%251 for i in range(n))
    current = bytearray(data)
    # Sequential scans of each half. Alternate edits between halves.
    def scan(first):
        h,p = 0,1
        for v in current[first:first+n//2]:
            if v < (125 if k else 255):
                h,p = (h*257+v)&mask,(p*257)&mask
        return h,p
    halves=[scan(0),scan(n//2)]
    def answer():
        (a,_),(b,q)=halves
        return (a*q+b)&mask,a
    answers = [answer()]
    edits,undo = [],[]
    for t in range(16):
        i = ((7919*t+3)%(n//2))+(t%2)*(n//2)
        undo.append((i,current[i]))
        current[i] = 250-current[i] if k else 255
        edits.append((i,current[i]))
        halves[t%2] = scan((t%2)*(n//2))
        answers.append(answer())
    return data,edits+undo[::-1],answers+answers[-2::-1]


if __name__ == "__main__":
    with open('demand.csv','w') as f:
        out=csv.writer(f,lineterminator='\n')
        out.writerow('case,n,period,mode,trial,step,ns,full,left,leaves,joins'.split(','))
        for n in [16384,65536,262144,1048576]:
            for k,name in enumerate(['List','Filter']):
                print(n,name,flush=True)
                data,edits,answers=history(n,k)
                args=[str(x) for pair in edits for x in pair]
                for trial in range(6):
                    jobs=[(period,m) for period in (1,8,32) for m in modes]
                    rng.shuffle(jobs)
                    for period,m in jobs:
                        policy=('count-' if trial==5 else '')+m
                        raw=subprocess.check_output([sys.argv[1],'--batch','demand-'+policy,str(k),'1024',str(period),*args],input=data)
                        rows=[list(map(int,r.split(b','))) for r in raw.splitlines()]
                        assert len(rows)==33
                        for i,(ns,a,b,l,j) in enumerate(rows):
                            x,y=answers[i]
                            assert (a,b)==(x,y if i and i%period==0 else -1),(n,k,m,period,i,a,b,x,y)
                            out.writerow([name,n,period,m,trial,i,ns if trial<5 else '',a,b,l,j])
                f.flush()
