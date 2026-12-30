"""Paired timings plus independent answer checks. Run from adapton-rs."""
import json, os
from pathlib import Path
import subprocess
import sys

dest = Path(sys.argv[1])
dest.mkdir()
seed = 12345
clients = ['fresh','c10','m10','k10']
for n in [1000000, 500000, 250000, 100000]:
  for task, edits in [('filter', 512), ('sum', 2048)]:
    for trial in range(3):
        symbol = 100 + trial
        os.environ['SYMBOL44'] = str(symbol)
        offset = trial % len(clients)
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
            data = dict(symbol=symbol, n=n, task=task, seed=seed, client=client, edits=edits,
                        ns=[r[1] for r in rows], initial=rows[0][2], info=info)
            print(n, task, edits, symbol, client, sum(data['ns'])/1e6, flush=True)
            (dest / f'{n}-{task}-{edits}-{symbol}-{client}.json').write_text(json.dumps(data)+'\n')
