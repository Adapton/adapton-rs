"""Compile fixed input topologies; check answers using direct Python algorithms."""
import math
import random

MASK = (1 << 30) - 1


class Circuit:
    def __init__(self, values):
        self.values = values
        self.gates = []

    def op(self, op, a, b):
        self.gates.append((op, a, b))
        return len(self.values) + len(self.gates) - 1

    def reduce(self, items, combine, randomized=False):
        # Compress disjoint adjacent pairs, retaining unmatched boundaries.
        rng = random.Random(23)
        while len(items) > 1:
            result = []
            i = 0
            while i < len(items):
                if i + 1 < len(items) and (not randomized or rng.randrange(3)):
                    result.append(combine(items[i], items[i+1]))
                    i += 2
                else:
                    result.append(items[i])
                    i += 1
            items = result
        return items[0]

    def replay(self, batches, oracle):
        # All recorded gates must contribute to the output. Drop dead fields.
        live = {len(self.values) + len(self.gates) - 1}
        if any(op == 8 for op, _, _ in self.gates):
            # An indirect lookup can reach any slot in its table.
            live.update(range(len(self.values), len(self.values) + len(self.gates)))
        for i in reversed(range(len(self.gates))):
            if len(self.values) + i in live:
                live.update(self.gates[i][1:])
        remap = {i: i for i in range(len(self.values))}
        gates = []
        for i, (op, a, b) in enumerate(self.gates, len(self.values)):
            if i in live:
                remap[i] = len(self.values) + len(gates)
                gates.append((op, remap[a], remap[b]))
        values = self.values.copy()
        answers = [oracle(values)]
        edits, undo = [], []
        for batch in batches:
            undo.append([(i, values[i]) for i, x in batch])
            for i, x in batch:
                values[i] = x
            edits.append(batch)
            answers.append(oracle(values))
        cycle = edits + undo[::-1]
        expected = answers[1:] + answers[-2::-1]
        assert len(set(answers)) > 1
        return self.values, gates, cycle, [answers[0]] + expected


def sequence(name, n):
    # Each interval carries (polynomial fingerprint, base raised to output length).
    filtering = name == "BST filter"
    values = [(i*37+23) % 251 for i in range(n)]
    c = Circuit(values + [1, 256, 125])
    op = c.op
    leaves = []
    for i in range(n):
        keep = op(5, i, n+2) if filtering else op(5, i, n+1)
        leaves.append((op(2, i, keep), op(0, n, op(2, n+1, keep))))

    def join(a, b):
        return op(7, op(6, a[0], b[1]), b[0]), op(6, a[1], b[1])

    h, _ = c.reduce(leaves, join, randomized=not filtering)
    # Select the hash field as the root.
    c.op(3, h, h)

    def oracle(v):
        h = 0
        for x in v[:n]:
            if x < (125 if filtering else 256):
                h = (257*h+x) & MASK
        return h

    batches = []
    for t in range(16):
        i = (7919*t+3) % n
        batches.append([(i, 250-values[i] if filtering else 256)])
    return c.replay(batches, oracle)


