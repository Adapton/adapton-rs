"""Matched replays of a dynamic ordered forest, from docs/anderson/trees."""
import csv
import random
import subprocess
import sys
from array import array
from pathlib import Path

END = (1 << 22) - 1
SIZES = (16384,65536,262144,1048576)
NAMES = ("fresh","position","vertex","round","local")


def workload(n):
    rng = random.Random(937)
    size = n//8
    roots = list(range(0,n,size))
    parent = array("i",[-1])*n
    kids = [[] for _ in range(n)]
    for r,root in enumerate(roots):
        for i in range(1,size):
            if r%4 == 0:
                p = rng.randrange(i)
            elif r%4 == 1:
                p = (i-1)//2
            elif r%4 == 2:
                p = i-1 if i%32 else rng.randrange(i)
            else:
                p = 0 if i%7==0 else rng.randrange(i)
            parent[root+i] = root+p
            kids[root+p].append(root+i)

    # Explicit parent/child oracle. These summaries never read tour links.
    weights = bytearray(1+(v*37+11)%127 for v in range(n))
    count,total,peak,height = (array("i",[0])*n for _ in range(4))

    def update(v):
        c,t,p,h = 1,weights[v],0,0
        for u in kids[v]:
            c += count[u]
            t += total[u]
            p = max(p,peak[u])
            h = max(h,height[u])
        count[v],total[v],peak[v],height[v] = c,t,p+weights[v],h+1

    for v in reversed(range(n)):
        update(v)
    marks = [max(kids[root],key=count.__getitem__) for root in roots]

    def observe():
        return [x for r,m in zip(roots,marks)
                for x in (count[r],total[r],peak[r],height[r],total[m])]

    entry = array("i",[0])*n
    exit_at = array("i",[0])*n
    tokens = bytearray()
    for root in roots:
        stack = [root]
        while stack:
            v = stack.pop()
            if v >= 0:
                entry[v] = len(tokens)
                tokens.append(128+weights[v])
                stack.append(~v)
                stack.extend(reversed(kids[v]))
            else:
                exit_at[~v] = len(tokens)
                tokens.append(128-weights[~v])
    assert len(tokens) == 2*n

    edits,undo = [],[]
    expected = [observe()]

    def move(v,p):
        old = parent[v]
        assert old != p and v not in roots
        a = p
        while a != -1:
            assert a != v
            a = parent[a]
        back = END
        if old != -1:
            i = kids[old].index(v)
            back = exit_at[kids[old][i-1]] if i else entry[old]
            kids[old].pop(i)
        if p != -1:
            kids[p].insert(0,v)
        parent[v] = p
        for ancestor in (old,p):
            while ancestor != -1:
                update(ancestor)
                ancestor = parent[ancestor]
        edits.append((entry[v],exit_at[v],entry[p] if p != -1 else END))
        undo.append((entry[v],exit_at[v],back))
        expected.append(observe())

    def component(i):
        while parent[i] >= 0:
            i = parent[i]
        return i

    for r in range(4):
        root = roots[r]
        v = max(kids[root], key=count.__getitem__)
        move(v,-1)
        move(v,roots[4+r]+size//3)
        # Move an interior branch under a different parent in the same component.
        dest_root = roots[4+r]
        u = max(kids[dest_root],key=count.__getitem__)
        if len(kids[dest_root]) >= 2:
            other = next(x for x in kids[dest_root] if x != u)
            move(u,other)
        else:
            move(max(kids[u],key=count.__getitem__),dest_root)
        # Move a branch back to the original tree at a new attachment point.
        assert component(v) == dest_root
        move(v,root)
    assert len(edits)==16
    edits += undo[::-1]
    expected += expected[-2::-1]
    header = [n]
    for r,m in zip(roots,marks):
        header.extend([entry[r],entry[m],exit_at[m]])
    header.append(len(edits))
    for edit in edits:
        header.extend(edit)
    return ("\n".join(map(str,header))+"\n").encode()+tokens,expected


def configs(n):
    yield "scan",0,32,0
    for schedule in (0,1):
        for policy in (0,1,2,3,4):
            for base in (0,2,4,6):
                yield NAMES[policy],policy,base,schedule


def replay(config,demand,trial,raw,expected):
    name,policy,base,schedule = config
    counts = trial == 3
    cmd = [sys.argv[1],str(policy),str(base),str(schedule),str(demand),str(int(counts))]
    rows = subprocess.check_output(cmd,input=raw,timeout=120).splitlines()
    if len(rows) != len(expected):
        raise ValueError("incomplete replay")
    for step,(line,want) in enumerate(zip(rows,expected)):
        ns,misses,reevals,checks,gets,*answer = map(int,line.split(b","))
        if answer != want[:5*demand]:
            raise ValueError((config,demand,trial,step,answer,want))
        yield [name,schedule,64<<base if name != "scan" else 0,step,
               "" if counts else ns,misses,reevals,checks,gets]


def main():
    dest = Path("samples.csv")
    if "--resume" not in sys.argv or not dest.exists():
        dest.write_text("vertices,demand,trial,policy,random,width,step,ns,misses,reevals,checks,gets\n")
    with dest.open() as f:
        done = {(int(r["vertices"]),int(r["demand"]),int(r["trial"])) for r in csv.DictReader(f)}
    for n in SIZES:
        raw,expected = workload(n)
        for demand in (1,8):
            for trial in range(4):
                key = n,demand,trial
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


if __name__ == "__main__":
    main()
