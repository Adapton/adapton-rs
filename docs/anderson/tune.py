"""One Fresh replay per randomized block of layouts. Run after run.py."""
import csv
import random
import subprocess
import sys
from pathlib import Path

docs = Path("docs/anderson")
answers = {}
with (docs / "samples.csv").open() as source:
    for row in csv.DictReader(source):
        if row["pair"] == "0":
            answers.setdefault((row["case"], int(row["blocks"])), []).append(int(row["answer"]))

out = docs / "chunk-traces.csv"
if "--resume" not in sys.argv or not out.exists():
    out.write_text("case,blocks,group,trial,order,step,ns,answer\n")
with out.open() as source:
    done = {(r["case"], int(r["blocks"]), int(r["trial"]), int(r["group"]))
            for r in csv.DictReader(source) if r["step"] == "16"}

rng = random.Random(99)
for case in ("hash", "spell"):
    for n in (65536, 1048576):
        groups = [2**i for i in range(11)] if n == 65536 else [1, 4, 16, 64, 256, 1024, 4096]
        groups.append(0)  # Fresh
        for trial in range(6 if n == 65536 else 3):
            rng.shuffle(groups)
            for order, group in enumerate(groups):
                if (case, n, trial, group) in done:
                    continue
                cmd = [sys.argv[1], case, str(n), "graph" if group else "fresh", str(group or 1)]
                raw = subprocess.check_output(cmd, text=True)
                rows = [tuple(map(int, line.split(","))) for line in raw.splitlines()]
                if [a for t, a in rows] != answers[case, n]:
                    raise ValueError((case, n, group, trial))
                with out.open("a") as f:
                    writer = csv.writer(f, lineterminator="\n")
                    for step, (ns, answer) in enumerate(rows):
                        writer.writerow([case, n, group, trial, order, step, ns, answer])
