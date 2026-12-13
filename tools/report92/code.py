#!/usr/bin/env python3
"""tools/report92's code page for adapton_rs: the Rust that run.py measured, cut from this checkout at the commit it ran
(CODE_COMMIT, else HEAD), with notes in the margin pairing each piece with its Fumola original.

  python3 tools/report92/code.py OUT        (writes OUT/code.html)"""
import os, sys
TOOL = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, TOOL)
HERE = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else "report92-out")
import style
import listing as L
L.GH = "https://github.com/Adapton/adapton-rs/blob/" + L.COMMIT + "/"
from listing import src, block, find, listing, E, COMMIT, MARKS
MARKS["new92"] = ("new in report 92", "new92")
MARKS["api"] = ("adapton_rs’s API", "api")
MARKS["same"] = ("as in Fumola", "same")
MARKS["plain"] = ("a baseline, no graph", "plain")
def at(lines, pat, start=0): return find(lines, pat, start) + 1
def anchored(h, aid): return h.replace('<div class="listing">', f'<div class="listing" id="{aid}">', 1)

LIB, LT, BENCH = "src/lib.rs", "src/level_tree.rs", "src/bin/report92.rs"
lib, lt, bench = src(LIB), src(LT), src(BENCH)
out = []

t0, _ = block(lib, r"^pub fn thunk<"); _, t1 = block(lib, r"^pub fn memo<")
out.append(anchored(listing(LIB, lib, t0, t1, "rust", [
    (t0, at(lib, r"^pub fn force<") - 1, "api", "<b>A thunk is a function and its arguments</b> (Fumola: <code>name := thunk { body }</code>). Rust closures cannot be compared, and a put must compare the thunk it puts with the one under the name; a function pointer compares by address, and the arguments, like a closure’s environment, by <code>Eq</code>."),
    (at(lib, r"^pub fn force<"), at(lib, r"^pub fn memo<") - 1, "api", "<b>force</b> (Fumola: <code>force t</code>): an edge from the current thunk (or the top level) to this one, the result computed, repaired or reused, and recorded on the edge for the next repair to compare."),
    (at(lib, r"^pub fn memo<"), t1, "api", "<code>memo</code> is Fumola’s <code>force (name := thunk { body })</code>, the form nearly every recursive step of the level tree takes."),
], "The API: thunk, force, memo"), "api"))

c0, _ = block(lib, r"^fn force_named\("); _, c1 = block(lib, r"^fn evaluate\(")
out.append(anchored(listing(LIB, lib, c0, c1, "rust", [
    (c0, at(lib, r"^fn repair\(") - 1, "", "<b>A force</b>, as Fumola’s <code>force_begin</code>: a cached result whose trace holds no signaled edge is the answer; one whose trace does is repaired first; no result, and the body runs. A repair forces an edge’s target on that edge’s behalf."),
    (at(lib, r"^fn repair\("), at(lib, r"^fn evaluate\(") - 1, "", "<b>Algorithm 1’s repair</b>, as Fumola’s <code>repair_step</code> and <code>repair_resume</code>: each signaled edge checked in order (a read or an allocation against what the name holds now; a force by forcing its target and comparing results) and aligned again if it holds; a walk overtaken by a re-allocation walks again. One edge that does not hold: the old trace leaves the graph and a new version runs."),
    (at(lib, r"^fn evaluate\("), c1, "", "<b>Running a body</b>, as Fumola’s cache miss and <code>force_end</code>: the body runs in the space the thunk was made in; its edges are its trace; at the end the result is cached and the demand edge completed (its action now the result, aligned, unless the trace ends with a signaled edge)."),
], "The engine: force, repair, evaluate"), "engine"))

