"""Run from blocks/ with the release driver path. See README.md."""
import csv
import gzip
import io
import random
import struct
import subprocess
import sys
from touch import DATA, N, MASK, BASE, hash_bytes

WIDTHS = [256,1024,4096]
LOCALITIES = [1,16,128,256]
MODES = ['region','adapter','buffered','copy-buffered']
BATCH = 256
STEPS = 1024


def history(d,seed):
    # One position per distinct 4 KiB bucket, so the touched count is
    # identical at all widths. Each history is independent of policy order.
    rng = random.Random(42100+seed)
    current = bytearray(DATA)
    h = BASE
    answers = [h]
    forward, backward = bytearray(), bytearray()
    for _ in range(STEPS//2):
        indices = [4096*j+rng.randrange(4096) for j in rng.sample(range(N//4096),d)]
        old = [current[i] for i in indices]
        for j in range(BATCH):
            i = indices[j%d]
            value = (old[j%d]+rng.randrange(1,251))%251
            forward.extend(struct.pack('<I',i<<8 | value))
            backward.extend(struct.pack('>I',i<<8 | current[i]))
            current[i] = value
        for i,x in zip(indices,old):
            h = (h+(current[i]-x)*pow(257,N-1-i,1<<30))&MASK
        answers.append(h)
    assert h==hash_bytes(current)
    # Reversing big-endian words also converts them to little endian.
    return DATA+forward+backward[::-1],answers+answers[-2::-1]


def replay(driver,out):
    rng = random.Random(4211)
    writer = csv.writer(out,lineterminator='\n')
    writer.writerow('blocks,seed,width,mode,step,ns,answer'.split(','))
    tasks = [(d,i) for d in LOCALITIES for i in range(5)]
    rng.shuffle(tasks)
    for d,i in tasks:
        print(d,i,flush=True)
        data,expected = history(d,i)
        policies = [(w,m) for w in WIDTHS for m in MODES]+[(0,'fresh')]
        rng.shuffle(policies)
        for w,m in policies:
            cmd = [driver,'--batch','session-'+m,'0',str(w or 1024),str(BATCH),str(N)]
            result = subprocess.check_output(cmd,input=data)
            rows = [list(map(int,line.split(b','))) for line in result.splitlines()]
            if [v for ns,v in rows]!=expected:
                raise ValueError((d,i,w,m))
            writer.writerows((d,i,w,m,t,ns,v) for t,(ns,v) in enumerate(rows))
        out.flush()


if __name__ == '__main__':
    with gzip.GzipFile('session.csv.gz','wb',mtime=0) as archive:
        with io.TextIOWrapper(archive,encoding='ascii',newline='') as out:
            replay(sys.argv[1],out)
