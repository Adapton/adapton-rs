"""Export the exact inputs from the pinned Report 036 OCaml generators."""
from pathlib import Path
from subprocess import run
import os
import shutil
import sys

ml = Path(sys.argv[1]).resolve()
out = Path(sys.argv[2]).resolve()
out.mkdir(exist_ok=True)
for module in ('siphash','symbol'):
    shutil.copy(ml/'src'/(module+'.ml'), out)
for source in ('single','scope'):
    text = (ml/'tools/report030/polished'/(source+'.ml')).read_text()
    code = text.split('let check read')[0].replace('open Adapton','')
    if source == 'scope':
        code += text[text.index('(* Optional edit selection'):text.index('(* Adapter for Report 026')]
    encode = '(key,op) = key*3+op' if source=='scope' else 'x = x'
    code += f"""
let encode {encode}
let emit a = Array.iter (Printf.printf "%d ") a; print_newline()
let () = emit (Array.map encode program); emit starts; emit edits
"""
    (out/(source+'.ml')).write_text(code)
    run(['ocamlopt','siphash.ml','symbol.ml',source+'.ml','-o',source],cwd=out,check=True)
for case,size,width,address in [('single',50000,1,47412),('scope',50000,8,30205),
                                ('scope100',100000,8,28678),('reach',100000,8,50028)]:
    for seed in (17,42,73):
        path=out/f'{case}-{seed}.txt'
        exe=out/('single' if width==1 else 'scope')
        with path.open('w') as f:
            run([exe,'time',str(size),'9',str(seed),'peer',str(width)],
                env=dict(os.environ,SCOPE_EDITS=case),check=True,stdout=f)
        slots,starts,edits=[list(map(int,l.split())) for l in path.read_text().splitlines()]
        assert len(slots)==size and len(starts)==(97 if size==50000 else 201)
        assert len(edits)==64 and all(slots[i]%3 for i in edits)
        if seed==42: assert edits[0]==address,(case,edits[0])
        print(case,seed,edits[:2])
