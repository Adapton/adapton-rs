"""Paired runs, including graph construction, repair and topology changes."""
import json
import os
from pathlib import Path
import subprocess
import sys

dest = Path(sys.argv[1])
dest.mkdir(exist_ok=True)
seed = 12345
for n in [100000, 250000, 500000, 1000000]:
    for task, edits in [('filter', 512), ('sum', 2048)]:
        for prefix in [100, 102, 106]:
            os.environ['SYMBOL44'] = str(prefix)
            path = dest / f'{n}-{task}-{prefix}.json'
            if path.exists():
                continue
            record = dict(n=n, seed=seed, prefix=prefix, task=task, edits=edits, pairs=[])
            def run(client, mode, action):
                cmd = ['target/release/filter44', n, edits, seed, client, action, task, mode]
                p = subprocess.run(list(map(str,cmd)),capture_output=True,text=True,check=True)
                rows = [list(map(int, line.split(','))) for line in p.stdout.splitlines()]
                assert [r[0] for r in rows] == list(range(edits+1))
                if 'initial' not in record:
                    record['initial'] = rows[0][2]
                assert all(r[2]==record['initial']+i*(1 if task=='filter' else 99999)
                           for i,r in enumerate(rows))
                if mode=='region':
                    indices = json.loads(p.stderr)
                    assert indices==record.setdefault('cuts',{}).setdefault(str(k),indices)
                return [r[1] for r in rows]
            record['fresh'] = run('fresh','direct','timing')
            run('fresh','direct','verify')
            for k in ([10,7,4] if n==100000 else [10]):
                for tree in ['m','k']:
                    client=tree+str(k)
                    pair=dict(client=client,runs=[])
                    order=['demanded','region']
                    if (prefix//2+k+int(tree=='m'))%2:
                        order.reverse()
                    for _ in range(2):
                        pair['runs'].append({mode:run(client,mode,'timing') for mode in order})
                        order.reverse()
                    for mode in order:
                        run(client,mode,'verify')
                    record['pairs'].append(pair)
                    print(n,task,prefix,client,len(record['cuts'][str(k)]),flush=True)
            path.write_text(json.dumps(record,separators=(',',':'))+'\n')
