"""Vendor the Rust port's checked clients for a standalone benchmark source package."""
import argparse
from pathlib import Path

here = Path(__file__).resolve().parent
source = here.parent / 'tools/report030/src/bin'
out = here / 'src/bin'
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--check', action='store_true')
check = parser.parse_args().check


def sync(path, text):
    if check:
        if path.read_text() != text:
            raise SystemExit(f'Refresh {path.name} with python3 adapton-bench/sync_drivers.py')
    else:
        path.write_text(text)


for name in ('first.rs', 'rank.rs', 'packed.rs'):
    sync(out / 'mergesort45' / name, (source / 'demand' / name).read_text())

# Keep the generator, edit schedule, Fresh, both Adapton cases and the oracle.
# Fail on changed boundaries rather than silently retaining a peer adapter.
scope = (source / 'scope.rs').read_text()
start = scope.index('    if std::env::args().nth(5).unwrap()=="incremental"')
end = scope.index('    if t.inc {', start)
stop = scope.index('use salsa::Setter;', end)
native = (scope[:start] + scope[end:stop]).replace(' | "peer" | "incremental"', '')
if 'incremental' in native or 'salsa' in native or '"peer"' in native:
    raise SystemExit('Review the scope adapter boundaries')
sync(out / 'scope.rs', native)

experiments = here.parent / 'experiments/src'
sync(out / 'listtree.rs', (experiments / 'bin/listtree.rs').read_text())
sync(out / 'typecheck.rs', (experiments / 'bin/typecheck.rs').read_text().replace(
    '#[path = "../grid.rs"]', '#[path = "typecheck/grid.rs"]'))
(out / 'typecheck').mkdir(exist_ok=True)
sync(out / 'typecheck/grid.rs', (experiments / 'grid.rs').read_text())