d0 = find(lt, r"^/// How much of the sorted output a program asks for") + 1
_, d1 = block(lt, r"^pub fn chunk_stream_tree_up_to_level<")
out.append(anchored(listing(LT, lt, d0, d1, "rust", [
    (d0, at(lt, r"^pub fn demand_level\(") - 1, "new92", "<b>The demand, said as what it means</b> (Fumola: <code>Demand</code>), Rust data: <code>One</code>, <code>All</code>, <code>Fraction</code>, <code>Count</code>."),
    (at(lt, r"^pub fn demand_level\("), at(lt, r"^pub fn chunk_stream_tree_demand<") - 1, "new92", "The level a count or fraction stops above, rounded up to a power of two (Fumola: <code>demandLevel</code>)."),
    (at(lt, r"^pub fn chunk_stream_tree_demand<"), d1, "new92", "<b>The canonical stop</b>: the first chunk alone, the whole stream, or the stream up to its first chunk above level L, in <code>symbolLevel</code>’s units, 262,144 to a whole level (Fumola: <code>chunkStreamTreeDemand</code>, <code>chunkStreamTreeUpToLevel</code>)."),
], "The demand, and its level"), "demand"))

r0, r1 = block(lt, r"^fn chunk_tree_rec<")
out.append(anchored(listing(LT, lt, r0, r1, "rust", [
    (r0, r1, "same", "The whole stream’s own recursion (Fumola: <code>chunkTreeRec</code>): a chunk above the parent’s level ends a step; its thunks <code>orec1</code> and <code>orec2</code> are named by the chunk’s symbol and carry no count, so a repair reruns only the steps near the edit."),
], "The output as a level tree"), "whole-tree"))

b0, _ = block(lt, r"^fn balanced_cut<"); _, b1 = block(lt, r"^fn balanced_chunk_run<")
out.append(anchored(listing(LT, lt, b0, b1, "rust", [
    (b0, at(lt, r"^fn balanced_chunk_run<") - 1, "same", "<b>The balanced cut</b> (Fumola: <code>balancedCut</code>, <code>cutScan</code>): the highest level in the run’s middle third, ties to the later; a loop here where Fumola recurs, the same cells read."),
    (at(lt, r"^fn balanced_chunk_run<"), b1, "same", "<b>The run</b> (Fumola: <code>balancedChunkRun</code>): each side a thunk named by the cut (<code>CL</code>, <code>CR</code>), the merge within the cut’s space."),
], "The sort over chunks, balanced"), "sort"))

m0, m1 = block(lt, r"^fn chunk_merge_by<")
out.append(anchored(listing(LT, lt, m0, m1, "rust", [
    (m0, m1, "same", "<b>The lazy merge</b> (Fumola: <code>chunkMergeBy</code>): a loop where Fumola recurs. When the next element starts a chunk, the chunk so far goes out and the rest of the merge becomes a thunk named by that element’s symbol, run only when something forces it."),
], "The lazy merge, a chunk at a time"), "merge"))

u0, _ = block(lt, r"^pub fn reduce_up<"); _, u1 = block(lt, r"^fn reduce_up_gap<")
out.append(anchored(listing(LT, lt, u0, u1, "rust", [
    (u0, u1, "same", "<b>reduceUp</b>, the minimum element’s reduction: each gap a thunk named by its symbol, its arguments the gap and the two functions (function pointers, compared by address)."),
], "reduceUp"), "reduce-up"))

p0, _ = block(bench, r"^fn merge_into\("); _, p1 = block(bench, r"^fn plain_sort\(")
out.append(anchored(listing(BENCH, bench, p0, p1, "rust", [
    (p0, at(bench, r"^fn plain_sort\(") - 1, "plain", "The merge of two sorted vectors into a new one."),
    (at(bench, r"^fn plain_sort\("), p1, "plain", "<b>The array plain sort</b>: a top-down merge sort over a vector, the whole output, from scratch, no graph and no chunks. Every table’s “plain sort”, overhead and crossover is against this."),
], "The array plain sort"), "plain-sort"))

