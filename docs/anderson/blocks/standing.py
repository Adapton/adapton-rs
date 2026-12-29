"""Run in blocks/ with an absolute path to anderson_blocks or main.exe."""
import csv
import random
import subprocess
import sys

publisher = '--publisher' in sys.argv[2:]
rng = random.Random(3902 if publisher else 3901)
modes = ['fresh','direct','region','buffered','adapter'] if publisher else ['fresh','direct','group','region','eager','buffered']


def trace(n, k, layout, size):
    data = bytes((i*37+23)%251 for i in range(n))
    current = bytearray(data)
    def answer():
        h = 0
        for v in current:
            if v < (125 if k else 255):
                h = (257*h+v)&0x3fffffff
        return h
    expected = [answer()]
    forward, undo = [], []
    for t in range(16):
        start = (7919*t+3)%n
        batch, inverse = [], []
        for j in range(size):
            i = (start+j*(n//size if layout=='spread' else 1))%n
            if layout in ('repeat','cancel'):
                i = start
            old = current[i]
            v = 250-old if k else (255 if old!=255 else data[i])
            if layout=='repeat':
                v = (j*37+t)%251
            batch.append((i,v))
            inverse.append((i,old))
            current[i] = v
        forward.extend(batch)
        undo.extend(inverse)
        expected.append(answer())
    return data,forward+undo[::-1],expected+expected[-2::-1]


if __name__ == "__main__":
    with open('publisher.csv' if publisher else 'standing.csv','w') as f:
        writer=csv.writer(f,lineterminator='\n')
        writer.writerow('case,n,width,layout,size,trial,mode,step,ns,answer'.split(','))
        for n in [4096,16384,65536,262144,1048576]:
            for k,name in enumerate(['List contraction','BST filter']):
                print(n,name,flush=True)
                jobs=[('single',1)]
                if n>=16384:
                    jobs.extend((layout,b) for b in [16,256] for layout in ['cluster','spread'])
                if n==1048576:
                    jobs.extend([('repeat',256),('cancel',256)])
                for layout,size in jobs:
                    data,edits,expected=trace(n,k,layout,size)
                    args=[str(v) for e in edits for v in e]
                    for w in ([1024,4096] if size==1 else [1024]):
                        for trial in range(3):
                            order=modes.copy()
                            rng.shuffle(order)
                            for mode in order:
                                raw=subprocess.check_output([sys.argv[1],'--batch',mode,str(k),str(w),str(size),*args],input=data)
                                rows=[tuple(map(int,r.split(b','))) for r in raw.splitlines()]
                                if [a for _,a in rows]!=expected:
                                    raise ValueError((n,k,layout,size,mode))
                                writer.writerows([name,n,w,layout,size,trial,mode,i,ns,a] for i,(ns,a) in enumerate(rows))
