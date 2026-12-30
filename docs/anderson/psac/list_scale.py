"""Check and measure contraction and chain programs against upstream Seq."""
import csv
import os
from pathlib import Path
import random
import subprocess
import sys

from splice import history

HERE = Path(__file__).parent


def replay(cmd, script):
    result = subprocess.check_output(cmd, input=script, text=True, timeout=360)
    return [list(map(int, row.split())) for row in result.splitlines()]


def masked(script, masks, n):
    header, width, tail = script.split(' ', 2)
    return ' '.join([header, width, *masks[:8*(n.bit_length()-1)+16], tail])


def audit(rust, cpp, masks):
    for n in (16, 64, 256, 1024):
        script, expected = history(n, 1024)
        seq = replay([cpp, 'seq', 'audit'], script)
        dd = replay([rust, 'rounds', 'audit'], masked(script, masks, n))
        for i, (a, b, want) in enumerate(zip(seq, dd, expected, strict=True)):
            assert a[:1] == want and len(a) == 4*n+2
            assert a[:-1] == b[:-1], (n, i)
        print('checked', n, flush=True)


if __name__ == '__main__':
    os.environ['PARLAY_NUM_THREADS'] = '1'
    rust, cpp = sys.argv[1:3]
    masks = subprocess.check_output([cpp, 'masks'], text=True).split()
    if not __debug__:
        raise RuntimeError('Run without -O to verify all answers')
    audit(rust, cpp, masks)
    if len(sys.argv) == 3:
        sys.exit()
    kind = sys.argv[3]
    rng = random.Random(4044)
    if kind == 'work':
        with (HERE / 'list-work.csv').open('w') as out:
            write = csv.writer(out, lineterminator='\n').writerow
            write(['nodes','queries','mode','step','evaluations'])
            for n in (1024,4096,16384,65536):
                for q in (0,1,1024):
                    script, expected = history(n, 1048576//n, q)
                    extra = ['--ranges'] if q else []
                    for mode in ('dd','rounds'):
                        inp = masked(script,masks,n) if mode == 'rounds' else script
                        rows = replay([rust,mode,*extra], inp)
                        for i,(row,want) in enumerate(zip(rows,expected,strict=True)):
                            assert row[:-1] == want
                            if i >= 33:
                                write([n,q,mode,i-33,row[-1]])
        sys.exit()
    if kind == 'scale':
        jobs = [(n,q) for n in (1024,4096,16384,65536) for q in (0,1,16,64,256,1024)]
    elif kind == 'fixed':
        # The last point, 65,536 nodes of 16 bytes, is already in scale.
        jobs = [(n,q) for n in (1024,4096,16384) for q in (0,1024)]
    elif kind == 'large':
        jobs = [(n,q) for n in (262144,1048576) for q in (0,1024)]
    else:
        raise ValueError(kind)
    with (HERE / ('list-'+kind+'.csv')).open('w') as out:
        write = csv.writer(out, lineterminator='\n').writerow
        write(['nodes','queries','trial','mode','run','step','answer','ns'])
        for n, q in jobs:
            print(n, q, flush=True)
            width = 16 if kind == 'fixed' else 1048576//n
            script, expected = history(n, width, q)
            extra = ['--ranges'] if q else []
            modes = [('seq',cpp), ('rounds',rust)]
            if n <= 262144:
                modes.append(('psac',cpp))
            if n <= 65536:
                modes.append(('dd',rust))
            for trial in range(5):
                rng.shuffle(modes)
                for mode, exe in modes:
                    inp = masked(script,masks,n) if mode == 'rounds' else script
                    rows = replay([exe,mode,*extra], inp)
                    for i,(row,want) in enumerate(zip(rows,expected,strict=True)):
                        assert row[:-1] == want and row[-1] > 0, (n,q,trial,mode,i)
                        write([n,q,trial,mode,i//33,i%33,sum(want),row[-1]])
                    out.flush()
