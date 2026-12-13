#!/usr/bin/env python3
"""Hazel report 94's figures and tables across sizes, from run.py's data: OUT/index.html, plots and tables only (each
size's own report-92 page is OUT/n<N>/index.html). The discussion stays in the report
(matthewhammer.org/hazel/reports/094). Adapted from the report's generator (hazel-perf-report 094/gen094.py).

  python3 tools/report94/render.py OUT"""
import glob, html, json, os, statistics as st, subprocess, sys
TOOL = os.path.dirname(os.path.abspath(__file__)); R92 = os.path.join(os.path.dirname(TOOL), "report92"); sys.path.insert(0, R92)
from panel import panel, key
import style
OUT = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else "report94-out")
E = lambda s: html.escape(str(s), quote=True)
RUN = json.load(open(os.path.join(OUT, "run.json")))
SIZES = [n for n in RUN["sizes"] if str(n) in RUN["picked"] and os.path.exists(os.path.join(OUT, f"n{n}", "data", "run.json"))]
DLAB = {"one": "#one", "all": "#all"}
def dlabel(d): return DLAB.get(d) or ("#fraction " + d.split(":")[1] if str(d).startswith("frac:") else str(d))
def ms(x): return "—" if x is None else (f"{x:,.0f} ms" if x >= 100 else f"{x:.1f} ms" if x >= 1 else f"{x * 1000:.0f} µs")
def cr(x): return "never" if x is None else "at once" if x <= 0 else f"{x:.2f}"

def rows(paths, every=False):
    out = []
    for f in paths:
        for l in open(f):
            if l.startswith("{") and ('"ok"' in l if every else '"n"' in l): out.append(json.loads(l))
    return out
def good(rs): return [r for r in rs if r.get("ok") and not r.get("wrong")]
def cell(rs, k, d):
    rs = [r for r in rs if r["K"] == k and r.get("frac") == d]
    if not rs: return None
    rep = lambda r: r["stream_us"][1:] or r["stream_us"]
    c = {"plain": st.median(r["plain"] for r in rs) / 1e3, "build": st.median(r["build"] for r in rs) / 1e3,
         "repair": st.median(st.median(rep(r)) for r in rs) / 1e3, "chunks": rs[0]["chunks"],
         "elems": st.median(r["delems"] for r in rs) if all("delems" in r for r in rs) else None}
    for f in ("ptsort", "plazy"):
        x = [r[f] for r in rs if f in r]; c[f] = st.median(x) / 1e3 if x else None
    c["over"] = c["build"] / c["plain"]
    c["cross"] = (c["build"] - c["plain"]) / (c["plain"] - c["repair"]) if c["plain"] > c["repair"] else None
    c["cross_lazy"] = ((c["build"] - c["plazy"]) / (c["plazy"] - c["repair"]) if c["plazy"] > c["repair"] else None) if c["plazy"] else None
    return c

KSW, DEM, MEM, PICK, BAD = {}, {}, {}, {}, 0
for n in SIZES:
    d = os.path.join(OUT, f"n{n}")
    allr = rows(glob.glob(os.path.join(d, "**", "report92-*.jsonl"), recursive=True), every=True)
    BAD += sum(1 for r in allr if not r.get("ok") or r.get("wrong"))
    KSW[n] = good(rows(glob.glob(os.path.join(d, "ksweep", "data", "report92-k*.jsonl"))))
    DEM[n] = good(rows(glob.glob(os.path.join(d, "data", "report92-k*.jsonl"))))
    MEM[n] = good(rows([os.path.join(d, "data", "report92-mem.jsonl")] if os.path.exists(os.path.join(d, "data", "report92-mem.jsonl")) else [], every=True))
    p = RUN["picked"][str(n)]; PICK[n] = (p["fastest_repair"], p["soonest_crossover"])

nt = [0]
def table(head, body, label):
    nt[0] += 1
    t = [f'<p class="tcap" id="table-{nt[0]}"><b>Table {nt[0]}.</b> {label}</p><div class="wrap"><table><tr>' + "".join(f"<th>{h}</th>" for h in head) + "</tr>"]
    for r in body: t.append("<tr>" + "".join(f"<td>{c}</td>" for c in r) + "</tr>")
    return "".join(t) + "</table></div>"

