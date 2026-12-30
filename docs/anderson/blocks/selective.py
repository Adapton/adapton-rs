"""From blocks/ run taskset -c 2 python3 -B selective.py /absolute/path/to/driver."""
import csv
import random
import subprocess
import sys

WIDTH = 1024
MASK = (1 << 30) - 1
SIZES = (102400, 204800, 409600, 1024000)
VISIBLE = (1, 5, 10, 25, 50, 100)
ROOTS = (0, 50, 1, 51, 4, 54, 9, 59, 24, 74, 49, 99, 0, 50, 1, 51)


def history(n, kind):
    span = n // 100
    data = bytes((37*i+23) % 251 for i in range(n))
    current = bytearray(data)
    def scan(root):
        h = 0
        for x in current[root*span:(root+1)*span]:
            if x < (125 if kind else 255):
                h = (257*h+x) & MASK
        return h
    snapshots = [[scan(i) for i in range(100)]]
    forward, undo = [], []
    for t, root in enumerate(ROOTS):
        i = root*span + (7919*t+3) % span
        old = data[i]
        forward.append((i, (0 if old >= 125 else 250) if kind else 255))
        undo.append((i, old))
    edits = forward + undo[::-1]
    assert len(set(i for i,v in forward)) == 16
    for i,v in edits:
        current[i] = v
        row = snapshots[-1].copy()
        row[i//span] = scan(i//span)
        snapshots.append(row)
    assert current == data and snapshots[0] == snapshots[-1]
    return data, edits, snapshots


def replay(exe, f, confirm=False):
    rng = random.Random(4103 if confirm else 4102)
    out = csv.writer(f, lineterminator='\n')
    out.writerow('case,n,schedule,visible,mode,trial,step,ns,rss_kib,leaves,joins,edited,observed'.split(','))
    for n in (SIZES[-1:] if confirm else SIZES):
        for k, name in enumerate(('List','Filter')):
            print(n, name, flush=True)
            data, edits, snapshots = history(n,k)
            args = [str(x) for edit in edits for x in edit]
            for schedule in ('fixed','moving'):
                starts = [50*(i//4%2) if schedule=='moving' else 0 for i in range(33)]
                for visible in ((100,1) if confirm else VISIBLE):
                    expected = [(row+row)[i:i+visible] for row,i in zip(snapshots, starts)]
                    modes = ['fresh','direct','group','region','deferred']
                    if schedule=='fixed':
                        modes.append('visible')
                    for trial in range(6):
                        rng.shuffle(modes)
                        for mode in modes:
                            prefix = 'select-count-' if trial==5 else 'select-'
                            cmd = ['/usr/bin/time','-f','%M',exe,'--batch',prefix+schedule+'-'+mode,
                                   str(k),str(WIDTH),str(visible),*args]
                            p = subprocess.run(cmd,input=data,capture_output=True)
                            if p.returncode:
                                raise RuntimeError(p.stderr[:500])
                            peak = int(p.stderr)
                            rows = [list(map(int,line.split(b','))) for line in p.stdout.splitlines()]
                            if [row[3:] for row in rows] != expected:
                                raise ValueError((name,n,schedule,visible,mode,trial))
                            for step,(ns,l,j,*_) in enumerate(rows):
                                r = edits[step-1][0]//(n//100) if step else -1
                                seen = int(step>0 and (r-starts[step])%100 < visible)
                                out.writerow([name,n,schedule,visible,mode,trial,step,
                                              ns if trial<5 else 0,peak if trial<5 and not step else 0,l,j,r,seen])
                    f.flush()


if __name__ == '__main__':
    confirm = '--confirm' in sys.argv
    with open('selective-confirm.csv' if confirm else 'selective.csv','w') as f:
        replay(sys.argv[1],f,confirm)
