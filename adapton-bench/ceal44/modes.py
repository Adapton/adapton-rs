"""Run from adapton-rs, pinned to one CPU. Output one file per matched trial."""
import json
import os
from pathlib import Path
import subprocess
import sys

dest = Path(sys.argv[1])
dest.mkdir()
seed = 12345
for n in [100000, 250000, 500000, 1000000]:
    for task, edits in [('filter', 512), ('sum', 2048)]:
        for prefix in [100, 101, 102]:
            os.environ['SYMBOL44'] = str(prefix)
            record = dict(n=n, seed=seed, prefix=prefix, task=task, edits=edits, pairs=[])

            def run(client, mode, action):
                cmd = ['target/release/filter44', n, edits, seed, client, action, task, mode]
                output = subprocess.check_output(list(map(str, cmd)), text=True)
                rows = [list(map(int, line.split(','))) for line in output.splitlines()]
                assert [r[0] for r in rows] == list(range(edits + 1))
                if 'initial' not in record:
                    record['initial'] = rows[0][2]
                assert all(r[2] == record['initial'] + i * (1 if task == 'filter' else 99999)
                           for i, r in enumerate(rows))
                if action == 'counts':
                    return [r[3:] for r in rows]
                return [r[1] for r in rows]

            record['fresh'] = run('fresh', 'direct', 'timing')
            run('fresh', 'direct', 'verify')
            for k in ([4, 7, 10] if n == 100000 else [10]):
                for tree in ['m', 'k']:
                    client = tree + str(k)
                    pair = dict(client=client, runs=[])
                    order = ['demanded', 'standing']
                    if (prefix + k + int(tree == 'm')) % 2:
                        order.reverse()
                    for _ in range(2):
                        pair['runs'].append({mode: run(client, mode, 'timing') for mode in order})
                        order.reverse()
                    for mode in order:
                        run(client, mode, 'verify')
                    if n == 100000:
                        pair['counts'] = {mode: run(client, mode, 'counts') for mode in order}
                    record['pairs'].append(pair)
            (dest / f'{n}-{task}-{prefix}.json').write_text(json.dumps(record)+'\n')
            print(n, task, prefix, flush=True)
