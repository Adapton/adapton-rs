"""Replay two built demand clients. Each trace runs in a fresh process."""
import json
import os
from pathlib import Path
from subprocess import check_output
import sys

base, trial = map(Path, sys.argv[1:3])
rust = (Path(__file__).parent/'allocator.rs').exists()
for fraction in sys.argv[3:] or (['first', '10'] if rust else ['first', '10', '100']):
    label = 'spans' if rust else ('hoist' if fraction == '100' else 'overlay')
    for seed in range(12345, 12348):
        for rep in range(-2, 20 if rust else 6):
            for variant, folder in [('base', base), (label, trial)][::1 if (seed+rep)%2 else -1]:
                binary = 'count' if rust and rep == -1 else 'demand'
                args = [folder/binary, str(seed), fraction, 'adapton', 'check' if rep == -2 else 'time']
                result = check_output(args, env=dict(os.environ, SPACE032=str(int(rep == -1))), text=True)
                if rep == -2:
                    continue
                if rep == -1:
                    data = int(result.split('ALLOC ' if rust else 'SPACE ')[1].split()[0])
                else:
                    data = json.loads(result) if rust else list(map(int, result.split()))
                    assert len(data) == 129 and sorted(data) == data
                print(json.dumps(['Rust' if rust else 'OCaml', fraction, seed, rep, variant, data]), flush=True)
