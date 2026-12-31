#!/usr/bin/env python3
"""Report 45 width experiment. Write raw rows to stdout, crossover summaries to stderr."""
import argparse
import json
from pathlib import Path
from statistics import median
import subprocess
import sys

PORT = "rust"
CLIENTS = ["fresh", "adapton"] + (["rope"] if PORT == "rust" else [])
SIZES = [10000, 50000, 100000, 500000, 1000000]
DEMANDS = ["first", "10", "25", "50", "100"]


def curve(traces):
    return [median(column) for column in zip(*traces, strict=True)]


def results(rows):
    lines = {client: curve([curve([trace for _, name, trace in row[3] if name == client])
                            for row in rows]) for client in CLIENTS}
    for client in CLIENTS[1:]:
        wins = [r < f for r, f in zip(lines[client], lines["fresh"], strict=True)]
        first = next((i for i, win in enumerate(wins) if win), None)
        last_loss = max((i for i, win in enumerate(wins) if not win), default=-1)
        yield dict(port=PORT, size=rows[0][0], demand=rows[0][1], k=rows[0][4],
                   client=client, first=first, sustained=last_loss+1 if wins[-1] else None,
                   speedup=lines["fresh"][-1]/lines[client][-1])


def sample(binary, n, demand, seed, k, timed):
    lengths, timings = None, []
    for rotation in range(-1, 3 if timed else 0):
        start = (rotation + seed + k) % len(CLIENTS)
        for client in CLIENTS[start:] + CLIENTS[:start]:
            mode = "check" if rotation < 0 else "time"
            cmd = [binary, str(seed), demand, client, mode, str(n), str(k)]
            process = subprocess.run(cmd, capture_output=True, text=True)
            if process.returncode:
                raise RuntimeError(f"{cmd} failed: {process.stderr[-500:]}")
            if rotation < 0:
                sizes = list(map(int, process.stderr.splitlines()))
                if len(sizes) != 130 or lengths not in (None, sizes):
                    raise ValueError(f"Inconsistent lengths for {cmd}")
                lengths = sizes
            else:
                times = (json.loads(process.stdout) if PORT == "rust"
                         else list(map(int, process.stdout.split())))
                if len(times) != 129 or times[0] <= 0 or times != sorted(times):
                    raise ValueError(f"Bad timestamps for {cmd}")
                timings.append([rotation, client, times])
    return [n, demand, seed, timings, k, lengths]


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--sweep", action="store_true", help="Time three seeds and rotations after checks")
    cli.add_argument("--size", type=int, choices=SIZES)
    cli.add_argument("--demand", choices=DEMANDS)
    cli.add_argument("--binary", type=Path)
    args = cli.parse_args()
    binary = args.binary or (Path("target/release/mergesort45") if PORT == "rust"
                             else Path(sys.argv[0]).absolute().with_name("adapton-bench-demand"))
    sizes = [args.size] if args.size else SIZES if args.sweep else SIZES[:1]
    for n in sizes:
        for demand in [args.demand] if args.demand else DEMANDS:
            base = 10 if demand == "first" else 9
            groups = {k: [] for k in range(base-1, base+2)}
            for seed in range(12345, 12348 if args.sweep else 12346):
                for offset in range(3):
                    k = base + (seed + offset) % 3 - 1
                    row = sample(binary, n, demand, seed, k, args.sweep)
                    groups[k].append(row)
                    print(json.dumps(row, separators=(",", ":")), flush=True)
            if args.sweep:
                for rows in groups.values():
                    for result in results(rows):
                        print(json.dumps(result), file=sys.stderr, flush=True)


if __name__ == "__main__":
    main()
