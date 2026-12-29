"""Generate CHUNKS.md from per-observation measurements."""
import csv
from collections import defaultdict
from itertools import accumulate
from statistics import median

data = defaultdict(list)
with open("chunk-traces.csv") as source:
    for r in csv.DictReader(source):
        key = r["case"], int(r["blocks"]), int(r["group"]), int(r["trial"])
        assert len(data[key]) == int(r["step"])
        data[key].append(int(r["ns"]))

print("""# Chunk sizes

Two objectives matter. **Total** is median elapsed time for startup and 16 edits. **Cross-over** is the first edit from which median cumulative time stays below Fresh through edit 16. A zero means a lead from startup. Bold marks every tied minimum at full precision. The two objectives can favor different layouts.

Each randomized trial includes one Fresh replay (group 0) shared by all layouts. The number of inputs and logical positions edited stay fixed. Every answer is checked against the size sweep. Each changed chunk is copied and reevaluated in full. Per-edit time is the median of trial means excluding startup. All timing columns use medians, so the total need not equal the sum of the displayed components.

There are six trials at 65,536 units and three at 1,048,576. Small differences are sensitive to system load. See [individual timings and execution order](chunk-traces.csv). Group size counts original 256-byte blocks or individual words.
""")
for case, title, unit in [("hash", "String fingerprint", "Bytes"), ("spell", "Spellcheck", "Words")]:
    for n in (65536, 1048576):
        trials = 6 if n == 65536 else 3
        rows = {}
        groups = sorted({g for c, size, g, t in data if (c, size) == (case, n)})
        assert len(groups) == (12 if n == 65536 else 8)
        count = f"{n // 4096:,} MiB" if case == "hash" else f"{n:,} words"
        print(f"## {title} · {count}\n")
        for group in groups:
            samples = [data[case,n,group,t] for t in range(trials)]
            assert all(len(run) == 17 for run in samples)
            cumulative = list(map(median, zip(*(accumulate(run) for run in samples))))
            if not group:
                fresh = cumulative
                print(f"Fresh took {fresh[-1]/1e6:,.2f} ms through edit 16.\n")
                continue
            held = 1 + max((i for i in range(17) if cumulative[i] >= fresh[i]), default=-1)
            rows[group * (256 if case == "hash" else 1)] = (
                cumulative[0]/1e6, median(sum(s[1:]) for s in samples)/16000, cumulative[-1]/1e6, held)
        total = min(row[2] for row in rows.values())
        first = min(row[3] for row in rows.values())
        print(f"| {unit} per chunk | Startup (ms) | Per edit (µs) | Total (ms) | Cross-over |")
        print("|---:|---:|---:|---:|---:|")
        for width,(start,edit,cost,held) in rows.items():
            label = f"{cost:,.2f}"
            if cost == total:
                label = f"**{label}**"
            cross = str(held) if held <= 16 else "Unreached"
            if held == first and held <= 16:
                cross = f"**{cross}**"
            print(f"| {width:,} | {start:,.2f} | {edit:,.2f} | {label} | {cross} |")
        if case != "spell" or n != 1048576:
            print()
