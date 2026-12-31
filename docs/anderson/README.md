# Sequential reuse after edits

[Local benchmark histories and CI replay](HISTORIES.md) · [Workload guide](../../adapton-bench/src/lib.rs)

The [adapton-bench crate](https://crates.io/crates/adapton-bench) is available on crates.io. The workspace member runs these workloads against the local
`adapton-rs` library. Build the guide and open `target/doc/adapton_bench/index.html`
to follow links from each workload to its related drivers and library primitives.

```sh
cargo doc --workspace --locked --no-deps
cargo run --release -p adapton-bench --bin anderson -- hash 64 graph
```

The measured revisions in Reports 039–042 used Cargo examples. When reproducing
those revisions, keep their original commands and `target/release/examples/` paths.
On this branch, build the binaries with `-p adapton-bench --bins` and find them in
`target/release/`. The independent consensus driver retains its own manifest and lockfile.

[One-worker PSAC++ comparison](psac/README.md) · [Sequence, filter and shading chunks](blocks/README.md) · [Branching forests](trees/README.md) · [Structural edits and demand](forest/README.md) · [Chunk sizes and both objectives](CHUNKS.md) · [21 additional cases](suite/README.md) · [Case results](suite/results.md)

## Fingerprint and spellcheck

Two adaptations of Daniel Anderson, [*Parallel Batch-Dynamic Algorithms: Dynamic Trees, Graphs, and Self-Adjusting Computation*](https://csd-web-01.andrew.cmu.edu/sites/default/files/phd-thesis/CMU-CS-23-120.pdf), Carnegie Mellon University, June 2023, CMU-CS-23-120, §10.6, Tables 10.1 and 10.3. See [adapton-reports#99](https://github.com/Adapton/adapton-reports/issues/99).

Independent subtrees run sequentially. One named cell per block feeds a named leaf thunk. Each internal thunk forces two children. Each edit changes one byte and demands the entire answer.

![Cumulative time including startup](crossover.png)

The dots are medians of cumulative elapsed times through each edit, starting at zero. The vertical line marks the first edit whose median stays ahead through edit 16. Each trend line adds the median startup to the edit count times the median of the six mean edit costs. Use the dots to decide crossover.

![Repair speedup across sizes](speedup.png)

Each pair contributes the ratio of total Fresh time to total Adapton time for edits 1–16. Shading spans min to max. The dashed line marks parity. Machine load varied during collection. Compare within a workload and runtime, and treat these as exploratory measurements.

## Choosing a chunk size

![Total time and cross-over by chunk size](chunks.png)

The [tables](CHUNKS.md) give both the minimum cumulative cost over 16 edits and every layout tied for the earliest cross-over. In the separate tuning experiment the optional fourth driver argument groups consecutive original units into one cell and one leaf. It leaves the input and the logical edit positions unchanged. A larger group reduces graph size and increases the amount copied and recomputed after each edit.

The main size plots use the original one-unit layout. We collected those traces before parameterizing the leaf functions. The tuning experiment remeasured the one-unit layout with the new driver and interleaved other layouts. Compare timings within each experiment. Machine load and the two measurement windows can affect rankings.

## Replay

- Use powers of two from 16 through 1,048,576 leaves. To generate byte i, multiply i by 2654435761 modulo 2^32, shift right 16 bits, reduce modulo 26 and add 97.
- At edit t starting at 1, toggle the low bit of byte t modulo block length in block (7919 × t) modulo leaf count. For spellcheck every fourth edit instead toggles the first byte of the first word.
- **Fingerprint** uses 256-byte blocks. Fresh folds all bytes in base 257 modulo 2^32. Each join multiplies the left fingerprint by 257 raised to the byte length of the right subtree, then adds the right fingerprint, all modulo 2^32.
- **Spellcheck** uses 16-byte words. Replace the first with the target `incrementalreuse` before timing. Compute the minimum Levenshtein distance, using a full dynamic-programming row per candidate and minimum at joins. Fresh evaluates every candidate even for an exact match. This compares reuse with a full map and reduction. An early-exit search could exploit the position of the winner.
- Use 128 edits through 4,096 leaves and 16 edits at larger sizes. Both plots use only the first 16 edits at every size. The smaller sizes retain the original pilot samples. Run six pairs per size in separate processes, alternating order. Exclude input generation, process startup, printing and validation. Include graph construction and first demand at zero. Subsequent samples include input mutation, any block copy and put, and demand. Use timing mode and a monotonic wall clock. The driver checks every graph result against Fresh and each minimum against the known 0/1 trace.

## Reproduce

Measured 2026-12-29 on an Intel i7-1165G7, AC power, powersave governor, CPU 2. Use a Linux host with Python 3, PyGObject and librsvg. From the repository root run the commands below. Adjust CPU affinity for your host. The scripts replace the local samples and PNGs. Pass `--resume` after the executable path to tune.py or suite/run.py only when continuing an interrupted run with unchanged inputs and binaries.

Base 6ff7c5761563c0a7dcc5cef6c73de8eb5482d5b4, rustc 1.91.1, Cargo release profile.

```sh
cargo build --release --locked -p adapton-bench --bin anderson --bin anderson_suite
taskset -c 2 python3 docs/anderson/run.py target/release/anderson
taskset -c 2 python3 docs/anderson/tune.py target/release/anderson
driver="$PWD/target/release/anderson_suite"
cd docs/anderson
(cd suite && taskset -c 2 python3 -B run.py "$driver")
python3 -B plot.py
python3 -B summary.py > CHUNKS.md
python3 -B plot_chunks.py
python3 -B plot_suite.py > suite/results.md
```
