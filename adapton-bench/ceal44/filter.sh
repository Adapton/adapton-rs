set -e
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p filter44
cd filter44
cp "$here/filter_host.c" host.c
base=../src/apps/common
sed '/^#include </d;s/return \&split;/mrope_pair_t* p = alloc(mrope_pair_t); *p=split; return p;/' $base/mrope.c >mrope.c
sed '/^#include </d' $base/mrope_input.c >mrope_input.c
sed '/^#include </d; /#include "random.h"/d' $base/scalar.c >scalar.c
cp ../src/apps/mrope_filter/mrope_filter.c bench.c
sed '/^#include </d; /static int check_mropes_rec/,$d' $base/mrope_output.c >mrope_output.c
echo "#endif" >>mrope_output.c
cat >>bench.c <<'END'
long answer(void){return mrope_length(mrope_output_core);}
extern void emit(long);
void visit(mrope_t m){
  if(mrope_node(m)==LEAF) emit(mrope_data(m));
  else if(mrope_node(m)==CAT){visit(mrope_left(m)); visit(mrope_right(m));}
}
void check_all(void){visit(mrope_output_core);}
END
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
