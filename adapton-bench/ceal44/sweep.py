"""Paired timings plus independent answer checks. Run from adapton-rs."""
import json
from pathlib import Path
import subprocess
import sys

dest = Path(sys.argv[1])
dest.mkdir()
n = 100000
clients = ['fresh', 'c4', 'm4', 'k4', 'c7', 'm7', 'k7', 'c10', 'm10', 'k10']
for task, edits in [('filter', 512), ('sum', 2048)]:
    for trial, seed in enumerate(range(12345, 12348)):
        offset = trial * 3
        for client in clients[offset:] + clients[:offset]:
            def run(verify):
                if client.startswith('c'):
                    cmd = [f'../ceal/chunks-{task}/run', n, seed, client[1:], edits]
                    if verify:
                        cmd.append('verify')
                else:
                    cmd = ['target/release/filter44', n, edits, seed, client,
                           'verify' if verify else 'timing', task]
                p = subprocess.run(list(map(str, cmd)), capture_output=True, text=True, check=True)
                rows = [list(map(int, s.split(','))) for s in p.stdout.splitlines()]
                assert [r[0] for r in rows] == list(range(edits+1))
                return rows, p.stderr.strip()
            rows, info = run(False)
            check, _ = run(True)
            assert [r[2] for r in rows] == [r[2] for r in check]
            data = dict(n=n, task=task, seed=seed, client=client, edits=edits,
                        ns=[r[1] for r in rows], initial=rows[0][2], info=info)
            print(task, seed, client, sum(data['ns'])/1e6, flush=True)
            (dest / f'{task}-{seed}-{client}.json').write_text(json.dumps(data)+'\n')
