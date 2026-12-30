"""Check the diagnostic trace and retain every nonzero recursive entry."""
import csv
import json
import sys
from pathlib import Path

predictions = Path(sys.argv[1])
directory = Path(sys.argv[2])
histories = []
for line in predictions.read_text().splitlines():
    prefix, short, total, positions = line.split(' ', 3)
    expected = json.loads(positions)
    assert len(expected) == int(total)
    assert sum(i <= 512 for i in expected) == int(short)
    with (directory / f'{prefix}.csv').open() as f:
        rows = [list(map(int, row)) for row in csv.reader(f)]
    edits = 32768 if int(prefix) < 104 else 512
    assert len(rows) == edits + 1
    events = [[i, a, b] for i, (a, b) in enumerate(rows) if i and (a or b)]
    observed = [i for i, a, b in events if b]
    predicted = [i for i in expected if i <= edits]
    histories.append(dict(prefix=int(prefix), edits=edits, startup=rows[0],
                          predicted=predicted, events=events))
    assert observed == predicted, (prefix, observed, predicted)
assert [r['prefix'] for r in histories] == list(range(100, 116))
print(json.dumps(histories, indent=1))
