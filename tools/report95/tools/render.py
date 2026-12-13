#!/usr/bin/env python3
"""Hazel report 95's figures and tables from tools/run.py's data: OUT/index.html (a page of plots and tables, no
discussion) and each figure as a standalone SVG in OUT/img/ (light and dark by the viewer's scheme), for the report
to embed.   python3 tools/render.py OUT"""
import glob, html, json, os, re, statistics as st, sys
TOOL = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, TOOL)
from panel import panel, key
import style
OUT = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(TOOL), "out"))
DATA = os.path.join(OUT, "data"); IMG = os.path.join(OUT, "img"); os.makedirs(IMG, exist_ok=True)
E = lambda s: html.escape(str(s), quote=True)
RUN = json.load(open(os.path.join(DATA, "run.json"))) if os.path.exists(os.path.join(DATA, "run.json")) else {}
NAME = {"adapton": "adapton-rs", "salsa": "salsa"}
COL = {"adapton": "#2563eb", "salsa": "#c2410c"}
PLAIN, LAZY = "#6b7280", "#a16207"
DLAB = {"one": "#one", "all": "#all"}
def dlabel(d): return DLAB.get(d) or ("#fraction " + d.split(":")[1] if d.startswith("frac:") else d)
def ms(x): return "—" if x is None else (f"{x:,.0f} ms" if x >= 100 else f"{x:.1f} ms" if x >= 1 else f"{x * 1000:.0f} µs")
def cr(x): return "never" if x is None else "at once" if x <= 0 else f"{x:.2f}"

def rows(path):
    return [json.loads(l) for l in open(path) if l.startswith("{")] if os.path.exists(path) else []
def cell(rs, k, d):
    rs = [r for r in rs if r["K"] == k and r["frac"] == d]
    if not rs: return None
    ok = all(r["ok"] for r in rs)
    reps = [x for r in rs for x in r["stream_us"]]
    c = {"rounds": len(rs), "ok": ok, "plain": st.median(r["plain"] for r in rs) / 1e3, "plazy": st.median(r["plazy"] for r in rs) / 1e3,
         "ptsort": st.median(r["ptsort"] for r in rs) / 1e3, "build": st.median(r["build"] for r in rs) / 1e3,
         "repair": st.median(st.median(r["stream_us"]) for r in rs) / 1e3, "p90": sorted(reps)[int(0.9 * (len(reps) - 1))] / 1e3,
         "chunks": rs[0]["chunks"], "elems": st.median(r["delems"] for r in rs),
         "mem": st.median((r["rss_after_kb"] - r["rss_before_kb"]) / max(1, len(r["stream_us"])) for r in rs)}
    c["over"] = c["build"] / c["plain"]
    c["cross"] = (c["build"] - c["plain"]) / (c["plain"] - c["repair"]) if c["plain"] > c["repair"] else None
    c["cross_lazy"] = (c["build"] - c["plazy"]) / (c["plazy"] - c["repair"]) if c["plazy"] > c["repair"] else None
    return c

def table(head, body, label, n):
    t = [f'<p class="tcap" id="table-{n}"><b>Table {n}.</b> {label}</p><div class="wrap"><table><tr>' + "".join(f"<th>{h}</th>" for h in head) + "</tr>"]
    for r in body: t.append("<tr>" + "".join(f"<td>{c}</td>" for c in r) + "</tr>")
    return "".join(t) + "</table></div>"

SVG_STYLE = """<style>
svg { --paper: #ffffff; --ink: #1f2328; --muted: #5b6470; --line: #e3e0d8; }
@media (prefers-color-scheme: dark) { svg { --paper: #16181d; --ink: #e8e6e3; --muted: #a2a9b3; --line: #33373d; } }
text { font: 11px system-ui, -apple-system, "Segoe UI", sans-serif; fill: var(--muted); }
.lbl { font-size: 12.5px; fill: var(--ink); } .grid { stroke: var(--line); stroke-width: 1; }
</style>"""
def standalone(svg_inner, w, h, name):
    open(os.path.join(IMG, name), "w").write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">{SVG_STYLE}<rect width="100%" height="100%" fill="var(--paper)"/>{re.sub(r" data-[a-z]+=\"[^\"]*\"", "", svg_inner)}</svg>')

