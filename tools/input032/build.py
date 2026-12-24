"""Produce uninstrumented and allocation-counting binaries in a private copy."""
from pathlib import Path
import os, subprocess, shutil, sys, tempfile
here = Path(__file__).resolve().parent
out = Path(sys.argv[1]).resolve()
out.mkdir(exist_ok=True,parents=True)
with tempfile.TemporaryDirectory() as t:
    tree = Path(t)
    root = Path(sys.argv[2]).resolve()
    shutil.copytree(root,tree,dirs_exist_ok=True,ignore=shutil.ignore_patterns('target','.git'))
    cwd = tree/'tools/report030'
    d = cwd/'src/bin/demand'
    def cargo(*args):
        subprocess.run(['cargo',*args,'--locked','--release','--bin','demand'],cwd=cwd,check=True,
                       env=dict(os.environ,CARGO_TARGET_DIR=str(tree/'target')))
    def build(name):
        cargo('build')
        shutil.copy(tree/'target/release/demand',out/name)
    cargo('test')
    build('demand')
    p = d/'main.rs'
    text = p.read_text()
    start, end = 'let start=Instant::now();', 'println!("{times:?}");'
    assert text.count(start) == text.count(end) == 1
    text = text.replace(start,'let mark=BYTES.load(Relaxed); '+start)
    text = text.replace(end,'println!("ALLOC {}",BYTES.load(Relaxed)-mark); '+end)
    p.write_text(text+'\n'+(here/'allocator.rs').read_text())
    build('count')
