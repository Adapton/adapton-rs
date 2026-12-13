#!/usr/bin/env python3
"""Hazel report 95's measurements: the same lazy incremental merge sort in salsa and in adapton-rs (src/), on the same
input, chunks and removals, each system tuned for itself. Builds the bench (src/bin/bench.rs, release), then for each
size and each system:

  1. a K sweep at the first chunk (#one) and the whole output (#all): data/ksweep-<system>-n<N>.jsonl
  2. the system's two levels, by report 88's criteria with #all demanded: the fastest repair and the soonest crossover
  3. the demand sweep at those two levels: data/demand-<system>-n<N>.jsonl

and then draws the page (tools/render.py): the crossover plots and the tables, nothing else. The discussion is the
report's, written apart from this output (matthewhammer.org/hazel/reports/095).

  python3 tools/run.py --quick          # 5,000 elements, one round: a minute or two
  python3 tools/run.py                  # the report's sizes
  python3 tools/run.py --render-only

Needs cargo and Python 3; writes OUT (default out/)."""
import argparse, json, os, platform, random, statistics as st, subprocess, sys, time

TOOL = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(TOOL)
BIN = os.path.join(ROOT, "target", "release", "bench")
SYSTEMS = ("adapton", "salsa")

ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0], formatter_class=argparse.RawDescriptionHelpFormatter)
ap.add_argument("--out", default=os.path.join(ROOT, "out"))
ap.add_argument("--quick", action="store_true")
ap.add_argument("--sizes", help="comma separated (default 50000,100000)")
ap.add_argument("--ks", help="the K sweep's levels (default 6,8,10,12,14)")
ap.add_argument("--demands", help="space separated (default: one frac:0.02 frac:0.1 frac:0.25 frac:0.5 all)")
ap.add_argument("--rounds", type=int)
ap.add_argument("--count", type=int, help="kept removals per run")
ap.add_argument("--sticky-above", type=int, default=8)
ap.add_argument("--systems", default=",".join(SYSTEMS))
ap.add_argument("--skip-build", action="store_true")
ap.add_argument("--render-only", action="store_true")
a = ap.parse_args()

OUT = os.path.abspath(a.out); DATA = os.path.join(OUT, "data"); os.makedirs(DATA, exist_ok=True)
SIZES = [int(x) for x in (a.sizes or ("5000" if a.quick else "50000,100000")).split(",")]
KS = [int(x) for x in (a.ks or ("4,6,8" if a.quick else "6,8,10,12,14")).split(",")]
DEMANDS = (a.demands or ("one frac:0.25 all" if a.quick else "one frac:0.02 frac:0.1 frac:0.25 frac:0.5 all")).split()
ROUNDS = a.rounds or (1 if a.quick else 3)
COUNT = a.count or (10 if a.quick else 30)
SYS = [s for s in a.systems.split(",") if s]
say = lambda *x: print("[report95]", *x, flush=True)

def bench(*args):
    r = subprocess.run([BIN, *map(str, args)], capture_output=True, text=True)
    if r.returncode != 0:
        sys.stderr.write(r.stderr[-3000:]); sys.exit(f"failed: bench {' '.join(map(str, args))}")
    return json.loads(r.stdout.strip())

def cell(rows, k, d):
    rs = [r for r in rows if r["K"] == k and r["frac"] == d and r["ok"]]
    if not rs: return None
    plain = st.median(r["plain"] for r in rs); build = st.median(r["build"] for r in rs); rep = st.median(st.median(r["stream_us"]) for r in rs)
    return {"plain": plain, "build": build, "repair": rep, "chunks": rs[0]["chunks"],
            "cross": (build - plain) / (plain - rep) if plain > rep else None}

def pick(rows):
    """report 88's criteria with the whole output demanded: the fastest repair, and the soonest crossover; a level
    that leaves a single chunk is no chunked sort and is left out"""
    ks = sorted({r["K"] for r in rows})
    cs = {k: cell(rows, k, "all") for k in ks}
    cs = {k: c for k, c in cs.items() if c and c["chunks"] > 1}
    fast = min(cs, key=lambda k: cs[k]["repair"])
    soon = min(cs, key=lambda k: cs[k]["cross"] if cs[k]["cross"] is not None else 1e18)
    return sorted({fast, soon}), fast, soon

def machine():
    cpu = ""
    try: cpu = next((l.split(":", 1)[1].strip() for l in open("/proc/cpuinfo") if l.startswith("model name")), "")
    except OSError: pass
    return f"{cpu or platform.machine()}, {os.cpu_count()} cores, {platform.system()} {platform.release()}"

if not a.render_only:
    if not a.skip_build:
        say("building the bench (release)")
        subprocess.run(["cargo", "build", "--release", "--bin", "bench"], cwd=ROOT, check=True)
    sha = subprocess.run(["git", "-C", ROOT, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip() or "uncommitted"
    lock = open(os.path.join(ROOT, "Cargo.lock")).read()
    def ver(name):
        i = lock.find(f'name = "{name}"\nversion = "')
        return lock[i:].split('"')[3] if i >= 0 else "?"
    run = {"sha": sha, "machine": machine(), "when": time.strftime("%Y-%m-%d %H:%M %Z"), "sizes": SIZES, "ks": KS, "demands": DEMANDS,
           "rounds": ROUNDS, "count": COUNT, "sticky_above": a.sticky_above, "versions": {"salsa": ver("salsa"), "adapton-rs": ver("adapton-rs")}, "picked": {}}
    for n in SIZES:
        # report 92's removals: positions picked by random.Random(7) over 1 .. n - 1, sorted; here kept, one after another
        at = "at:" + ",".join(map(str, sorted(random.Random(7).sample(range(1, n), COUNT))))
        for s in SYS:
            kf = os.path.join(DATA, f"ksweep-{s}-n{n}.jsonl")
            rows = []
            with open(kf, "w") as f:
                for k in KS:
                    for d in ("one", "all"):
                        for rnd in range(ROUNDS):
                            r = bench(s, n, k, d, a.sticky_above, rnd, at); rows.append(r); f.write(json.dumps(r) + "\n"); f.flush()
                    say(f"{s}, {n:,}: K sweep, K = {k}")
            chosen, fast, soon = pick(rows)
            run["picked"][f"{s}-{n}"] = {"ks": chosen, "fastest_repair": fast, "soonest_crossover": soon}
            say(f"{s}, {n:,}: K = {chosen} (fastest repair {fast}, soonest crossover {soon})")
            with open(os.path.join(DATA, f"demand-{s}-n{n}.jsonl"), "w") as f:
                for k in chosen:
                    for d in DEMANDS:
                        for rnd in range(ROUNDS):
                            f.write(json.dumps(bench(s, n, k, d, a.sticky_above, rnd, at)) + "\n"); f.flush()
                    say(f"{s}, {n:,}: demand sweep, K = {k}")
    json.dump(run, open(os.path.join(DATA, "run.json"), "w"), indent=1)

say("rendering")
subprocess.run([sys.executable, os.path.join(TOOL, "render.py"), OUT], check=True)
say("open", os.path.join(OUT, "index.html"))