def comb(name, n):
    # Each spine vertex has one pendant vertex. Rake pendants, then
    # compress the spine by composing x -> count + edge_present * x.
    cut = name == "Forest cut/link"
    near = name == "Nearest mark"
    c = Circuit([1]*n + [0 if near else 1]*n + [1, n+1])
    op = c.op
    if near:
        # A marked pendant is at distance i+1 from the left endpoint.
        # Compress using the min-plus transfer x -> min(mark, length+x).
        leaves = [(op(1, 2*n+1, op(2, op(1, 2*n+1, 2*n), n+i)), 2*n) for i in range(n)]

        def join(a, b):
            return op(3, a[0], op(0, a[1], b[0])), op(0, a[1], b[1])
    else:
        leaves = [(op(0, i, n+i), 2*n) for i in range(n)]
        if cut:
            leaves = [(op(0, 2*n, n+i), i) for i in range(n)]

        def join(a, b):
            return op(0, a[0], op(2, a[1], b[0])), op(2, a[1], b[1])

    root, _ = c.reduce(leaves, join, randomized=name == "Random RC")
    c.op(3, root, root)

    def oracle(v):
        if near:
            return next((i+1 for i in range(n) if v[n+i]), n+1)
        total = 0
        for i in range(n):
            total += (1 if cut else v[i]) + v[n+i]
            if cut and not v[i]:
                break
        return total

    batches = []
    for t in range(16):
        if near:
            batch = [(2*n-1-t*(n//16), 1)]
        elif cut:
            batch = [(n-2-t*(n//16), 0)]
        else:
            stride = n//8 if name == "Scattered RC" else 1
            batch = [(n+(t*31+j*stride) % n, t+2) for j in range(8)]
        batches.append(batch)
    return c.replay(batches, oracle)


def triangles(name, n):
    # Terminal i and i+1 share a direct edge and a detour via vertex n+1+i.
    # A chain of triangles is a cactus. Distinct blocks meet at articulations.
    connect = name == "Connectivity"
    msf = name == "MSF insertion"
    base = [9, 8, 7] if msf else [20, 21, 22]
    c = Circuit(base*n + [0])
    op = c.op
    nodes = []
    for a in range(0, 3*n, 3):
        b, d = a+1, a+2
        if connect:
            nodes.append(op(5, 3*n, op(4, a, op(3, b, d))))
        else:
            nodes.append(op(1, op(0, op(0, a, b), d), op(4, a, op(4, b, d))))
    c.reduce(nodes, lambda a, b: op(0 if msf else 3, a, b))

    def oracle(v):
        if name == "Minimum cut":
            # Enumerate the cuts isolating each of the three vertices in a block.
            return min(min(a+b, a+d, b+d) for a,b,d in zip(v[0:3*n:3], v[1:3*n:3], v[2:3*n:3]))
        parent = list(range(2*n+1))

        def find(i):
            while i != parent[i]:
                parent[i] = parent[parent[i]]
                i = parent[i]
            return i

        edges = []
        for i in range(n):
            a,b,d = v[3*i:3*i+3]
            edges.extend([(a,i,i+1), (b,i,n+1+i), (d,i+1,n+1+i)])
        total = 0
        for w,u,z in sorted(edges):
            x,y = find(u), find(z)
            if w and x != y:
                parent[x] = y
                total += w
        return int(find(0) == find(n)) if connect else total

    batches = []
    for t in range(16):
        if connect:
            i = 3*((t//2*7919) % n)
            batches.append([(i, 0), (i+1, 0 if t%2 == 0 else 21)])
        else:
            batches.append([(3*((t*7919) % n), 1+t%6 if msf else 16-t)])
    return c.replay(batches, oracle)


def path(name, n):
    # Path edge weights. The closing edge turns the path into a cycle.
    values = [100+(i*13)%47 for i in range(n)]
    c = Circuit(values + [10**6])
    op = c.op
    if name == "Two-respecting cut":
        def combine(a, b):
            lo = op(3, a[0], b[0])
            hi = op(3, op(4, a[0], b[0]), op(3, a[1], b[1]))
            return lo, hi
        a, b = c.reduce([(i, n) for i in range(n)], combine)
        op(0, a, b)

        def oracle(v):
            return sum(sorted(v[:n])[:2])

        batches = [[(t*7919 % n, 16-t)] for t in range(16)]
    else:
        # Mixed path updates and queries on a rooted path. Flip the observed
        # suffix using a selector, while editing a short contiguous interval.
        c.values.append(0)
        left = c.reduce(list(range(n//2)), lambda x,y: op(4,x,y))
        right = c.reduce(list(range(n//2,n)), lambda x,y: op(4,x,y))
        op(0, right, op(2, n+1, op(1, op(4,left,right), right)))

        def oracle(v):
            return max(v[0 if v[-1] else n//2:n])

        batches = [[(n+1, t%2)] + [((t*7919+j)%n, 200+t) for j in range(8)] for t in range(16)]
    return c.replay(batches, oracle)


def geometry(n):
    # Orthographic rays and one specular bounce. Geometry stays fixed.
    balls = [(-0.48,0,0,0.46), (0.47,0,0.1,0.46), (0,0.65,0.1,0.32)]
    def dot(x,y):
        return sum(a*b for a,b in zip(x,y))

    def hit(origin, direction, exclude=-1):
        closest = math.inf
        found = None
        for i, (x,y,z,r) in enumerate(balls):
            if i == exclude:
                continue
            offset = [a-b for a,b in zip(origin, (x,y,z))]
            b = dot(direction, offset)
            disc = b*b - dot(offset,offset) + r*r
            if disc >= 0:
                t = -b-math.sqrt(disc)
                if 0 < t < closest:
                    closest = t
                    point = [a+t*d for a,d in zip(origin,direction)]
                    normal = [(a+t*d)/r for a,d in zip(offset,direction)]
                    found = i, point, normal
        return found

    width = math.isqrt(n)
    for i in range(n):
        origin = ((i%width+0.5)*2/width-1, (i//width+0.5)*2/width-1, -2)
        first = hit(origin, (0,0,1))
        if not first:
            yield None
            continue
        obj, p, normal = first
        reflected = [d-2*normal[2]*v for d,v in zip((0,0,1),normal)]
        second = hit(p, reflected, obj)
        other = second[0] if second else 5
        yield obj, other


def rays(name, n):
    c = Circuit([17, 61, 111, 2, 3, 0])
    op = c.op
    pixels, hits = [], []
    for hit in geometry(n):
        if hit is None:
            continue
        obj,other = hit
        hits.append((obj,other))
        pixels.append(op(2, 3, op(0, op(2, obj, 4), other)))
    assert any(b != 5 for a,b in hits)
    c.reduce(pixels, lambda a,b: op(0,a,b))

    def oracle(v):
        return sum(v[3]*(3*v[i]+v[j]) for i,j in hits)

    source = 3 if name == "Global light" else 2
    return c.replay([[(source, 4+t)] for t in range(16)], oracle)


CASES = {"List contraction": sequence, "BST filter": sequence,
         "Local material": rays, "Global light": rays,
         "Clustered RC": comb, "Scattered RC": comb,
         "Random RC": comb, "Forest cut/link": comb,
         "Nearest mark": comb, "Mixed path": path,
         "Connectivity": triangles, "MSF insertion": triangles,
         "Minimum cut": triangles, "Two-respecting cut": path}


def pointers(name, n):
    # Binary lifting. Lookup gates read a different named thunk when their
    # input pointer changes. Each round reads exclusively from earlier rounds.
    linked = name == "List splice"
    lca = name == "LCA"
    parent = [max(0,i-1) if linked else i//2 for i in range(n)]
    c = Circuit(parent + list(range(n)) + [0,1])
    op = c.op
    base = 0
    levels = [base]
    for _ in range((n//4-1 if linked else n.bit_length()).bit_length()):
        new = len(c.values)+len(c.gates)
        for i in range(n):
            op(8, base+i, base)
        base = new
        levels.append(base)
    if linked:
        # Observe a fixed-distance predecessor for every node. A splice
        # changes which links enter a window even when list length is fixed.
        table = levels[-1]
        c.reduce([op(2,n+i,table+i) for i in range(n)], lambda a,b: op(0,a,b))
        batches = []
        for t in range(16):
            i = 1+t*(n//16)
            batches.append([(i,i+1),(i+1,i-1),(i+2,i)])
    elif lca:
        queries = []
        for i in range(n//2,n,2):
            a, b = n+i, n+i+1
            for start in reversed(levels):
                x, y = op(8,a,start), op(8,b,start)
                different = op(5,op(3,x,y),op(4,x,y))
                a = op(0,a,op(2,different,op(1,x,a)))
                b = op(0,b,op(2,different,op(1,y,b)))
            queries.append(op(8,a,0))
        c.reduce(queries, lambda a,b: op(0,a,b))
        batches = [[(i, i//2 ^ 1)] for i in range(n//2,n//2+32,2)]
    else:
        c.reduce(list(range(base,base+n)), lambda a,b: op(0,a,b))
        batches = [[(i, i)] for i in range(n//4,n//4+16)]

    def oracle(v):
        if linked:
            order = [0]*n
            k = (set(range(n))-set(v[:n])).pop()
            for j in reversed(range(n)):
                order[j] = k
                k = v[k]
            assert len(set(order)) == n
            return sum(order[j]*order[max(0,j-n//4)] for j in range(n))
        if lca:
            result = 0
            for a in range(n//2,n,2):
                b = a+1
                while a != b:
                    a,b = v[a],v[b]
                result += a
            return result
        result = 0
        for i in range(n):
            while i != v[i]:
                i = v[i]
            result += i
        return result

    return c.replay(batches,oracle)


def window(name,n):
    # A fixed path plus a sliding window of optional length-two or
    # length-three chords. A length-two chord closes an odd cycle.
    odd = name == "Bipartite window"
    c = Circuit([0]*n+[1])
    op = c.op
    flags = [i for i in range(n) if not odd or i%2 == 0]
    active = c.reduce(flags,lambda a,b:op(4,a,b))
    op(1,n,active)
    batches = []
    for t in range(16):
        slot = t % 4
        batches.append([(slot, int(t%8 < 4))])

    def oracle(v):
        parent = list(range(n+3))
        colors = [0]*(n+3)
        adj = [[] for _ in parent]
        for i in range(n+2):
            adj[i].append(i+1)
            adj[i+1].append(i)
        for i,flag in enumerate(v[:n]):
            if flag:
                j = i+2+i%2
                adj[i].append(j)
                adj[j].append(i)
        colors[0] = 1
        stack = [(0,-1)]
        while stack:
            i, p = stack.pop()
            for j in adj[i]:
                if j == p:
                    continue
                if colors[j]:
                    if not odd or colors[i] == colors[j]:
                        return 0
                else:
                    colors[j] = -colors[i]
                    stack.append((j,i))
        return 1

    return c.replay(batches,oracle)


CASES.update({"List splice": pointers, "Forest roots": pointers, "LCA": pointers,
              "Bipartite window": window, "Cycle-free window": window})


def rc_tree(name, n):
    # A binary tree with unequal branch lengths. Each edge carries an affine
    # map from its child's cluster count to the contribution at its parent.
    rng = random.Random(123)
    slots = [0,0]
    parent = [0]
    children = [set() for _ in range(n)]
    for i in range(1,n):
        j = rng.randrange(len(slots))
        slots[j], slots[-1] = slots[-1], slots[j]
        p = slots.pop()
        parent.append(p)
        children[p].add(i)
        slots.extend([i,i])
    original = parent.copy()
    c = Circuit([1]*n + [0])
    op = c.op
    bias = [n]*n
    link = list(range(n))
    count = [0]*n  # Input 0 is the constant one.
    active = set(range(1,n))
    while active:
        # Select an independent set of degree-one and degree-two vertices.
        candidates = sorted(i for i in active if len(children[i]) <= 1)
        if name == "Randomized tree":
            rng.shuffle(candidates)
        chosen = set()
        for i in candidates:
            if parent[i] not in chosen and not children[i].intersection(chosen):
                chosen.add(i)
        assert chosen
        for i in sorted(chosen):
            p = parent[i]
            children[p].remove(i)
            if not children[i]:  # Rake
                message = op(0, bias[i], op(2, link[i], count[i]))
                count[p] = op(0, count[p], message)
            else:  # Compress
                j = next(iter(children[i]))
                parent[j] = p
                children[p].add(j)
                bias[j] = op(0,bias[i],op(2,link[i],op(0,count[i],bias[j])))
                link[j] = op(2,link[i],link[j])
        active -= chosen
    op(3,count[0],count[0])

    def oracle(v):
        connected = [1]*n
        for i in range(1,n):
            connected[i] = v[i] and connected[original[i]]
        return sum(connected)

    cuts = random.Random(777).sample(range(1,n),32)
    return c.replay([[(i,0) for i in cuts[j:j+2]] for j in range(0,32,2)],oracle)


CASES.update({"Greedy tree": rc_tree, "Randomized tree": rc_tree})
