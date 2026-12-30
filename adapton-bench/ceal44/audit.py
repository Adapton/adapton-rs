"""Compile separate counters without changing the timed binary. Run in adapton-rs."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

driver = Path('adapton-bench/src/bin/filter44.rs')
source = driver.read_text().replace('#[path = "filter44/', '#[path = "' + str(driver.parent.resolve()) + '/filter44/')
point = 'rows.push((i, ns, value, st.misses + st.reevaluations, st.edge_signals));'
assert source.count(point) == 1
source = source.replace(point, '''if counts {
    println!("{i},{value},{},{},{},{},{},{}", st.forces, st.misses,
             st.reevaluations, st.edge_signals, st.reuses, st.repair_checks);
    continue;
}
''' + point)
deps = Path('target/release/deps')
lib = max(deps.glob('libadapton_rs-*.rlib'), key=lambda p: p.stat().st_mtime)
with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp) / 'audit.rs'
    src.write_text(source)
    exe = Path(tmp) / 'audit'
    subprocess.run(['rustc','--edition=2021','-O','-L',str(deps),'--extern',
                    'adapton_rs='+str(lib), str(src), '-o',str(exe)],check=True)
    for task, edits in [('filter',512),('sum',2048)]:
        for prefix in [100,101,102]:
            os.environ['SYMBOL44'] = str(prefix)
            for client in ['m4','k4','m7','k7','m10','k10']:
                runs = {}
                for mode in ['demanded','standing']:
                    cmd = [str(exe),'100000',str(edits),'12345',client,'counts',task,mode]
                    lines = subprocess.check_output(cmd,text=True).splitlines()
                    runs[mode] = [list(map(int,line.split(','))) for line in lines]
                    assert len(lines)==edits+1
                d,s = runs['demanded'],runs['standing']
                delta = [[b-a for a,b in zip(l,r)] for l,r in zip(d,s)]
                print(json.dumps(dict(task=task,prefix=prefix,client=client,
                    demandTotals=list(map(sum,zip(*d))),standingTotals=list(map(sum,zip(*s))),
                    minDelta=list(map(min,zip(*delta))),maxDelta=list(map(max,zip(*delta))))),flush=True)
