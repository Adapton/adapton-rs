"""Replay the same edits in Fresh, timing and counter modes."""
import csv
import gc
import random
import subprocess
import sys
from pathlib import Path
from cases import comb


def expected_work(indices, n):
    # A reader and rake per edited pendant, plus the final root projection.
    total = 2*len(indices) + 1
    level = set(indices)
    while n > 1:
        # Right-child changes also re-run the affine product.
        total += sum(i % 2 for i in level)
        level = {i//2 for i in level}
        total += len(level)
        n //= 2
    return total


def replay(n, trial):
    rng = random.Random(9100 + trial)
    layout = ["clustered", "random", "scattered"]
    jobs = [(kind, 2**i) for i in range(n.bit_length()-2) for kind in layout]
    rng.shuffle(jobs)
    jobs.insert(0, ("startup", 0))
    inputs, gates, _, _ = comb("Clustered RC", n)
    buf = bytearray()

    def emit(values):
        buf.extend(("\n".join(map(str, values))+"\n").encode())

    emit([len(inputs), len(gates), len(jobs)])
    emit(inputs)
    for gate in gates:
        emit(gate)
    del gates, inputs
    gc.collect()
    values = [1]*n
    oracle = []
    for kind, k in jobs:
        if kind == "clustered":
            start = rng.randrange(n-k+1)
            indices = range(start, start+k)
        elif kind == "scattered":
            stride = n//k
            indices = range(rng.randrange(stride), n, stride)
        else:
            indices = sorted(rng.sample(range(n), k))
        emit([k])
        for i in indices:
            values[i] += 1
            emit([n+i, values[i]])
        oracle.append((n+sum(values), expected_work(indices, n) if k else 0))
    runs = {}
    for mode in (["graph", "fresh"] if trial%2 else ["fresh", "graph"]) + ["counts"]:
        raw = subprocess.check_output([sys.argv[1], mode], input=buf)
        rows = [tuple(map(int, line.split(b","))) for line in raw.splitlines()]
        if [row[1] for row in rows] != [a for a,w in oracle]:
            raise ValueError((n,trial,mode))
        runs[mode] = rows
    for step,(kind,k) in enumerate(jobs):
        work, answer, signals, checks, misses = runs["counts"][step]
        predicted = oracle[step][1]
        if work != predicted or (step and misses):
            raise ValueError((n,trial,kind,k,work,predicted,misses))
        yield [n,trial,step,kind,k,runs["fresh"][step][0],runs["graph"][step][0],
               answer,work,predicted,signals,checks,misses]


out = Path("batches.csv")
if "--resume" not in sys.argv or not out.exists():
    out.write_text("n,trial,step,layout,k,fresh_ns,graph_ns,answer,reevaluations,predicted,signals,checks,misses\n")
with out.open() as source:
    done = {(int(r["n"]),int(r["trial"])) for r in csv.DictReader(source)}
for size in (4096,16384,65536,262144):
    for pair in range(3):
        if (size,pair) not in done:
            print(size,pair,flush=True)
            result = list(replay(size,pair))
            with out.open("a") as dest:
                csv.writer(dest,lineterminator="\n").writerows(result)