def tab_ktune(n):
    body = []
    fast, soon = PICK[n]
    for k in sorted({r["K"] for r in KSW[n]}):
        o, a = cell(KSW[n], k, "one"), cell(KSW[n], k, "all")
        if not o or not a: continue
        mark = " and ".join(x for x, y in (("fastest repair", k == fast), ("soonest to pay", k == soon)) if y)
        body.append([f"<b>{k}</b>", f"{o['chunks']:,}", f"{o['over']:.2f}", f"{a['over']:.2f}", ms(o["repair"]), ms(a["repair"]), cr(o["cross"]), cr(a["cross"]), f"<b>{mark}</b>"])
    return table(["K", "chunks", "overhead, #one", "overhead, #all", "repair, #one", "repair, #all", "crossover, #one", "crossover, #all", "chosen"], body,
                 f"Tuning K at {n:,} elements: each level at the first chunk and the whole output. Overhead: the first run with a DCG ÷ the array plain sort. Chosen, by report 88’s criteria with the whole output demanded: the fastest repair and the soonest crossover.")

def tab_scaling():
    body = []
    for n in SIZES:
        for k in sorted(set(PICK[n])):
            o, a = cell(DEM[n], k, "one"), cell(DEM[n], k, "all")
            if not o or not a: continue
            body.append([f'<a href="n{n}/">{n:,}</a>', f"{k}", f"{o['chunks']:,}", ms(o["plain"]), f"{o['over']:.2f}", f"{a['over']:.2f}", ms(o["repair"]), ms(a["repair"]),
                         f"<b>{cr(o['cross'])}</b>", f"<b>{cr(a['cross'])}</b>", f"<b>{cr(o['cross_lazy'])}</b>", f"<b>{cr(a['cross_lazy'])}</b>"])
    return table(["elements", "K", "chunks", "array plain sort", "overhead, #one", "overhead, #all", "repair, #one", "repair, #all", "crossover vs array sort, #one", "crossover vs array sort, #all", "crossover vs lazy sort, #one", "crossover vs lazy sort, #all"], body,
                 "Every size at its two tuned levels: the overhead, a repair (median over the kept removals and rounds) and the crossovers, in edits, against the array plain sort and against the lazy plain sort to the same prefix, at the first chunk and the whole output. Each size links to its own page of report 92’s figures.")

def tab_2x2():
    body = []
    for n in SIZES:
        k = PICK[n][0]; a = cell(DEM[n], k, "all")
        for d in ("one", "frac:0.1", "all"):
            c = cell(DEM[n], k, d)
            if not c or not c.get("plazy") or not a or not a.get("plazy"): continue
            body.append([f"{n:,}" if d == "one" else "", f"{k}" if d == "one" else "", f"<b>{dlabel(d)}</b>", f"{c['elems']:,.0f}" if c["elems"] is not None else "—",
                         ms(c["ptsort"]), ms(a["plazy"]), ms(c["plazy"]), ms(a["repair"]), ms(c["repair"]),
                         f"{a['plazy'] / c['plazy']:.1f}×", f"{c['plazy'] / c['repair']:.1f}×", f"{a['repair'] / c['repair']:.1f}×", f"<b>{cr(c['cross_lazy'])}</b>"])
    return table(["elements", "K", "demand", "elements held", "tree plain sort (values only)", "A: lazy plain sort, whole output", "B: lazy plain sort, this demand", "C: repair, whole output", "D: repair, this demand",
                  "laziness from scratch (A ÷ B)", "reuse at this demand (B ÷ D)", "laziness in repairs (C ÷ D)", "crossover, the DCG against B (edits)"], body,
                 "Strict or demand-driven, from scratch or incremental, at each size’s fastest-repairing K, the algorithm and chunks held fixed: A and B, the lazy plain sort forced to the whole output and to the demand; C and D, a repair with the whole output and with this demand demanded.")

def growth(n, arm, k):
    rs = [r for r in MEM[n] if r.get("arm") == arm and r.get("K") == k and r.get("edits")]
    if not rs: return None
    m = min(len(r["edits"]) for r in rs)
    if m < 2: return None
    return (st.median(r["edits"][m - 1][2] for r in rs) - st.median(r["edits"][0][2] for r in rs)) / 1024 / (m - 1)
def tab_mem():
    body = []
    for n in SIZES:
        k = PICK[n][0]
        body.append([f"{n:,}", f"{k}"] + ["—" if (x := growth(n, arm, k)) is None else f"{max(0.0, x):.3f}" for arm in ("plain", "sort one chunk", "sort fraction 0.25", "sort all", "least")])
    return table(["elements", "K", "array plain sort", "DCG sort, #one", "DCG sort, #fraction 0.25", "DCG sort, #all", "minimum element"], body,
                 "Resident memory’s growth over the memory sweep’s kept removals, MB an edit, at each size’s fastest-repairing K.")

