"""Replay shared inputs against upstream static contraction and both engines."""
import csv
import os
from pathlib import Path
import random
import subprocess
import sys

from splice import history

HERE = Path(__file__).parent


def measure(out, commands, script, expected, meta, rng):
    fields = list(meta) + ['trial', 'port', 'mode', 'run', 'step', 'answer', 'ns']
    writer = csv.DictWriter(out, fieldnames=fields, lineterminator='\n')
    if out.tell() == 0:
        writer.writeheader()
    for trial in range(5):
        rng.shuffle(commands)
        for port, mode, cmd in commands:
            result = subprocess.check_output(cmd, input=script, text=True, timeout=180)
            for i, (line, want) in enumerate(zip(result.splitlines(), expected, strict=True)):
                *got, ns = map(int, line.split())
                if got != want or ns <= 0:
                    raise ValueError((meta, trial, port, mode, i, got[:8], want[:8]))
                writer.writerow(dict(meta, trial=trial, port=port, mode=mode,
                    run=i//33, step=i%33, answer=sum(got), ns=ns))


def lists(rust, cpp):
    for ranges in (False, True):
        rng = random.Random(4042 if ranges else 4041)
        jobs = ([(1048576, q) for q in (1,16,64,256,1024)] if ranges else
                [(n,0) for n in (16384,65536,262144,1048576)])
        with (HERE / ('seq-ranges.csv' if ranges else 'seq-splice.csv')).open('w') as out:
            for n, q in jobs:
                for width in (1024,4096):
                    script, answers = history(n//width, width, q)
                    extra = ['--ranges'] if ranges else []
                    commands = [('cpp', m, [cpp, m, *extra]) for m in ('seq','psac')]
                    commands.append(('rs','dd',[rust,'dd',*extra]))
                    meta = dict(queries=q or 1, bytes=n, width=width)
                    measure(out, commands, script, answers, meta, rng)
                    print(meta, flush=True)


if __name__ == '__main__':
    os.environ['PARLAY_NUM_THREADS'] = '1'
    if sys.argv[1] != "--tree":
        lists(*sys.argv[1:])
    else:
        from rake import history as forest
        rust, cpp = sys.argv[2:]
        rng = random.Random(4043)
        with (HERE / "seq-rake.csv").open("w") as out:
            for n in (4096,16384,65536):
                for shape in ("comb","binary"):
                    for q in (8,256):
                        script, answers = forest(n,shape,q)
                        jobs = [("cpp", m, [cpp,m,"matched"]) for m in ("seq","psac")]
                        jobs.append(("rs","dd",[rust,"dd"]))
                        meta = dict(vertices=n,shape=shape,queries=q)
                        measure(out,jobs,script,answers,meta,rng)
                        print(meta,flush=True)
