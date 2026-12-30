# Replaying Anderson’s sequential baselines

Report 040 uses the sequential static contractions in [PSAC++](https://github.com/cmuparlay/psac/tree/2bb497ff29c227867228d4bedc7864af0fe06f52) for the corresponding list and tree histories. See [Anderson §10.6](https://csd-web-01.andrew.cmu.edu/sites/default/files/phd-thesis/CMU-CS-23-120.pdf#page=206). This is a client replay. It changes the input, queries and accounting from the dissertation.

* **Baseline/Seq** uses the original StaticListContraction class. The adapter calls list_contraction(false) after changing both directions of each link. Both C++ implementations use seed 4004.
* **Baseline/Seq corrected** uses StaticTreeContraction with one sequential loop correction. [compute_round](https://github.com/cmuparlay/psac/blob/2bb497ff29c227867228d4bedc7864af0fe06f52/benchmarks/bench_treecontraction.cpp#L168-L229) sets contracts when a vertex leaves. Line 225 must assign !contracts to the next alive bit. For a root 0 with sole child 1, round one produced alive bits 0 1 before and 1 0 after. The parallel path is unused. Swaps preserve parent degrees. The driver reuses vacant child slots and shares the dynamic mask prefix. Static storage has additional rounds.
* static_source.py extracts the classes and adapts upstream query and find_rep to plain fields. Startup includes allocation, static contraction and the first queries. Later steps reuse allocated arrays and recompute contraction from round zero. Each step includes edits and all answers, including garbage collection for PSAC++. The generator and output checks run outside timing.
* static_replay.py checks every answer in order against the independent histories from splice.py and rake.py before recording a sum. Columns run and step index the build and observation, with step zero for startup. Five shuffled process trials per point. Two builds for lists and one for trees. Each build has 16 changes and 16 inverse changes.

## Reproduce from the Rust repository root

Measured on 30 December 2026 from adapton-rs 87035f5 plus the replay drivers here, Rust 1.91.1 release, GCC 13.3, CPU 2 on an i7-1165G7, AC, performance profile and EPP, powersave governor. Set PSAC to the pinned checkout. The commands replace the three seq-*.csv files.

```bash
set -eu
p=docs/anderson/psac
out=$(mktemp -d)
test "$(git -C "$PSAC" rev-parse HEAD)" = 2bb497ff29c227867228d4bedc7864af0fe06f52
python3 -B "$p/static_source.py" "$PSAC" "$out"
for name in splice roots; do
  g++ -std=c++17 -O3 -DNDEBUG -DDNDEBUG -DMCX16 -mcx16 -pthread -DSTATIC_REPLAY -I"$out" -isystem "$PSAC/include" "$p/$name.cpp" -latomic -o "$out/$name"
done
cargo build --locked --release -p adapton-bench --bin anderson_splice --bin anderson_rake
taskset -c 2 python3 -B "$p/static_replay.py" target/release/anderson_splice "$out/splice"
taskset -c 2 python3 -B "$p/static_replay.py" --tree target/release/anderson_rake "$out/roots"
```

## Varying the number of list nodes

Use the same host, flags, upstream revision and two builds as above. Recompile
splice.cpp with STATIC_REPLAY to enable the masks and audit commands. The
[Demanded contraction](../../../adapton-bench/src/bin/anderson_splice/rounds.rs) uses
one input cell per node and memoizes the surviving neighbours and gap sum at
each requested round. It uses the original endpoint query. The prefix and
suffix chains remain separate programs. Every process receives the same
shuffles. Changes in block width preserve the byte positions of every cut,
join and query boundary, including the fixed prefix endpoint.

The timing executables come from 0845dc1. The new runner first checks both builds and all 33 observations on lists
of 16, 64, 256 and 1,024 nodes. It compares every exit round, left and right
neighbour, and sum between neighbours at exit against the static C++ kernel.
It separately checks all timed answers against the Python history. A query
count of zero denotes a single prefix. A positive count denotes that many
arbitrary ranges. All timed programs include construction of the block
weights at step zero. In subsequent steps all reuse the immutable weights.

Run after the build commands above, with the same p and out variables.

```bash
ulimit -s 524288
rust=target/release/anderson_splice
taskset -c 2 python3 -B "$p/list_scale.py" "$rust" "$out/splice" scale
(ulimit -v 9542041
 taskset -c 2 python3 -B "$p/list_scale.py" "$rust" "$out/splice" large)
taskset -c 2 python3 -B "$p/list_scale.py" "$rust" "$out/splice" fixed
ADAPTON_COUNT_LIST=1 cargo build --locked --release -p adapton-bench --bin anderson_splice
taskset -c 3 python3 -B "$p/list_scale.py" "$rust" "$out/splice" work
cargo build --locked --release -p adapton-bench --bin anderson_splice
```

The scale sweep uses five shuffled trials at each point on CPU 2. The large
extension also uses CPU 2 and a process address-space limit in KiB. Both
scale and large keep the payload at 1 MiB. Only the prefix and 1,024-range cases
continue beyond 65,536 nodes. We stop timing the recursive chains there
because their depth grows with list length. We omit PSAC++ at 1,048,576
nodes. Its 177 rows of 48-byte node records and 128-byte occupancy records
per 30 nodes would require about 9 GiB before trace allocation. These
limits are experimental choices. They do not establish engine limits.

The fixed sweep holds each node at 16 bytes. It grows the document through
16, 64 and 256 KiB and shares the 1 MiB endpoint with scale. This invokes
the existing generator at each size. The number of cuts, joins and demands
stays fixed, while the generator chooses new positions on the 4 KiB grid.
The fixed sweep and large extension use the same binaries as scale. On this
host the first trial set ran with the same settings described above except
that the work build also ran on CPU 3 for part of the scale sweep.

The work build records a single deterministic replay on CPU 3. It counts
calls to the prefix or suffix thunk body and to the contraction transition
body, including first evaluations. It excludes lookups, exit queries, graph
maintenance and allocation. These units describe how the two programs scale.
They have different costs. The timing binary compiles the increments out.
