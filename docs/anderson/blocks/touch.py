"""Matched publication sweep. Run in blocks/ with one native driver path."""
import csv
import random
import subprocess
import sys
from tempfile import TemporaryFile

N=1<<20
WIDTH=1024
MASK=(1<<30)-1
DATA=bytes((37*i+23)%251 for i in range(N))
def hash_bytes(data):
    h=0
    for x in data:
        h=(257*h+x)&MASK
    return h

BASE=hash_bytes(DATA)

def trace(d,seed,cancel):
    # Distinct blocks, one address per block. Intermediate writes are ordered.
    rng=random.Random(42000+seed)
    data=bytearray(DATA)
    h=BASE
    answers=[h]
    edits,undo=[],[]
    for _ in range(16):
        blocks=rng.sample(range(N//WIDTH),d)
        positions=[j*WIDTH+rng.randrange(WIDTH) for j in blocks]
        old=[data[i] for i in positions]
        for j in range(256):
            pos=positions[j%d]
            delta=1+rng.randrange(250)
            v=(old[j%d]+delta)%251
            if cancel and j>=256-d:
                v=old[j%d]
            undo.append((pos,data[pos]))
            edits.append((pos,v))
            data[pos]=v
        # Independent positional polynomial, checked with a full scan below.
        for pos,x in zip(positions,old):
            h=(h+(data[pos]-x)*pow(257,N-1-pos,1<<30))&MASK
        answers.append(h)
    if seed==0:
        assert h==hash_bytes(data)
    return edits+undo[::-1],answers+answers[-2::-1]

if __name__=='__main__':
    rng=random.Random(4201)
    with open('touch.csv','w') as f:
        out=csv.writer(f,lineterminator='\n')
        out.writerow('blocks,history,seed,mode,step,ns,answer,submitted,payload_bytes,rss_kib'.split(','))
        for d in [1<<i for i in range(9)]:
            print(d,flush=True)
            for seed in range(5):
                for cancel in (False,True):
                    edits,expected=trace(d,seed,cancel)
                    args=[str(x) for pair in edits for x in pair]
                    modes=['region','buffered','adapter']
                    rng.shuffle(modes)
                    for mode in modes:
                        cmd=['/usr/bin/time','-f','%M',sys.argv[1],'--batch',mode,'0','1024','256',*args]
                        with TemporaryFile() as log:
                            res=subprocess.run(cmd,input=DATA,stdout=subprocess.PIPE,stderr=log)
                            log.seek(0)
                            text=log.read()
                            if res.returncode:
                                raise RuntimeError(text[:250])
                            peak=int(text)
                        rows=[list(map(int,row.split(b','))) for row in res.stdout.splitlines()]
                        assert [a for ns,a in rows]==expected,(seed,d,mode)
                        for step,(ns,a) in enumerate(rows):
                            batch=edits[(step-1)*256:step*256] if step else []
                            count=len(batch) if mode=='region' else len({i//WIDTH for i,v in batch})
                            assert not step or count==(256 if mode=='region' else d)
                            out.writerow([d,'restore' if cancel else 'change',seed,mode,step,ns,a,count,count*WIDTH,peak])
            f.flush()
