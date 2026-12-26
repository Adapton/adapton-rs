"""Native Report 036. Run from the repo root after generating inputs."""
import gzip
import json
from pathlib import Path
from statistics import median
import subprocess
import sys

binary = Path(sys.argv[1]).resolve()
folder = Path(sys.argv[2])
cases = sys.argv[3:] or ["single", "scope", "scope100", "reach"]
engines = ["peer", "standing"]
seeds = [17, 42, 73]
periods = [9, 33]
trials = 10
reference = json.loads(Path(__file__).with_name("checksums.json").read_text())


def sample(engine, mode):
    cmd = [binary, folder/f"{case}-{seed}.txt", str(width), str(period), engine, mode]
    lines = subprocess.check_output(cmd, text=True).splitlines()
    checksum = int(lines[0])
    if mode == "check":
        return checksum
    assert checksum == checks[seed, period]
    t = json.loads(lines[1])
    assert len(t) == 3201 and t[0] > 0 and t == sorted(t)
    raw.write(json.dumps([case, seed, period, trial, engine, checksum, t]) + "\n")
    return t[-1], t[-1] - t[1152]


with gzip.open("sessions.jsonl.gz", "wt", compresslevel=1) as raw:
    for case in cases:
        width = 1 if case == "single" else 8
        checks = {}
        samples = {}
        for seed in seeds:
            for period in periods:
                peer, standing = [sample(e, "check") for e in engines]
                assert peer == standing == reference[f"{case}-{seed}-{period}"]
                checks[seed, period] = peer
            print("verified", case, seed, peer, flush=True)
        for trial in range(trials):
            for i, seed in enumerate(seeds):
                for period in periods[::(-1)**trial]:
                    for engine in engines[::(-1)**(trial+i)]:
                        samples.setdefault((seed, period, engine), []).append(sample(engine, "time"))
        for period in periods:
            for k, metric in enumerate(["full", "late"]):
                values = [[median(t[k] for t in samples[s, period, e]) for s in seeds]
                          for e in engines]
                ratios = [b/a for a, b in zip(*values)]
                print(case, period, metric, "peer/standing ms",
                      *(round(median(v)/1e6, 3) for v in values),
                      "overhead pct", round(100*(median(values[1])/median(values[0])-1), 2),
                      "seed ratios", *(round(r, 4) for r in ratios), flush=True)
