"""Untimed differential test. Run next to run.py with the native binary as argv[1]."""
import random
import sys
from run import END, configs, replay


def extra_trace(seed):
    # Eight 512-vertex trees. Include pure chains and stars, and make
    # later moves anywhere in the forest, including single-vertex moves.
    rng = random.Random(seed)
    n = 4096
    roots = list(range(0,n,512))
    marks = [r+1 for r in roots]
    children = [[] for _ in range(n)]
    parent = [-1]*n
    weight = [rng.randrange(1,128) for _ in range(n)]
    for v in range(n):
        if v in roots:
            continue
        r = v//512*512
        p = r if r == 0 else v-1 if r == 512 else rng.randrange(r,v)
        children[p].append(v)
        parent[v] = p

    # Emit the original tree once. Later observations use full DFS,
    # with no incrementally maintained weights or aggregate caches.
    events = bytearray()
    entry,close = {},{}

    def emit(v):
        entry[v] = len(events)
        events.append(128+weight[v])
        for u in children[v]:
            emit(u)
        close[v] = len(events)
        events.append(128-weight[v])

    for r in roots:
        emit(r)

    def scan(v):
        visits = [(v,0,0)]
        count = total = peak = height = 0
        while visits:
            u,path,depth = visits.pop()
            count += 1
            total += weight[u]
            peak = max(peak,path+weight[u])
            height = max(height,depth+1)
            visits.extend((w,path+weight[u],depth+1) for w in children[u])
        return count,total,peak,height

    def observe():
        answers = []
        for r,m in zip(roots,marks):
            answers.extend(scan(r))
            answers.append(scan(m)[1])
        return answers

    expected = [observe()]
    edits = []

    def move(v,p):
        old = parent[v]
        if old != -1:
            children[old].remove(v)
        parent[v] = p
        if p != -1:
            children[p].insert(0,v)
        edits.append((entry[v],close[v],END if p==-1 else entry[p]))
        expected.append(observe())

    # Detach a landmark leaf from the star, then attach it to the chain.
    move(1,-1)
    move(1,1023)
    for step in range(48):
        while True:
            v,p = rng.randrange(n),rng.randrange(n)
            if v in roots or parent[v] == p:
                continue
            a = p
            while a not in (-1,v):
                a = parent[a]
            if a == -1:
                break
        if step%4 == 0:
            move(v,-1)
        move(v,p)
    header = [n]
    for r,m in zip(roots,marks):
        header.extend((entry[r],entry[m],close[m]))
    header.append(len(edits))
    for e in edits:
        header.extend(e)
    return ("\n".join(map(str,header))+"\n").encode()+events,expected


if __name__ == "__main__":
    checked = 0
    for seed in (61,97):
        data,expected = extra_trace(seed)
        for cfg in configs(4096):
            checked += len(list(replay(cfg,8,0,data,expected)))
    print(f"{checked} full-forest observations passed for {sys.argv[1]}")
