"""Run from psac/ with release Rust and C++ executable paths."""
import csv
import os
import random
import subprocess
import sys


def history(n, width):
    stride = 4096//width
    rng = random.Random(4004 + n//stride)
    order = list(range(n))
    states = [order]
    for _ in range(16):
        while True:
            ends = [0, *sorted(i*stride for i in rng.sample(range(1, n//stride), 3)), n]
            pieces = [order[i:j] for i, j in zip(ends, ends[1:])]
            # Break all three original adjacencies.
            perm = rng.sample(range(4), 4)
            if all(b != a + 1 for a, b in zip(perm, perm[1:])):
                break
        order = sum((pieces[i] for i in perm), [])
        states.append(order)
    weights = [sum((37*i+i//251) % 251 for i in range(j*width, (j+1)*width))
               for j in range(n)]
    script = []
    expected = []
    old = states[0]
    for order in states + states[-2::-1]:
        before = set(zip(old, old[1:]))
        after = set(zip(order, order[1:]))
        edits = [(i, n) for i, _ in sorted(before-after)] + sorted(after-before)
        assert len(edits) == (6 if expected else 0)
        script.extend([order[0], len(edits)])
        for pair in edits:
            script.extend(pair)
        expected.append(sum(weights[j] for j in order[:order.index(n//2-1)+1]))
        old = order
    return ' '.join(map(str, [n,width]+script*2)), expected*2


os.environ['PARLAY_NUM_THREADS'] = '1'
rng = random.Random(4005)
with open('splice.csv', 'w') as out:
    write = csv.writer(out, lineterminator='\n').writerow
    write(['bytes', 'width', 'trial', 'port', 'mode', 'run', 'step', 'answer', 'ns'])
    for size in [16384, 65536, 262144, 1048576]:
        for width in [1024, 4096]:
            print(size, width, flush=True)
            script, expected = history(size//width, width)
            for trial in range(5):
                jobs = [(p, m) for p in ['rs', 'cpp']
                        for m in ['fresh', 'walk', 'dd' if p == 'rs' else 'psac']]
                rng.shuffle(jobs)
                for port, mode in jobs:
                    binary = sys.argv[1 if port == 'rs' else 2]
                    result = subprocess.check_output([binary, mode], text=True,
                                                     input=script, timeout=30)
                    for step, (line, want) in enumerate(zip(result.splitlines(), expected, strict=True)):
                        got, ns = map(int, line.split())
                        assert got == want, (port, mode, step, got, want)
                        write([size, width, trial, port, mode, step//33, step%33, got, ns])
