#!/usr/bin/env python3
"""Correctness, apart from performance: the reports' programs run at small sizes, in adapton-rs's performance mode and
its history mode (ADAPTON_HISTORY=1), and every result is checked against a sort from scratch of the edited input; any
wrong result fails. Timings are ignored here; the reports' sweeps (tools/report92, report94, report95) measure them.

  report 92's bench (src/bin/report92.rs): removals each from the first run (scratch), at several K and demands, and
    the minimum element; the memory sweep's arms, removals kept one after another
  report 95's bench (tools/report95): adapton-rs and salsa, removals kept one after another, several K and demands

  python3 tools/correctness.py            # both benches, both modes
  python3 tools/correctness.py --only 92  # or 95

Needs cargo and Python 3."""
import argparse, json, os, random, subprocess, sys, time
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
R95 = os.path.join(ROOT, "tools", "report95")
ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
ap.add_argument("--only", choices=["92", "95"])
ap.add_argument("--skip-build", action="store_true")
a = ap.parse_args()
say = lambda *x: print("[correctness]", *x, flush=True)

def at(n, count): return "at:" + ",".join(map(str, sorted(random.Random(7).sample(range(1, n), count))))
def run(binary, args, env):
    r = subprocess.run([binary, *map(str, args)], capture_output=True, text=True, env=env)
    if r.returncode != 0: return {"ok": False, "err": r.stderr[-800:]}
    return json.loads(r.stdout.strip().splitlines()[-1])

jobs = []   # (label, binary, args, whether the result depends on adapton-rs's mode)
if a.only in (None, "92"):
    if not a.skip_build: subprocess.run(["cargo", "build", "--release", "--bin", "report92"], cwd=ROOT, check=True)
    b = os.path.join(ROOT, "target", "release", "report92")
    for n, k, sa in ((3000, 4, 8), (3000, 6, 8), (3000, 8, 8), (20000, 10, 8)):
        p = at(n, 40)
        for d in ("one", "frac:0.1", "frac:0.25", "all"):
            jobs.append((f"92 demand n{n} K{k} {d}", b, ["demand", n, k, d, sa, 0, p], True))
        jobs.append((f"92 min n{n} K{k}", b, ["min", n, k, sa, 0, p], True))
    p = at(3000, 100)
    for arm, k in (("plain", 6), ("one", 6), ("frac:0.25", 6), ("all", 6), ("all", 8), ("least", 6)):
        jobs.append((f"92 mem n3000 K{k} {arm}", b, ["mem", arm, 3000, k, 8, 0, p], True))
    # report 95's long sequence that broke adapton-rs 0.1.0 (n 300, K 3, sticky K+3, removals 0..257 kept, the whole output);
    # it fails here on v0.1.0 in both modes. The short one (n 60, K 1, removals 0, 1) does not fail in this bench on v0.1.0;
    # tests/repair_after_reallocation.rs (cargo test) and report 95's search over small inputs catch it.
    jobs.append(("92 mem n300 K3 all 0..257", b, ["mem", "all", 300, 3, 3, 0, "at:" + ",".join(map(str, range(258)))], True))
if a.only in (None, "95"):
    if not a.skip_build: subprocess.run(["cargo", "build", "--release", "--bin", "bench"], cwd=R95, check=True)
    b = os.path.join(R95, "target", "release", "bench")
    for n, k in ((3000, 4), (3000, 6), (50000, 10)):
        p = at(n, 30)
        for s in ("adapton", "salsa"):
            for d in ("one", "frac:0.25", "all"):
                jobs.append((f"95 {s} n{n} K{k} {d}", b, [s, n, k, d, 8, 0, p], s == "adapton"))   # (salsa's rows do not depend on the mode)

fails = runs = 0
for mode, extra in (("performance", {}), ("history", {"ADAPTON_HISTORY": "1"})):
    env = {**os.environ, **extra}
    for label, b, args, modal in jobs:
        if mode == "history" and not modal: continue
        runs += 1
        t = time.time(); r = run(b, args, env)
        good = r.get("ok") and not r.get("wrong")
        if not good: fails += 1
        print(f"{'ok   ' if good else 'WRONG'} {mode:11} {label}  ({time.time() - t:.1f} s){'' if good else '  ' + r.get('err', '')}", flush=True)
say(f"{runs} runs, {fails} wrong")
sys.exit(1 if fails else 0)
