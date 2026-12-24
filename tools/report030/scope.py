"""Run in tools/report030 with the locked comparison dependencies."""
import itertools,subprocess,json
subprocess.run(['cargo','build','--release','--locked','--bin','scope'],check=True)
clients=['fresh','bespoke','general','peer','incremental']
for n,w in itertools.product([10000,50000],[1,8]):
    def run(mode,seed,c):
        return subprocess.check_output(['target/release/scope',str(w),str(n),'9',str(seed),c,mode])
    for seed,c in itertools.product([12345,12346,12347],clients):
        run('check',seed,c)
    for seed in [12345,12346,12347]:
        for i in range(len(clients)):
            for c in clients[i:]+clients[:i]:
                row=json.loads(run('time',seed,c))
                assert len(row)==129 and sorted(row)==row
                print('SCOPE',json.dumps(['rust',n,w,seed,i,c,row],separators=(',',':')),flush=True)
