"""Run from the repository root with the release binary as argument."""
import csv
import subprocess
import sys

with open("docs/anderson/samples.csv", "w") as output:
    writer = csv.writer(output, lineterminator="\n")
    writer.writerow(["case", "blocks", "pair", "step", "fresh_ns", "graph_ns", "answer"])
    for case in ("hash", "spell"):
        for exponent in range(4, 21):
            n = 2**exponent
            for pair in range(6):
                runs = {}
                modes = ["fresh", "graph"]
                for mode in modes if pair % 2 == 0 else reversed(modes):
                    raw = subprocess.check_output([sys.argv[1], case, str(n), mode], text=True)
                    runs[mode] = [tuple(map(int, line.split(","))) for line in raw.splitlines()]
                if any(len(run) != (17 if n > 4096 else 129) for run in runs.values()):
                    raise ValueError("incomplete trace")
                for step, ((f, a), (g, b)) in enumerate(zip(runs["fresh"], runs["graph"])):
                    if a != b or (case == "spell" and a != step // 4 % 2):
                        raise ValueError((case, n, pair, step, a, b))
                    writer.writerow([case, n, pair, step, f, g, a])