nf = [0]
def fig_scaling():
    """a repair and the plain sorts against the input's size, at each size's fastest-repairing K"""
    if len(SIZES) < 2: return ""
    ser = []
    for d, col in (("one", "#2563eb"), ("all", "#c2410c")):
        pts = [(n, c["repair"]) for n in SIZES if (c := cell(DEM[n], PICK[n][0], d))]
        ser.append({"name": f"a repair, {dlabel(d)}", "color": col, "pts": pts, "label": f"repair, {dlabel(d)}"})
        lz = [(n, c["plazy"]) for n in SIZES if (c := cell(DEM[n], PICK[n][0], d)) and c["plazy"]]
        ser.append({"name": f"lazy plain sort to {dlabel(d)}, from scratch", "color": col, "dash": True, "pts": lz, "label": None})
    ser.append({"name": "array plain sort, from scratch", "color": "#6b7280", "dash": True, "pts": [(n, c["plain"]) for n in SIZES if (c := cell(DEM[n], PICK[n][0], "all"))], "label": "array plain sort"})
    k_svg, kh = key([(s["color"], s.get("dash", False), s["name"]) for s in ser], x=80, y=14, width=800)
    top = 14 + kh + 40
    inner = k_svg + panel(80, top, 700, 380, "Time against the input's size", ser, SIZES, lambda y, f=False: ms(y), ylab="time", xlab="elements")
    nf[0] += 1; h = top + 440
    cap = f"Figure {nf[0]}. A repair (one kept removal and the demanded tree computed again), at the first chunk and the whole output, against the input’s size, each size at its fastest-repairing K; dashed, the sorts from scratch. Log scales."
    return f'<figure id="figure-{nf[0]}"><svg class="viz" viewBox="0 0 960 {h}" width="100%" role="img" aria-label="{E(cap)}">{inner}</svg><figcaption>{E(cap)}</figcaption></figure>'

meta = json.load(open(os.path.join(OUT, f"n{SIZES[0]}", "data", "run.json"))) if SIZES else {}
EXTRA = """
  .tcap { margin: 1.2em 0 0.3em; font-size: 0.92em; }
  svg text { font-size: 12px; fill: var(--ink); } svg .lbl { font-size: 12.5px; } svg .grid { stroke: var(--line); stroke-width: 1; }
  .bubble { position: fixed; z-index: 50; pointer-events: none; background: var(--paper); color: var(--ink); border: 1px solid var(--line);
            border-radius: 6px; padding: 8px 12px; font: inherit; font-size: 1rem; line-height: 1.45; box-shadow: 0 2px 10px rgba(0,0,0,0.18); }
  .bubble .sw { display: inline-block; width: 0.75em; height: 0.75em; border-radius: 50%; margin-right: 6px; vertical-align: -1px; }
  .bubble .k { color: var(--muted); }
"""
parts = [f'<h1>Varying demand for incremental sorting traces, in Rust, across sizes: the measurements</h1>',
         f'<p>Plots and tables only, made by <code>tools/report94/run.py</code> in <a href="https://github.com/Adapton/adapton-rs">Adapton/adapton-rs</a>; the discussion is '
         f'<a href="https://matthewhammer.org/hazel/reports/094/">Hazel report 94</a>. Commit <code>{E(meta.get("sha", "")[:10])}</code>; {E(meta.get("machine", ""))}; {E(RUN.get("when", ""))}'
         f'{"; quick run" if RUN.get("quick") else ""}. Results checked against a sort from scratch: <b>{"all right" if BAD == 0 else f"{BAD} WRONG"}</b>.</p>',
         '<h2 id="scaling">Scaling</h2>', fig_scaling(), tab_scaling(),
         '<h2 id="two-by-two">Strict or demand-driven, from scratch or incremental</h2>', tab_2x2(),
         '<h2 id="memory">Memory</h2>', tab_mem(),
         '<h2 id="tuning">Tuning K at each size</h2>'] + [tab_ktune(n) for n in SIZES]
head = ("<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n"
        "<title>Report 94's measurements</title>\n<style>" + style.BASE + EXTRA + "</style></head>\n")
open(os.path.join(OUT, "index.html"), "w", encoding="utf-8").write(head + "<body><main>" + "\n".join(parts) + "</main>" + style.BUBBLE + "</body></html>\n")
json.dump({"bad": BAD, "picked": RUN["picked"]}, open(os.path.join(OUT, "summary.json"), "w"), indent=1)
print("wrote", os.path.join(OUT, "index.html"), f"({len(SIZES)} sizes, {nt[0]} tables, {nf[0]} figures, {BAD} wrong rows)")
