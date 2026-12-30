"""Run in ceal/filter44 after filter.sh. Count entries in generated C separately."""
import os, re, subprocess, sys
from pathlib import Path
src=Path("out.c").read_text()
for name,pattern in [('balance',r'unsigned long \*mrope_cbal_bu__\d+__\d+'),('filter',r'void mrope_nbfilter__\d+')]:
    src,n=re.subn(r'(?m)^('+pattern+r'\([^;{}]*?\)\s*\{)',r'\1 ++count_'+name+';',src)
    assert n==1
Path('entries.c').write_text('long count_balance, count_filter;\n'+src)
host=Path('host.c').read_text().replace('extern long answer','extern long count_balance, count_filter;\nextern long answer')
host=re.sub(r'(ns\[.*?\] = now\(\) - t;)',r'\1 puts_counts();',host)
host=host.replace('int cealtestperf_main','''static void puts_counts(void){
    printf("%ld,%ld\\n",count_filter,count_balance);
    count_filter=count_balance=0;
}
int cealtestperf_main''').replace('printf("%d,%ld,%ld','fprintf(stderr,"%d,%ld,%ld')
Path('check.c').write_text(host)
extra = ' ../boundary.a -ldl -lpthread' if len(sys.argv) > 1 else ''
subprocess.run(('gcc -O2 -std=gnu99 -w entries.c check.c -Wl,--wrap=random_long ../bin/lib/libceal.a -lm -o entries'+extra).split(),check=True)
subprocess.run(['./entries',os.getenv("N44","10000"),'12345', *sys.argv[1:]],check=True)
