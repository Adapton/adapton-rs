"""Run from suite/ with absolute paths to the circuit and comb drivers."""
import csv
import gc
import random
import subprocess
import sys
from pathlib import Path
from cases import comb

SIZES = (4096, 16384, 65536, 262144, 1048576)
KINDS = ("clustered", "random", "scattered")


def trace(n, trial):
    rng = random.Random(9100+trial)
    jobs = [(k, kind) for k in (8, 64) for kind in KINDS]
    rng.shuffle(jobs)
    yield 0, "startup", 0, [], 2*n
    for k, kind in jobs:
        weights = [1]*n
        changes, undo = [], []
        for _ in range(16):
            if kind == "clustered":
                start = rng.randrange(n-k+1)
                indices = range(start,start+k)
            elif kind == "random":
                indices = sorted(rng.sample(range(n),k))
            else:
                stride = n//k
                indices = range(rng.randrange(stride),n,stride)
            before = [(i,weights[i]) for i in indices]
            after = [(i,v+1) for i,v in before]
            for i,v in after:
                weights[i] = v
            changes.append(after)
            undo.append(before)
        for step,batch in enumerate(changes+undo[::-1],1):
            yield k, kind, step, batch, 2*n + k*min(step,32-step)


def circuit(n, steps):
    inputs, gates, _, _ = comb("Clustered RC",n)
    buf = bytearray()
    for values in ([len(inputs),len(gates),steps],inputs):
        buf.extend(("\n".join(map(str,values))+"\n").encode())
    for op,a,b in gates:
        buf.extend(f"{op}\n{a}\n{b}\n".encode())
    return buf


def encode(jobs, offset):
    buf = bytearray()
    for k,kind,step,batch,answer in jobs:
        buf.extend(f"{k}\n".encode())
        for i,v in batch:
            buf.extend(f"{offset+i}\n{v}\n".encode())
    return buf


def measure(n,trial,base):
    jobs = list(trace(n,trial))
    compact = f"{n}\n{len(jobs)}\n".encode() + encode(jobs,0)
    full = base + encode(jobs,n)
    layouts = ["fresh","graph","scan"] + [str(2**e) for e in range(n.bit_length())]
    random.Random(4300+trial).shuffle(layouts)
    for order,layout in enumerate(layouts):
        if layout in ("fresh","graph"):
            cmd, payload = [sys.argv[1],layout],full
        else:
            cmd, payload = [sys.argv[2],"0" if layout=="scan" else layout],compact
        out = subprocess.check_output(cmd,input=payload)
        samples = [tuple(map(int,line.split(b","))) for line in out.splitlines()]
        if [x[1] for x in samples] != [x[-1] for x in jobs]:
            raise ValueError((n,trial,layout))
        for (k,kind,step,batch,_),(ns,answer) in zip(jobs,samples):
            touched = len({i//int(layout) for i,v in batch}) if layout.isdigit() else ""
            yield n,trial,order,layout,k,kind,step,ns,answer,touched


if __name__ == "__main__":
    dest = Path("comb-traces.csv")
    if "--resume" not in sys.argv or not dest.exists():
        dest.write_text("n,trial,order,layout,k,kind,step,ns,answer,touched\n")
    with dest.open() as f:
        done = {(int(r["n"]),int(r["trial"])) for r in csv.DictReader(f)}
    for n in SIZES:
        base = None
        for trial in range(3):
            if (n,trial) in done:
                continue
            if base is None:
                base = circuit(n, len(list(trace(n,trial))))
                gc.collect()
            print(n,trial,flush=True)
            rows = list(measure(n,trial,base))
            with dest.open("a") as f:
                csv.writer(f,lineterminator="\n").writerows(rows)
