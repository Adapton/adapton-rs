"""Run from docs/anderson/forest with the release executable as argument."""
import csv
import random
import subprocess
import sys
from pathlib import Path

BLOCK = 64
SIZES = (256, 1024, 4096, 16384)
NAMES = ("fresh", "position", "vertex", "round", "local")


def workload(n):
    # Keep a separate explicit sequence per component for the oracle.
    rng = random.Random(73)
    length = n//8
    forest = [list(range(i*length,(i+1)*length)) for i in range(8)]
    costs = []
    for i in range(n):
        vertices = range(i*BLOCK,(i+1)*BLOCK)
        path = sum((37*v+11) % 251 for v in vertices)
        costs.append((path,path+sum((71*v+13) % 257 for v in vertices)))

    def observe():
        suffix = {}
        for chain in forest:
            path = total = 0
            for i in reversed(chain):
                a,b = costs[i]
                path += a
                total += b
                suffix[i] = path,total
        assert len(suffix) == n
        answer = []
        for chain in forest:
            root = chain[0]
            answer.extend(suffix[root])
            answer.append(suffix[root + length//2][1])
        return answer

    edits = []
    expected = [observe()]
    for step in range(16):
        # Half of the exchanges involve the first component directly.
        i,j = (0,rng.randrange(1,8)) if step%2 == 0 else rng.sample(range(1,8),2)
        a,b = forest[i],forest[j]
        u,v = (rng.randrange(len(x)//4,3*len(x)//4) for x in (a,b))
        assert 0 < u < len(a) and 0 < v < len(b)
        edits.append((a[u-1],b[v-1]))
        forest[i],forest[j] = a[:u]+b[v:], b[:v]+a[u:]
        expected.append(observe())
    edits += edits[::-1]
    expected += expected[-2::-1]
    raw = [n,len(edits)] + [i for pair in edits for i in pair]
    return ("\n".join(map(str,raw))+"\n").encode(),expected


def configs(n):
    yield "scan",0,32,0
    for schedule in (0,1):
        for policy in (0,1,2,3,4):
            for base in range(0,min(9,n.bit_length()-2),2):
                yield NAMES[policy],policy,base,schedule


def replay(config,demand,trial,raw,expected):
    name,policy,base,schedule = config
    counts = trial == 3
    cmd = [sys.argv[1],str(policy),str(base),str(schedule),str(demand),str(int(counts))]
    rows = subprocess.check_output(cmd,input=raw).splitlines()
    if len(rows) != len(expected):
        raise ValueError("incomplete replay")
    for step,(line,want) in enumerate(zip(rows,expected)):
        ns,misses,reevals,checks,gets,*answer = map(int,line.split(b","))
        if answer != want[:3*demand]:
            raise ValueError((config,demand,trial,step,answer,want))
        yield [name,schedule,BLOCK<<base if name != "scan" else 0,step,
               "" if counts else ns,misses,reevals,checks,gets]


if __name__ == "__main__":
    dest = Path("samples.csv")
    if "--resume" not in sys.argv or not dest.exists():
        dest.write_text("spine,demand,trial,policy,random,width,step,ns,misses,reevals,checks,gets\n")
    with dest.open() as f:
        done = {(int(r["spine"]),int(r["demand"]),int(r["trial"])) for r in csv.DictReader(f)}
    for n in SIZES:
        raw,expected = workload(n)
        for demand in (1,8):
            for trial in range(4):
                key = n*BLOCK,demand,trial
                if key in done:
                    continue
                print(*key,flush=True)
                order = list(configs(n))
                random.Random(700+trial).shuffle(order)
                samples = []
                for config in order:
                    if trial == 3 and config[1] == 0:
                        continue
                    samples.extend([*key,*row] for row in replay(config,demand,trial,raw,expected))
                with dest.open("a") as f:
                    csv.writer(f,lineterminator="\n").writerows(samples)
