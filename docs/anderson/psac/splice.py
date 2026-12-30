"""Run from psac/ with release Rust and C++ executable paths."""
import csv
import os
import random
import subprocess
import sys


def history(n, width, count=0):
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
        if count:
            from itertools import accumulate
            prefix = list(accumulate((weights[i] for i in order), initial=0))
            queries = random.Random(4006 + len(expected))
            script.append(count)
            values = []
            for _ in range(count):
                a, b = sorted(queries.sample(range(n//stride+1), 2))
                a, b = a*stride, b*stride
                script.extend([order[a], order[b-1]])
                values.append(prefix[b]-prefix[a])
            expected.append(values)
        else:
            expected.append([sum(weights[j] for j in order[:order.index(n//2-1)+1])])
        old = order
    return ' '.join(map(str, [n,width]+script*2)), expected*2


if __name__ == "__main__":
    os.environ['PARLAY_NUM_THREADS'] = '1'
    ranges = '--ranges' in sys.argv[3:]
    rng = random.Random(4007 if ranges else 4005)
    with open('ranges.csv' if ranges else 'splice.csv', 'w') as out:
        write = csv.writer(out, lineterminator='\n').writerow
        write((['queries'] if ranges else []) + ['bytes', 'width', 'trial', 'port', 'mode', 'run', 'step', 'answer', 'ns'])
        for size, count in ([(1048576, q) for q in [1, 16, 64, 256, 1024]] if ranges else [(n, 0) for n in [16384, 65536, 262144, 1048576]]):
            for width in [1024, 4096]:
                print(size, width, count, flush=True)
                script, expected = history(size//width, width, count)
                for trial in range(5):
                    jobs = [(p, m) for p in ['rs', 'cpp']
                            for m in ['fresh', 'walk', 'dd' if p == 'rs' else 'psac']]
                    if ranges:
                        jobs.extend([('cpp','index'), ('rs','index')])
                    rng.shuffle(jobs)
                    for port, mode in jobs:
                        binary = sys.argv[1 if port == 'rs' else 2]
                        result = subprocess.check_output([binary, mode] + (["--ranges"] if ranges else []), text=True,
                                                         input=script, timeout=30)
                        for step, (line, want) in enumerate(zip(result.splitlines(), expected, strict=True)):
                            *got, ns = map(int, line.split())
                            assert got == want, (port, mode, step, got, want)
                            write(([count] if ranges else []) + [size, width, trial, port, mode, step//33, step%33, sum(got), ns])