q0, q1 = block(bench, r"^fn plain_tree_sort\(")
out.append(anchored(listing(BENCH, bench, q0, q1, "rust", [
    (q0, q1, "plain", "<b>The tree plain sort</b>: the DCG’s algorithm, eagerly, with no thunks: the same chunks, the same balanced cut, each leaf sorted, the sides merged whole."),
], "The tree plain sort"), "tree-plain-sort"))

z0 = at(bench, r"^type LList"); _, z1 = block(bench, r"^fn lazy_prefix\(")
out.append(anchored(listing(BENCH, bench, z0, z1, "rust", [
    (z0, at(bench, r"^fn lazy_run\(") - 1, "plain", "<b>A call-by-need thunk</b> with no graph: a closure run at most once, its result kept."),
    (at(bench, r"^fn lazy_run\("), at(bench, r"^fn lazy_prefix\(") - 1, "plain", "<b>The lazy plain sort</b> (^ticket(1034)): the DCG’s algorithm, the leaves sorted as the run is built and each merge’s rest a lazy cell, from scratch."),
    (at(bench, r"^fn lazy_prefix\("), z1, "plain", "It stops where the DCG’s demanded tree stops: after the first chunk, before the first chunk past the first above the demand’s level, or at the end."),
], "The lazy plain sort, to the demanded prefix"), "lazy-plain-sort"))

n0, _ = block(bench, r"^fn plain_min\("); _, n1 = block(bench, r"^fn plain_reduce\(")
out.append(anchored(listing(BENCH, bench, n0, n1, "rust", [
    (n0, n1, "plain", "<b>The plain ways to the minimum element</b>: a scan of the vector, and the plain tree reduction, reduceUp’s tree of chunks with no thunks."),
], "The plain minimum element"), "plain-min"))

f0 = at(bench, r"// the first run with a DCG"); f1 = at(bench, r"let build = us\(tb\);")
out.append(anchored(listing(BENCH, bench, f0, f1, "rust", [
    (f0, f1, "timed", "<b>The first run with a DCG</b>, as report 92’s Fumola bench times it: the input chunked, the list, the sort, the demanded tree forced; then checked against the array plain sort."),
], "The bench: the first run with a DCG"), "bench"))

TITLE = "Report 92 in Rust: the code measured"
PAGE_CSS = style.PAGE_CSS + """
  .seg.new92 { border-left-color: #9b59d0; } .chip.new92 { border-color: #9b59d0; }
  .seg.plain { border-left-color: #c2410c; } .chip.plain { border-color: #c2410c; }
  .seg.api { border-left-color: #0f766e; } .chip.api { border-color: #0f766e; }
"""
body = f"""<body><main>
<p><a href="./">← This machine’s figures</a> · <a href="https://matthewhammer.org/hazel/reports/092/">Hazel report 92</a></p>
<h1>{TITLE}</h1>
<p class="sub">The Rust that <code>tools/report92/run.py</code> measured, at <a href="https://github.com/Adapton/adapton-rs/tree/{COMMIT}"><code>{COMMIT[:10]}</code></a>, each piece beside its Fumola original.</p>
<p class="legend">In the margin: <span><span class="chip api">adapton_rs’s API</span></span><span><span class="chip same">as in Fumola</span></span><span><span class="chip new92">new in report 92</span></span><span><span class="chip plain">a baseline, no graph</span></span><span><span class="chip timed">the clock</span></span></p>
{"".join(out)}
<p class="note">Made by <code>tools/report92/code.py</code>; each listing cut with <code>git show</code> at the commit above.</p>
</main></body></html>
"""
head = ("<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n"
        f"<title>{TITLE}</title>\n<style>" + style.BASE + style.EXTRA + PAGE_CSS + "</style>\n</head>\n")
open(os.path.join(HERE, "code.html"), "w", encoding="utf-8").write(head + body)
print("wrote", os.path.join(HERE, "code.html") + ":", len(out), "listings at", COMMIT[:10])
