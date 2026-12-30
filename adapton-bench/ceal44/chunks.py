"""Generate the two chunk variants in a disposable CEAL checkout."""
from pathlib import Path
import sys
here = Path(__file__).resolve().parent
base = Path('../src/apps/common')
filt = sys.argv[1] == 'filter'
def patch(file, a, b, n=1):
    p = Path(file)
    s = p.read_text()
    assert s.count(a) == n, a
    p.write_text(s.replace(a,b))
patch('mrope.c','long_abs(data_rand() % 1000)','data_rand()')
patch('mrope_input.c','mrope_insert_ib(&mrope_input, 0, 99999l);','''if (new_leaf()) {
    mrope_insert_ib(&mrope_input, 0, push_chunk(0));
  } else {
    mrope_t m = mrope_sub_ib_node(mrope_input, 0);
    m->node_u.leaf_s.d = push_chunk(mrope_data(m));
  }''')
patch('wrap.c','#include "bench.c"','''extern long width(long), select_chunk(long), sum_chunk(long);
extern long new_leaf(void), push_chunk(long);
extern void emit_chunk(long);
#include "bench.c"''')
if filt:
    patch('mrope.c','info_t  len;', 'info_t  len; info_t elements;')
    patch('mrope.c','/* O(1) singleton','''long elements(mrope_t m) {
  if (mrope_node(m)==EMPTY) return 0;
  if (mrope_node(m)==LEAF) return width(mrope_data(m));
  return m->node_u.cat_s.elements;
}
/* O(1) singleton''')
    patch('mrope.c','m->node_u.cat_s.len =','m->node_u.cat_s.elements = elements(l)+elements(r); m->node_u.cat_s.len =',2)
    p = Path('mrope_filter.h')
    p.write_text((base/p).read_text())
    patch(p,'''if (cmp(c, mrope_data(m), p))
      *d = mrope_singleton(mrope_data(m));''','''long h = select_chunk(mrope_data(m));
    if (h) *d = mrope_singleton(h);''')
    patch('bench.c','return mrope_length(mrope_output_core);','return elements(mrope_output_core);')
    patch('bench.c','emit(mrope_data(m))','emit_chunk(mrope_data(m))')
else:
    p = Path('mrope_reduce.h')
    p.write_text((base/p).read_text())
    patch(p,'*d = mrope_data(m);','*d = sum_chunk(mrope_data(m));')
Path('host.c').write_text((here/'filter_host.c').read_text())
patch('host.c','long __wrap_random_long(void) { return input[pos++]; }',(here/'chunks.c').read_text())
patch('host.c','if (argc != 3 && argc != 4) return 1;', '''if (argc != 5 && argc != 6) return 1;
    k = atol(argv[3]);
    long edits = atol(argv[4]);
    if (atol(argv[1]) < 1 || edits < 0 || edits > 32768) return 1;''')
patch('host.c','[129]', '[32769]',2)
patch('host.c','<= 16','<= edits',2)
patch('host.c','argc == 4','argc == 6',2)
patch('host.c','cealtesthook_input_generate(n);','long leaves = prepare(n); cealtesthook_input_generate(leaves);')
patch('host.c','pos != n','pos != leaves')
patch('host.c','free(input);','''fprintf(stderr, "leaves=%ld cuts=%ld copies=%ld\\n", leaves, cuts, copies);
    free(input);''')
if not filt:
    patch('host.c','extern void check_all(void);','static void check_all(void) {}')
    patch('host.c','argc == 6','0',2)
    patch('host.c','sum += input[j] > 20','sum += input[j]')
    patch('host.c','sum + i','sum + i*99999')
