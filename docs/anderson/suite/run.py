"""Run from suite/ with the native executable as the sole argument."""
import csv
import subprocess
import sys
from pathlib import Path
from cases import CASES


def measure(name, n, output):
    inputs, gates, cycle, expected = CASES[name](name, n)
    repeats = 32 if n == 16384 and name not in ("Local material", "Global light", "List splice", "Forest roots", "LCA") else 1
    trace = [[]] + cycle*repeats
    oracle = expected[:1] + expected[1:]*repeats
    tokens = [len(inputs), len(gates), len(trace)] + inputs
    for gate in gates:
        tokens.extend(gate)
    for batch in trace:
        tokens.append(len(batch))
        for edit in batch:
            tokens.extend(edit)
    buf = ("\n".join(map(str, tokens))+"\n").encode()
    rows = []
    for pair in range(3):
        times = {}
        for mode in (("fresh","graph") if pair%2 == 0 else ("graph","fresh")):
            result = subprocess.check_output([sys.argv[1], mode], input=buf)
            samples = [tuple(map(int, line.split(b","))) for line in result.splitlines()]
            if [answer for ns,answer in samples] != oracle:
                raise ValueError((name,n,pair,mode))
            times[mode] = [ns for ns,answer in samples]
        for step, answer in enumerate(oracle):
            rows.append([name,n,len(gates),pair,step,times["fresh"][step],times["graph"][step],answer])
    with output.open("a") as f:
        csv.writer(f, lineterminator="\n").writerows(rows)


out = Path("runs.csv")
if "--resume" not in sys.argv or not out.exists():
    out.write_text("case,n,gates,pair,step,fresh_ns,graph_ns,answer\n")
with out.open() as f:
    done = {(r["case"], int(r["n"])) for r in csv.DictReader(f)}
for n in (64, 256, 1024, 4096, 16384):
    for name in CASES:
        if (name,n) not in done:
            measure(name,n,out)