nfig = [0]; ntab = [0]
def nf(): nfig[0] += 1; return nfig[0]
def nt(): ntab[0] += 1; return ntab[0]

def fig_cross(n, d, picks, data):
    """total time against edits at one demand: each system at its fastest-repairing K, beside the plain sorts"""
    cs = {s: cell(data[s]["demand"], picks[s]["fastest_repair"], d) for s in data if picks.get(s)}
    cs = {s: c for s, c in cs.items() if c}
    if not cs: return ""
    finite = [c["cross"] for c in cs.values() if c["cross"] is not None] + [c["cross_lazy"] for c in cs.values() if c["cross_lazy"] is not None]
    span = int(min(40, max(8, round(1.6 * max(finite)) if finite else 20)))
    xs = list(range(0, span + 1, max(1, span // 10)))
    plain = st.median(c["plain"] for c in cs.values()); lazy = st.median(c["plazy"] for c in cs.values())
    ser = [{"name": "array plain sort, again each edit", "color": PLAIN, "dash": True, "pts": [(e, (e + 1) * plain) for e in xs], "label": "array plain sort"},
           {"name": f"lazy plain sort to {dlabel(d)}, again each edit", "color": LAZY, "dash": True, "pts": [(e, (e + 1) * lazy) for e in xs], "label": "lazy plain sort"}]
    for s, c in cs.items():
        ser.append({"name": f"{NAME[s]}, K = {picks[s]['fastest_repair']}", "color": COL[s], "pts": [(e, c["build"] + e * c["repair"]) for e in xs], "label": NAME[s]})
    k_svg, kh = key([(sr["color"], sr.get("dash", False), sr["name"]) for sr in ser], x=80, y=14, width=800)
    top = 14 + kh + 40
    inner = k_svg + panel(80, top, 700, 380, f"{n:,} elements, demand {dlabel(d)}", ser, xs, lambda y, f=False: f"{y / 1000:.2f} s" if y >= 1000 or f else f"{y:,.0f} ms", ylog=False, ylab="total time", xlog=False, xlab="edits (kept removals)")
    num = nf(); h = top + 440; name = f"cross-n{n}-{d.replace(':', '')}.svg"
    standalone(inner, 960, h, name)
    cap = (f"Figure {num}. Total time against edits, {n:,} elements, demand {dlabel(d)}: each system's first run, then one kept removal and the demanded tree "
           f"computed again per edit, at its fastest-repairing K; dashed, the array plain sort and the lazy plain sort to the same prefix, from scratch after every edit. "
           f"Where a solid line crosses a dashed one is that system's crossover against that baseline. ({name})")
    return f'<figure id="figure-{num}"><svg class="viz" viewBox="0 0 960 {h}" width="100%" role="img" aria-label="{E(cap)}">{inner}</svg><figcaption>{E(cap)}</figcaption></figure>'

def tab_ktune(n, data, picks):
    body = []
    for s in data:
        ks = sorted({r["K"] for r in data[s]["ksweep"]})
        for k in ks:
            o, a = cell(data[s]["ksweep"], k, "one"), cell(data[s]["ksweep"], k, "all")
            if not o or not a: continue
            p = picks.get(s, {}); mark = " ".join(x for x, y in (("fastest repair", k == p.get("fastest_repair")), ("soonest to pay", k == p.get("soonest_crossover"))) if y)
            body.append([NAME[s], f"{k}", f"{a['chunks']:,}", ms(o["build"]), ms(a["build"]), ms(o["repair"]), ms(a["repair"]), cr(o["cross"]), cr(a["cross"]), f"<b>{mark}</b>", "yes" if o["ok"] and a["ok"] else "<b>NO</b>"])
    return table(["system", "K", "chunks", "first run, #one", "first run, #all", "repair, #one", "repair, #all", "crossover, #one", "crossover, #all", "chosen", "every result checked and right"], body,
                 f"Tuning K at {n:,} elements, each system for itself: the first run, a repair (median over the kept removals and rounds) and the crossover against the array plain sort, at the first chunk and the whole output. Chosen: the fastest repair and the soonest crossover with #all demanded.", nt())

def tab_demand(n, data, picks):
    body = []
    for s in data:
        for k in picks.get(s, {}).get("ks", []):
            for d in RUN.get("demands", []):
                c = cell(data[s]["demand"], k, d)
                if not c: continue
                body.append([NAME[s], f"{k}", f"<b>{dlabel(d)}</b>", f"{c['elems']:,.0f}", ms(c["build"]), f"{c['over']:.2f}", ms(c["repair"]), ms(c["p90"]), f"{c['plain'] / c['repair']:.1f}×", ms(c["plazy"]),
                             f"<b>{cr(c['cross'])}</b>", f"<b>{cr(c['cross_lazy'])}</b>", f"{c['mem']:,.0f}", "yes" if c["ok"] else "<b>NO</b>"])
    return table(["system", "K", "demand", "elements held", "first run", "÷ array plain sort", "repair, median", "repair, 90th pct.", "array plain sort ÷ repair", "lazy plain sort", "crossover vs array sort", "crossover vs lazy sort", "resident memory, KiB an edit", "checked and right"], body,
                 f"{n:,} elements, each system at its two levels: the first run; a repair (one kept removal and the demanded tree computed again); the lazy plain sort to the same prefix from scratch; the crossovers; resident memory's growth over the kept removals. Every result was checked against the sort from scratch of the edited input.", nt())

parts = []
for n in RUN.get("sizes", []):
    data = {}
    for s in RUN.get("picked", {}) and sorted({k.split("-")[0] for k in RUN["picked"]}):
        data[s] = {"ksweep": rows(os.path.join(DATA, f"ksweep-{s}-n{n}.jsonl")), "demand": rows(os.path.join(DATA, f"demand-{s}-n{n}.jsonl"))}
    picks = {s: RUN["picked"].get(f"{s}-{n}") for s in data}
    parts.append(f'<h2 id="n{n}">{n:,} elements</h2>')
    parts.append(tab_ktune(n, data, picks))
    for d in ("one", "frac:0.25", "all"):
        if d in RUN.get("demands", []): parts.append(fig_cross(n, d, picks, data))
    parts.append(tab_demand(n, data, picks))

v = RUN.get("versions", {})
head = ("<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n"
        "<title>Report 95's measurements: a lazy incremental merge sort in salsa and adapton-rs</title>\n<style>" + style.BASE + style.EXTRA + "</style></head>\n")
body = (f"<body><main><h1>A lazy incremental merge sort in salsa and in adapton-rs: the measurements</h1>"
        f"<p>Plots and tables only, made by <code>tools/report95/tools/run.py</code> in <a href=\"https://github.com/Adapton/adapton-rs\">Adapton/adapton-rs</a>; "
        f"the discussion is <a href=\"https://matthewhammer.org/hazel/reports/095/\">Hazel report 95</a>. Commit <code>{E(RUN.get('sha', '')[:10])}</code>, "
        f"salsa {E(v.get('salsa', '?'))}, adapton-rs {E(v.get('adapton-rs', '?'))}; {E(RUN.get('machine', ''))}; {E(RUN.get('when', ''))}; "
        f"{RUN.get('rounds', '?')} rounds of {RUN.get('count', '?')} kept removals.</p>" + "\n".join(parts) + "</main>" + style.BUBBLE + "</body></html>\n")
open(os.path.join(OUT, "index.html"), "w").write(head + body)
print("wrote", os.path.join(OUT, "index.html"), f"({nfig[0]} figures, {ntab[0]} tables; SVGs in img/)")
