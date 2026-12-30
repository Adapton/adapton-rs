"""Replay repository-local Anderson histories. No timing or cross-port dependency."""
import hashlib
import json
import random
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE / "suite"))
from cases import CASES, geometry
from suite import comb_chunks
from blocks import demand, selective, standing
from blocks.run import workload as pixels
from forest.run import workload as chains
from trees.run import workload as branches

if not __debug__:
    raise RuntimeError("These history checks require Python assertions")

DEMAND_MODES = ["fresh", "direct", "group", "region"]


def binary(driver):
    return ROOT / "target/release/examples" / ("anderson_" + driver if driver else "anderson")
records = {}


def run(driver, args, data=b""):
    return subprocess.check_output([binary(driver), *map(str, args)], input=data, timeout=60)


def check(name, driver, modes, data, expected, columns=slice(1, 2), sep=b","):
    # Lock the operation stream separately from its result. Modes are run on
    # identical inputs and checked independently, including step zero.
    expected = [[x] if isinstance(x, int) else list(x) for x in expected]
    assert expected and modes and name not in records, name
    for args in modes:
        raw = run(driver, args, data)
        lines = raw.splitlines()
        if len(lines) != len(expected):
            raise ValueError((name, args[:5], "step count", len(lines), len(expected)))
        for i, (line, want) in enumerate(zip(lines, expected)):
            fields = list(map(int, line.split(sep)))
            if driver == "suite" and args == ["counts"]:
                assert len(fields) == 5 and min(fields[0], *fields[2:]) >= 0, (name, i)
            got = fields[columns]
            if got != want:
                raise ValueError((name, args[:5], i, got, want))
    payload = json.dumps(modes, separators=(",", ":")).encode() + b"\n" + data
    records[name] = dict(steps=len(expected), runs=len(modes),
                         input_sha256=hashlib.sha256(payload).hexdigest(),
                         answers_sha256=hashlib.sha256(json.dumps(expected).encode()).hexdigest())


