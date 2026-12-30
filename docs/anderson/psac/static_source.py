"""Extract the pinned PSAC++ static classes without the Google Benchmark harness."""
from pathlib import Path
import subprocess
import sys

REV = '2bb497ff29c227867228d4bedc7864af0fe06f52'


def source(path):
    return subprocess.check_output(['git','-C',sys.argv[1],'show',REV+':'+path], text=True)


def body(text, begin, end):
    i = text.index(begin)
    return text[i:text.index(end, i)]


def sequence():
    kernel = body(source('benchmarks/bench_listcontraction.cpp'),
                  'struct StaticNodeData {', '// Random number generator for tests')
    query = body(source('include/psac/examples/listcontraction.hpp'),
                 '  int query(int i, int j)', '  // --------')
    # Use the upstream range query on ordinary fields instead of Mod objects.
    for field in 'LRP':
        query = query.replace('get'+field+'(',field+'(')
    query = query.replace('].value', ']')
    return kernel + '\nstruct Seq : StaticListContraction {\n  using StaticListContraction::StaticListContraction;\n'+query+'};\n'


if __name__ == '__main__':
    Path(sys.argv[2], 'static_list.hpp').write_text(sequence())

def tree():
    kernel = body(source('benchmarks/bench_treecontraction.cpp'),
                  'template<int t>\nstruct alignas', '// Make a random rooted tree')
    old = 'alive[r+1][u] = contracts;'
    assert kernel.count(old) == 1
    kernel = kernel.replace(old, 'alive[r+1][u] = !contracts;')
    query = body(source('include/psac/examples/treecontraction.hpp'),
                 '  int find_rep(int u)', '  // Remove the given set')
    return kernel + '\nstruct Corrected : StaticTreeContraction<2> {\n  using StaticTreeContraction<2>::StaticTreeContraction;\n'+query.replace('->value.first','.first')+'};\n'


if __name__ == '__main__':
    Path(sys.argv[2], 'static_tree.hpp').write_text(tree())
