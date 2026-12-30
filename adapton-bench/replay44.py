"""From workspace root after cargo build --locked --release -p adapton-bench --bin mrope44.
Pin this script and descendants with taskset if available. Redirect stdout to runs.json."""
import json, subprocess
samples=[]
for n in [10000,50000,100000]:
    for k,seed in enumerate([12345,12346,12347]):
        clients=['fresh','mrope','level']
        reference=None
        for mode in ['timing','counts']:
            for name in clients[k:]+clients[:k]:
                if name=='fresh' and mode=='counts':
                    continue
                cmd=['target/release/mrope44',str(n),'128',str(seed),name]
                rows=subprocess.check_output(cmd+(['counts'] if mode=='counts' else []),text=True)
                i,ns,v,b,e=zip(*(map(int,line.split(',')) for line in rows.splitlines()))
                assert list(i)==list(range(129))
                if reference is None:
                    reference=v
                assert reference==v
                samples.append(dict(n=n,seed=seed,client=name,initial_sum=v[0],
                              **(dict(ns=ns) if mode=='timing' else dict(bodies=b,signals=e))))
print(json.dumps(samples,separators=(',',':')))
