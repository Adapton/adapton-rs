# Structural edits in a comb forest

[Speedup, cross-over and work tables](results.md) · [Raw measurements](samples.csv) · [Workload and oracle](run.py)

This study takes the contraction and batch query ideas in Daniel Anderson, [*Parallel Batch-Dynamic Algorithms*](https://csd-web-01.andrew.cmu.edu/sites/default/files/phd-thesis/CMU-CS-23-120.pdf), Carnegie Mellon University, June 2023, CMU-CS-23-120, chapters 3–5, and asks how much work Adapton can reuse when pieces of trees move. It runs sequentially. The earlier [fixed comb](../suite/CHUNKS.md) changed weights. Here a new successor changes which vertices enter a cluster and which subcomputations its parent reads.

![Speedup by query demand and schedule](speedup.png)

![Cumulative costs for shared rounds](crossover.png)

## What changes

Start with eight disjoint rooted combs containing a total of n spine vertices and n pendant vertices. The tested n values are 16,384, 65,536, 262,144 and 1,048,576. Groups of 64 consecutive spine vertices stay intact. A mutable successor per group identifies the next group on the spine. An exchange cuts one interior edge in each of two distinct components, then links each exposed prefix to the other suffix. One demand follows both writes. The trace uses 16 exchanges and then undoes them in reverse order. Half of the forward exchanges involve the first root.

For each original root, a query set asks for three values.

1. The sum of spine weights on the root-to-current-tail path.
2. The sum of spine and pendant weights in the whole component.
3. The subtree sum at the original middle landmark, which follows that vertex even if it changes component.

Demand either the first set or all eight. The independent Python oracle splices explicit sequences and walks them backwards. It checks every scalar answer after each exchange, including every undo. The driver records one sample per observation, even when that observation returns 24 scalars.

## How the hierarchy changes

The leaf calculation rakes each pendant into its spine vertex, keeping path and component sums separately. A summary records the next unconsumed group, the number of groups consumed and both sums. At level j a cluster starts at its first group and consumes lower-level summaries until it reaches a group of height at least j or the end. Following the returned successor dynamically determines the next child. Rewiring can change both child membership and cluster lengths. Internal composition adds the sums and passes on the last successor.

The deterministic height is the count of trailing zero bits in the group ID. The hashed schedule uses the count on a 32-bit multiplicative hash of the ID with seed 9100. This gives a repeatable alternative to regular spacing. The single hash seed limits conclusions to this choice of schedule. These are specialized ordered contractions with fixed per-group priorities. They do not implement the dissertation’s general dynamic forest algorithm or establish its complexity bounds.

The target width sets the lowest memoized level. At level b the nominal width is 64 × 2^b spine vertices. Actual lengths change with the schedule, query boundaries and edits. We test powers of four starting at 64, up to 16,384 or the initial component size, whichever is smaller.

| Naming | What is cached |
|---|---|
| Position | Every level by query, level and current offset. A different starting vertex at the same offset replaces the old arguments. |
| Vertex leaves | Only bottom-level clusters by stable starting vertex, shared across queries. Upper levels run directly on each demand. |
| Private rounds | Every level by query, starting vertex and level. Moved clusters retain identity within that traversal. |
| Shared rounds | Every level by starting vertex and level. A cluster can be reused across components and between root and landmark queries. |

Position and private rounds use distinct namespaces for each traversal. Comparing them isolates positional versus stable identities. Comparing private and shared rounds tests cross-query sharing. Comparing vertex leaves and shared rounds tests caching upper levels.

## Reading the results

Fresh runs the same contraction from scratch with matching width and schedule. Direct walk scans the successor chain without building upper levels. Both baselines answer the same queries independently. A specialized offline traversal could answer overlapping queries together. The shared layout benefits from reusing overlapping traversals as well as reusing work across edits.

Each input size and demand uses three timing trials with shuffled configuration order. Replays use the same edits. The speedup is the median of paired ratios of total time over 32 exchanges, excluding startup. Brackets in the detailed tables span the three observations. The graphs fix the target width at 1,024. The dashed vertical marker identifies the first sustained lead over Fresh. A dash in the tables means that no sustained lead appeared through exchange 32. Each cumulative curve shows median time from initialization through that exchange.

The tuning tables minimize cumulative time through 16 forward exchanges, including graph construction, and separately minimize the first sustained lead through 32 exchanges over either baseline. A lead at zero begins at initialization. Times exclude process startup, input parsing, initial flat link generation, printing and oracle checks. The first graph observation includes creating successor cells for all components, even when only one set is demanded.

A fourth replay uses engine counters outside timing. Link reads count groups visited at the bottom level. Misses count thunk bodies evaluated without a cached result. Reevaluations count bodies rerun during repair. Checks count attempts to validate signaled dependencies. Counts in the table exclude startup. Direct calls above vertex leaves incur time without contributing thunk counts.

For the million-spine deterministic trace at width 1,024, shared rounds read 4,342 links during repair for one set but only 1,018 for eight. The eight-set run pays for a more complete cache at startup. Later exchanges reuse moved suffixes with zero misses. With one set, newly demanded suffixes account for 490 misses. This result depends on the trace and does not imply that asking for more output generally costs less.

## Reproduce

Use the [parent study’s toolchains and host setup](../README.md). Measurements used CPU 2, AC power and the powersave governor. The shared machine’s load varied. Small timing differences should be interpreted cautiously. From the repository root run

```sh
cargo build --release --locked -p adapton-bench --bin anderson_forest
driver="$PWD/target/release/anderson_forest"
cd docs/anderson
(cd forest && taskset -c 2 python3 -B run.py "$driver")
python3 -B plot_forest.py > forest/results.md
```
