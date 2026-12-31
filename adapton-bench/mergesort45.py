"""Check a small matrix, or run the three-width sweep with --sweep."""
import argparse
import json
from pathlib import Path
import subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--sweep', action='store_true')
parser.add_argument('--binary', type=Path, default=Path('target/release/mergesort45'))
args = parser.parse_args()
clients = ['fresh', 'adapton', 'rope']
for n in ([10000, 50000, 100000, 500000, 1000000] if args.sweep else [10000]):
    for demand in ['first', '10', '25', '50', '100']:
        base = 10 if demand == 'first' else 9
        for seed in range(12345, 12348 if args.sweep else 12346):
            for offset in range(3):
                k = base + (seed + offset) % 3 - 1
                lengths = None
                timings = []
                for rotation in range(-1, 3 if args.sweep else 0):
                    start = (rotation + seed + k) % 3
                    for client in clients[start:] + clients[:start]:
                        mode = 'check' if rotation < 0 else 'time'
                        cmd = [args.binary, str(seed), demand, client, mode, str(n), str(k)]
                        trace = subprocess.run(cmd, stdout=subprocess.PIPE,
                                               stderr=subprocess.PIPE, check=True)
                        if rotation < 0:
                            sizes = list(map(int, trace.stderr.splitlines()))
                            if len(sizes) != 130 or lengths not in (None, sizes):
                                raise ValueError(f'Inconsistent lengths for {cmd}')
                            lengths = sizes
                        else:
                            times = json.loads(trace.stdout)
                            if len(times) != 129 or times != sorted(times):
                                raise ValueError(f'Bad timestamps for {cmd}')
                            timings.append([rotation, client, times])
                print(json.dumps([n, demand, seed, timings, k, lengths]), flush=True)
