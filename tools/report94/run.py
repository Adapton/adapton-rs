#!/usr/bin/env python3
"""Hazel report 94 (Varying Demand for Incremental Sorting Traces, in Rust, matthewhammer.org/hazel/reports/094): report
92's program over adapton_rs at several sizes, K tuned at each. For each size:

  1. the K sweep: report 92's demand sweep at the first chunk (#one) and the whole output (#all), over a range of K
     (tools/report92/run.py, into OUT/n<N>/ksweep)
  2. the size's two levels, by report 88's criteria with #all demanded: the fastest repair and the soonest crossover
  3. report 92's three sweeps (demand, minimum element, memory) at those two levels (into OUT/n<N>, a page of its own)

then a page across the sizes (render.py): the K tuning, scaling, the 2 x 2 and memory, plots and tables only. Every
result is checked against a sort from scratch; a row that is wrong is counted on the page and fails --check.

  python3 tools/report94/run.py --quick          # 5,000 and 10,000 elements, one round: a minute or two
  python3 tools/report94/run.py                  # report 94's sizes (50,000 to 1,000,000: hours)
  python3 tools/report94/run.py --sizes 50000,100000
  python3 tools/report94/run.py --render-only --out DIR

Needs cargo and Python 3; writes OUT (default report94-out)."""
import argparse, glob, json, os, statistics as st, subprocess, sys, time

TOOL = os.path.dirname(os.path.abspath(__file__))
R92 = os.path.join(os.path.dirname(TOOL), "report92", "run.py")

ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0], formatter_class=argparse.RawDescriptionHelpFormatter)
ap.add_argument("--out", default="report94-out")
ap.add_argument("--quick", action="store_true")
ap.add_argument("--sizes", help="comma separated (default 50000,100000,500000,1000000)")
ap.add_argument("--ks", help="the K sweep's levels (default 8,10,12,14,16)")
ap.add_argument("--skip-build", action="store_true")
ap.add_argument("--render-only", action="store_true")
ap.add_argument("--check", action="store_true", help="exit 1 if any result was wrong")
a = ap.parse_args()

OUT = os.path.abspath(a.out); os.makedirs(OUT, exist_ok=True)
SIZES = [int(x) for x in (a.sizes or ("5000,10000" if a.quick else "50000,100000,500000,1000000")).split(",")]
KS = a.ks or ("4,6,8" if a.quick else "8,10,12,14,16")
say = lambda *x: print("[report94]", *x, flush=True)

def rows(paths, every=False):
    """the JSON rows of report 92's sweeps: the demand sweep's (every=False), or every row with a verdict"""
    out = []
    for f in paths:
        for l in open(f):
            if l.startswith("{") and ('"ok"' in l if every else '"n"' in l): out.append(json.loads(l))
    return out

def pick(rs):
    """report 88's criteria with #all demanded: the fastest repair, the soonest crossover against the array plain sort;
    a level that leaves a single chunk is no chunked sort and is left out"""
    cs = {}
    for k in sorted({r["K"] for r in rs}):
        x = [r for r in rs if r["K"] == k and r.get("frac") == "all" and r.get("ok") and not r.get("wrong")]
        if not x or x[0]["chunks"] <= 1: continue
        plain = st.median(r["plain"] for r in x); build = st.median(r["build"] for r in x)
        rep = st.median(st.median(r["stream_us"][1:] or r["stream_us"]) for r in x)
        cs[k] = (rep, (build - plain) / (plain - rep) if plain > rep else 1e18)
    if not cs: sys.exit(f"no level in the K sweep leaves more than one chunk with every result right: {sorted({r['K'] for r in rs})}")
    fast = min(cs, key=lambda k: cs[k][0]); soon = min(cs, key=lambda k: cs[k][1])
    return fast, soon

def r92(*args):
    say("tools/report92/run.py", " ".join(map(str, args)))
    subprocess.run([sys.executable, R92, *map(str, args)], check=True)

if not a.render_only:
    run = {"sizes": SIZES, "ks": [int(k) for k in KS.split(",")], "quick": a.quick, "when": time.strftime("%Y-%m-%d %H:%M %Z"), "picked": {}}
    built = a.skip_build
    for n in SIZES:
        q = ["--quick"] if a.quick else []
        sb = ["--skip-build"] if built else []
        r92("--n", n, "--ks", KS, "--demands", "one all", "--skip", "min,mem", "--out", os.path.join(OUT, f"n{n}", "ksweep"), *q, *sb); built = True
        fast, soon = pick(rows(glob.glob(os.path.join(OUT, f"n{n}", "ksweep", "data", "report92-k*.jsonl"))))
        run["picked"][str(n)] = {"fastest_repair": fast, "soonest_crossover": soon}
        say(f"{n:,}: fastest repair K = {fast}, soonest crossover K = {soon}")
        ks = f"{fast},{soon}" if fast != soon else f"{fast}"
        mem = ["--mem-ks", f"{fast},{soon}"] if fast != soon else ["--mem-ks", f"{fast},{fast}", "--mem-one-level"]
        r92("--n", n, "--ks", ks, *mem, "--out", os.path.join(OUT, f"n{n}"), "--skip-build", *q)
        json.dump(run, open(os.path.join(OUT, "run.json"), "w"), indent=1)
say("rendering")
subprocess.run([sys.executable, os.path.join(TOOL, "render.py"), OUT], check=True)
if a.check:
    bad = [r for r in rows(glob.glob(os.path.join(OUT, "n*", "**", "report92-*.jsonl"), recursive=True), every=True) if not r.get("ok") or r.get("wrong")]
    say(len(bad), "wrong rows"); sys.exit(1 if bad else 0)
say("open", os.path.join(OUT, "index.html"))