def basic():
    for case in ("hash", "spell"):
        # The initial two clients generate their own inputs inside the executable.
        rows = run("", [case, 64, "fresh"]).splitlines()
        answers = [int(row.split(b",")[1]) for row in rows]
        assert len(answers) == 129
        if case == "spell":
            assert answers == [i // 4 % 2 for i in range(129)]
        check(case, "", [[case, 64, m] for m in ("fresh", "graph")], b"", answers)


def circuits():
    for name, generate in CASES.items():
        inputs, gates, edits, oracle = generate(name, 64)
        batches = [[]] + edits
        stream = [len(inputs), len(gates), len(batches), *inputs]
        for gate in gates:
            stream.extend(gate)
        for batch in batches:
            stream.append(len(batch))
            for edit in batch:
                stream.extend(edit)
        data = ("\n".join(map(str, stream)) + "\n").encode()
        check("suite/" + name, "suite", [["fresh"], ["graph"], ["counts"]], data, oracle)

    jobs = list(comb_chunks.trace(256, 0))
    data = f"256\n{len(jobs)}\n".encode() + comb_chunks.encode(jobs, 0)
    check("comb", "comb", [[0], [16]], data, [job[-1] for job in jobs])


def forests():
    for driver, generate in (("forest", chains), ("trees", branches)):
        data, answers = generate(4096)
        for schedule in (0, 1):
            # 32 selects the flat scan. The remaining policies share the block size.
            modes = [[0, 32, 0, 8, 0]] + [[p, 0, schedule, 8, 0] for p in range(5)]
            check(f"{driver}/{schedule}", driver, modes, data, answers, slice(5, None))


def blocks():
    hits = list(geometry(4096))
    for kind, label in enumerate(("list", "filter", "material", "light")):
        data, edits, answers = pixels(kind, 4096, hits)
        args = [v for edit in edits for v in edit]
        check("blocks/" + label, "blocks", [[kind, w, *args] for w in (0, 256)], data, answers)
        if kind >= 2:
            continue
        for layout in ("cluster", "spread", "cancel"):
            data, edits, answers = standing.trace(4096, kind, layout, 4)
            args = [v for edit in edits for v in edit]
            modes = [["--batch", m, kind, 256, 4, *args]
                     for m in ("fresh", "direct", "group", "region", "eager", "buffered", "adapter")]
            check(f"{label}/{layout}", "blocks", modes, data, answers)

        data, edits, answers = demand.history(16384, kind)
        args = [v for edit in edits for v in edit]
        modes = [["--batch", "demand-" + m, kind, 1024, 8, *args]
                 for m in DEMAND_MODES]
        expected = [[x, y if i and i % 8 == 0 else -1] for i, (x, y) in enumerate(answers)]
        check(label + "/preview", "blocks", modes, data, expected, slice(1, 3))

        data, edits, snapshots = selective.history(102400, kind)
        args = [v for edit in edits for v in edit]
        for schedule in ("fixed", "moving"):
            policies = ["fresh", "direct", "group", "region", "deferred"]
            if schedule == "fixed":
                policies.append("visible")
            modes = [["--batch", f"select-{schedule}-{m}", kind, 1024, 1, *args] for m in policies]
            answers = [row[50 * (i // 4 % 2) if schedule == "moving" else 0]
                       for i, row in enumerate(snapshots)]
            check(f"{label}/{schedule}", "blocks", modes, data, answers, slice(3, None))


def structural():
    from psac import splice, bst, roots, rake
    for queries in (0, 4):
        data, expected = splice.history(16, 4096, queries)
        modes = [["fresh"], ["walk"], ["dd"]]
        if queries:
            modes = [[*args, "--ranges"] for args in modes + [["index"]]]
        check(f"splice/{queries}", "splice", modes, data.encode(), expected, slice(None, -1), None)
        # Coin masks are part of the input. Exercise both list query contracts
        # without requiring a PSAC++ checkout in this repository's CI.
        rng = random.Random(4045)
        masks = " ".join(str(rng.getrandbits(31)) for _ in range(48))
        n, width, tail = data.split(" ", 2)
        script = f"{n} {width} {masks} {tail}".encode()
        args = ["rounds", "--ranges"] if queries else ["rounds"]
        check(f"list-rounds/{queries}", "splice", [args], script, expected, slice(None, -1), None)
    edits, answers = bst.history(16383, 1)
    data = " ".join(map(str, [16383, 127, 1, *edits])).encode()
    check("bst", "bst", [["fresh"], ["set"], ["dd"]], data, answers, slice(None, -1), None)
    for shape in ("binary", "comb"):
        data, answers = roots.history(4096, shape, 8)
        modes = [[0], [4]] + ([[1], [2], [64]] if shape == "comb" else [])
        check("roots/" + shape, "roots", modes, data.encode(), answers, slice(None, -1), None)
        data, answers = rake.history(512, shape, 8)
        check("rake/" + shape, "rake", [["walk"], ["rebuild"], ["dd"]],
              data.encode(), answers, slice(None, -1), None)



def main():
    basic()
    circuits()
    forests()
    blocks()
    structural()
    driver = binary("blocks")
    subprocess.run([sys.executable, "-B", HERE / "blocks/check_session.py", driver],
                   check=True, timeout=60)
    events = subprocess.check_output([sys.executable, "-B", HERE / "blocks/publisher.py", driver],
                                     timeout=60)
    actual = {"histories": records, "standing": json.loads(events)}
    if sys.argv[1:] == ["--candidate"]:
        print(json.dumps(actual, indent=2, sort_keys=True))
        return
    if sys.argv[1:]:
        raise SystemExit("usage: ci.py [--candidate]")
    baseline = json.loads((HERE / "histories.json").read_text())
    expected = baseline["histories"]
    changed = sorted(k for k in expected.keys() | records.keys() if expected.get(k) != records.get(k))
    if actual["standing"] != baseline["standing"]:
        changed.append("standing events")
    if changed:
        raise ValueError(f"History changes require review: {changed}")
    runs = sum(r["runs"] for r in records.values())
    print(f"{len(records)} histories, {runs} replays plus session and Standing event checks passed")


if __name__ == "__main__":
    main()
