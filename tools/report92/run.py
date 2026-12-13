#!/usr/bin/env python3
"""Hazel report 92 (Varying Demand for Incremental Sorting Traces, matthewhammer.org/hazel/reports/092), for the same
program written in Rust over adapton_rs, measured on this machine: builds the bench (src/bin/report92.rs, release), runs
report 92's three sweeps with its sizes and its removals, and renders a page with every figure and table, drawn by the
same code as Fumola's tools/report92, beside the report's fixed parts. The findings stay in the report; report 93 sets
this page's numbers beside Fumola's.

  python3 tools/report92/run.py              # report 92's sizes
  python3 tools/report92/run.py --quick      # 5,000 elements, one round: seconds
  python3 tools/report92/run.py --render-only --out DIR

Then open OUT/index.html (default OUT: report92-out). Needs cargo and Python 3."""
import argparse, json, os, platform, random, subprocess, sys, time

TOOL = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(TOOL, "..", ".."))
BIN = os.path.join(ROOT, "target", "release", "report92")

ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0], formatter_class=argparse.RawDescriptionHelpFormatter)
ap.add_argument("--out", default="report92-out")
ap.add_argument("--quick", action="store_true", help="5,000 elements, one round, a few removals, three demands")
ap.add_argument("--n", type=int)
ap.add_argument("--ks", default=None, help="chunk levels for the demand sweep (default 8,12)")
ap.add_argument("--demands", help="space separated (default: one frac:0.02 frac:0.1 frac:0.25 frac:0.5 all)")
ap.add_argument("--rounds", type=int)
ap.add_argument("--count", type=int)
ap.add_argument("--min-ks", default=None)
ap.add_argument("--mem-ks", default="8,12", help="the memory sweep's two levels: the one most arms use, then the second #all's (report 92: 8,12)")
ap.add_argument("--mem-one-level", action="store_true", help="the memory sweep's second #all arm left out (when --mem-ks names one level twice)")
ap.add_argument("--sticky-above", type=int, default=8, help="the sticky level above K (report 92: 8)")
ap.add_argument("--skip", default="", help="demand,min,mem")
ap.add_argument("--skip-build", action="store_true")
ap.add_argument("--render-only", action="store_true")
ap.add_argument("--nice", action="store_true", help="run the sweeps at nice 10")
a = ap.parse_args()

OUT = os.path.abspath(a.out); DATA = os.path.join(OUT, "data"); os.makedirs(DATA, exist_ok=True)
N = a.n or (5000 if a.quick else 50000)
KS = [int(k) for k in (a.ks or ("8" if a.quick else "8,12")).split(",")]
DEMANDS = (a.demands or ("one frac:0.25 all" if a.quick else "one frac:0.02 frac:0.1 frac:0.25 frac:0.5 all")).split()
ROUNDS = a.rounds or (1 if a.quick else 3)
COUNT = a.count or (5 if a.quick else 30)
MEM_ROUNDS = a.rounds or (1 if a.quick else 2)
MEM_COUNT = a.count or (10 if a.quick else 100)
MIN_KS = [int(k) for k in (a.min_ks or ("6,8" if a.quick else "4,6,8,10,12")).split(",")]
SKIP = set(x for x in a.skip.split(",") if x)
say = lambda *x: print("[report92]", *x, flush=True)

def bench(*args):
    cmd = ([] if not a.nice else ["nice", "-n", "10"]) + [BIN, *map(str, args)]
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0:
        sys.stderr.write(r.stderr[-3000:]); sys.exit(f"failed: {' '.join(cmd)}")
    return r.stdout.strip()

def machine():
    cpu = ""
    try: cpu = next((l.split(":", 1)[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name")), "")
    except OSError: pass
    return f"{cpu or platform.processor() or platform.machine()}, {os.cpu_count()} cores, {platform.system()} {platform.release()}"

if not a.render_only:
    if not a.skip_build:
        say("building the bench (release)")
        subprocess.run(["cargo", "build", "--release", "--bin", "report92"], cwd=ROOT, check=True)
    sha = subprocess.run(["git", "-C", ROOT, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip() or "uncommitted"
    json.dump({"sha": sha, "machine": machine(), "when": time.strftime("%Y-%m-%d %H:%M %Z"), "n": N, "system": "rust",
               "quick": f"{N:,} elements, {ROUNDS} round(s), {COUNT} removals" if a.quick else None}, open(os.path.join(DATA, "run.json"), "w"), indent=1)
    # (the removals report 92's tools pick: random.Random(7) over positions 1 to n - 1, sorted)
    at = "at:" + ",".join(map(str, sorted(random.Random(7).sample(range(1, N), COUNT))))
    if "demand" not in SKIP:
        for k in KS:
            with open(os.path.join(DATA, f"report92-k{k}.jsonl"), "w") as f:
                f.write(json.dumps({"meta": {"rounds": ROUNDS, "count": COUNT, "system": "rust"}}) + "\n")
                for d in DEMANDS:
                    for rnd in range(ROUNDS):
                        t = time.time(); f.write(bench("demand", N, k, d, a.sticky_above, rnd, at) + "\n"); f.flush()
                        say(f"demand: K = {k}, {d}, round {rnd}: {time.time() - t:.1f} s")
    if "min" not in SKIP:
        with open(os.path.join(DATA, "report92-min.jsonl"), "w") as f:
            for k in MIN_KS:
                for rnd in range(ROUNDS):
                    f.write(bench("min", N, k, a.sticky_above, rnd, at) + "\n"); f.flush()
            say(f"minimum element: K = {MIN_KS}")
    if "mem" not in SKIP:
        mat = "at:" + ",".join(map(str, sorted(random.Random(7).sample(range(1, N), MEM_COUNT))))
        with open(os.path.join(DATA, "report92-mem.jsonl"), "w") as f:
            for rnd in range(MEM_ROUNDS):
                k1, k2 = (int(x) for x in a.mem_ks.split(","))
                arms = [("plain", k1), ("one", k1), ("frac:0.25", k1), ("all", k1), ("all", k2), ("least", k1)]
                for arm, k in (arms[:4] + arms[5:] if a.mem_one_level else arms):
                    t = time.time(); f.write(bench("mem", arm, N, k, a.sticky_above, rnd, mat) + "\n"); f.flush()
                    say(f"memory: {arm}, K = {k}, round {rnd}: {time.time() - t:.1f} s")

# the setup's listing: the first run with a DCG, as the bench writes it
src = open(os.path.join(ROOT, "src", "bin", "report92.rs")).read().split("\n")
i = next(j for j, l in enumerate(src) if "// the first run with a DCG" in l); e = next(j for j, l in enumerate(src) if "let build = us(tb);" in l)
pad = min(len(l) - len(l.lstrip()) for l in src[i:e + 1] if l.strip())
open(os.path.join(DATA, "listing.rs"), "w").write("\n".join(l[pad:] for l in src[i:e + 1]) + "\n")
say("rendering")
subprocess.run([sys.executable, os.path.join(TOOL, "render.py"), OUT], check=True)
subprocess.run([sys.executable, os.path.join(TOOL, "code.py"), OUT], check=True)
say("open", os.path.join(OUT, "index.html"))
