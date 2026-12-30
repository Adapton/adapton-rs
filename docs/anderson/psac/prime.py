"""Run in psac/ with native Rust and PSAC driver paths, in that order."""
import csv
import os
import subprocess
import sys

sys.path.insert(0, '../blocks')
import standing
import touch

os.environ['PARLAY_NUM_THREADS']='1'
with open('prime.csv','w') as f:
    writer=csv.writer(f,lineterminator='\n')
    writer.writerow('case,trial,system,condition,step,ns,answer,gc,pre,setup,build,read'.split(','))
    for case in ('list','filter','d1','d128','d256'):
        k=int(case=='filter')
        if not case.startswith('d'):
            data,edits,expected=standing.trace(1<<20,k,'single',1)
        for i in range(5):
            if case.startswith('d'):
                data=touch.DATA
                edits,expected=touch.trace(int(case[1:]),i,False)
            size=len(edits)//32
            args=[str(x) for pair in edits for x in pair]
            for system,exe in [('region',sys.argv[1]),('psac',sys.argv[2])][::(-1)**i]:
                pair=['cold','tiny'][::(-1)**i]
                modes=['fresh',*pair] if i%2 else [*pair,'fresh']
                if system=='psac':
                    modes.append('pool')
                for mode in modes:
                    cmd=[exe,'--batch','prime-'+mode,str(k),'1024',str(size),*args]
                    rows=[list(map(int,line.split(b','))) for line in subprocess.check_output(cmd,input=data).splitlines()]
                    if [r[1] for r in rows]!=expected:
                        raise ValueError((case,i,system,mode))
                    for step,row in enumerate(rows):
                        writer.writerow([case,i,system,mode,step,*row])
