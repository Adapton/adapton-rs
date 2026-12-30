set -e
mkdir -p pilot
cd pilot
base=../src/apps/common
sed '/^#include </d;s/return \&split;/mrope_pair_t* p = alloc(mrope_pair_t); *p=split; return p;/' $base/mrope.c >mrope.c
sed '/^#include </d' $base/mrope_input.c >mrope_input.c
sed '/^#include </d; /#include "random.h"/d' $base/scalar.c >scalar.c
cp ../src/apps/mrope_reduce/mrope_reduce.c bench.c
echo "long answer(void){return output_core;}" >>bench.c
cat >wrap.c <<'END'
#include "../bin/lib/libceal.h"
extern FILE *stdout;
extern int fprintf(FILE*, const char*, ...);
extern void abort(void);
extern int rand(void);
extern int random_int(void);
extern long random_long(void);
#define assert(x) if(!(x))abort()
#include "bench.c"
END
gcc -E -P -I$base wrap.c >bench.i
../cil/obj/x86_LINUX/cilly.byte.exe --verbose --ceal-hobble --ceal-ignore-qual zwzr --ceal-ignore-qual owcr --ceal-ignore-qual awar --ceal-dest-qual ring --ceal-implicit-qual ring --out out.c bench.i
gcc -O2 -std=gnu99 -w out.c host.c -Wl,--wrap=random_long ../bin/lib/libceal.a -lm -o run
