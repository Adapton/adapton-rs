"""Check and partition paired sessions. Write summary and raw JSON in cwd."""
import json
from pathlib import Path
import sys

trials = [json.loads(f.read_text()) for f in sorted(Path(sys.argv[1]).glob('*.json'))]
expected = {(n,t,p) for n in [100000,250000,500000,1000000]
            for t in ['filter','sum'] for p in [100,102,106]}
summary = []
for trial in trials:
    n,task,prefix = (trial[x] for x in ['n','task','prefix'])
    expected.remove((n,task,prefix))
    edits = trial['edits']
    assert trial['seed'] == 12345 and edits == (512 if task=='filter' else 2048)
    clients = {t+str(k) for t in 'mk' for k in ([4,7,10] if n==100000 else [10])}
    for pair in trial['pairs']:
        client = pair['client']
        clients.remove(client)
        cuts = trial['cuts'][client[1:]]
        assert cuts == sorted(set(cuts)) and all(0 < i <= edits for i in cuts)
        row = dict(n=n, task=task, prefix=prefix, edits=edits, client=client, cuts=len(cuts))
        runs = pair['runs']
        assert len(runs)==2 and list(runs[0]) == list(reversed(runs[1]))
        for mode in ['fresh','demanded','region']:
            samples = [trial['fresh']] if mode=='fresh' else [r[mode] for r in runs]
            parts = []
            for ns in samples:
                assert len(ns)==edits+1 and min(ns)>=0
                new = sum(ns[i] for i in cuts)
                parts.append((ns[0],sum(ns[1:])-new,new))
            row[mode] = [sum(column)/len(column) for column in zip(*parts)]
        summary.append(row)
    assert not clients
assert not expected
for name,data in [('region',summary),('region-runs',trials)]:
    Path(name+'.json').write_text(json.dumps(data,separators=(',',':'))+'\n')
