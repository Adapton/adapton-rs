"""Run sequentially on the selected CPU. Keep one record per matched trial."""
import json, os, subprocess, sys, time
from pathlib import Path

dest = Path(sys.argv[1])
dest.mkdir(exist_ok=True)
assert os.sched_getaffinity(0) == {2}

def run(client, action):
    mem = int(Path('/proc/meminfo').read_text().split('MemAvailable:')[1].split()[0])
    assert mem > 5 * 1024**2
    assert Path('/sys/class/power_supply/AC/online').read_text().strip() == '1'
    cmd = ['target/release/sort45', n, 64, seed, 6, policy, demand, client, action]
    output = subprocess.check_output(list(map(str, cmd)), text=True, timeout=60)
    rows = [list(map(int, s.split(','))) for s in output.splitlines()]
    assert [r[0] for r in rows] == list(range(65))
    return rows

for n in [4096, 16384]:
    for policy in ['min', 'middle', 'max', 'random']:
        for demand in ['first', 'prefix', 'full']:
            for seed in range(12345, 12348):
                path = dest / f'{n}-{policy}-{demand}-{seed}.json'
                if path.exists():
                    raise FileExistsError(path)
                clients = ['fresh','set','rope','level','rope-group','level-group']
                if demand == 'full':
                    clients += ['rope-region','level-region']
                j = 2 * (seed-12345)
                clients = clients[j:] + clients[:j]
                record = dict(n=n, policy=policy, demand=demand, seed=seed, k=6,
                              order=clients, elapsed={}, counts={})
                for order in [clients, clients[::-1]]:
                    for c in order:
                        rows = run(c, 'time')
                        token = [[r[2], r[5], r[8]] for r in rows]
                        assert token == record.setdefault('output',token)
                        record['elapsed'].setdefault(c,[]).append([r[1] for r in rows])
                for c in clients:
                    rows = run(c, 'verify')
                    assert [[r[2],r[5],r[8]] for r in rows] == record['output']
                    trace = [r[3:6] for r in rows]
                    assert trace == record.setdefault('trace',trace)
                    if c in ('rope','level','rope-group','level-group'):
                        record['counts'][c] = [r[6:8] for r in rows]
                path.write_text(json.dumps(record,separators=(',',':'))+'\n')
                print(time.time(),path.name,flush=True)
