# Adapton benchmarks

The [crate index](src/lib.rs) covers the Anderson workloads, including circuits,
spellcheck, splices and dynamic trees. See the [history guide](../docs/anderson/HISTORIES.md).
Report 044 adds [mrope sums](src/bin/mrope44.rs) and [filtering](src/bin/filter44.rs).
See [the chunk experiments](ceal44/CHUNKS.md) for the CEAL comparison.

## Report 045 · correct a time

From the repository root, build the native Adapton and Fresh clients.

    cargo build --locked -p adapton-bench --release --bin mergesort45
    target/release/mergesort45 12345 first adapton check 100000 10
    target/release/mergesort45 12345 25 rope check 100000 8
    target/release/mergesort45 12345 25 fresh time 100000 8
    python3 adapton-bench/mergesort45.py

The last command checks a small matrix. Add --sweep to time all sizes and
widths, with a fresh process per trace. For the loaner, prefix the command
with taskset -c 2 and run on AC. Save stdout as JSON Lines.

The binary takes a seed, demand (first, 10, 25, 50 or 100), client (fresh,
adapton or rope), check or time, optional size (10000–1000000), and optional
K (8–11). It retains the port's [Deferred and Filtered modules](../tools/report030/src/bin/demand/)
and the same packed order. Level and mrope share leaves and direct patch
handles. A correction keeps every slot. Full demand uses the bounded algorithm
through the final rank. Changing K can change partial answers. Compare clients
only at matched K. Check mode verifies every key and slot at all 129 reads.
Time mode reports cumulative nanoseconds starting at the initial answer.

The exact Report 045 runs used the independent tools/report030 workspace
with the study patches at [Report 045](https://adapton.github.io/adapton-reports/045/#methods).
This native entry point omits the Salsa and Incremental adapters. Benchmark
new builds separately. Only the original first-chunk and 10% Rust cases
at 100K carry the historical Polished rating.

## Report 045 · add a runner

The [prepend pilot](sort45/README.md) uses the sort45 binary. It grows
the roster and exports a vector. Its times belong to a separate experiment.

## Scope checking

    cargo build --locked --release -p adapton-bench --bin scope
    target/release/scope 8 50000 9 12345 general check

Use width 1 or 8 and client general, bespoke or fresh. Both Rust workloads
are self-contained in the benchmark source package. Before a release, run
`python3 adapton-bench/sync_drivers.py --check`. The sync script copies
the port-owned sort modules and extracts the native scope cases from
tools/report030. After a deliberate port update, run it without --check and
review the changes. This keeps the Salsa and Incremental dependencies in
their independent workspace.

## Reproduce the dashboard

Run with Python 3.10+ on an idle machine. Use --list to see supported cases,
--case ID and --size N to narrow the run. Record the revision, build flags,
compiler, power profile and load in --note. Choose a new file for each run.
The JSON Lines include answer checks, timing samples and comparison results.
A review flag invites examination of the sustained crossover and final gain.
Invalid runs supply no performance evidence. Grades require human review.
Coverage is limited to the native refresh cases listed by the runner.

    cargo install adapton-bench --version '=0.1.0' --locked
    adapton-bench-replay-rust --list
    adapton-bench-replay-rust --output rust.jsonl --note "my machine and build"

This release needs the byte-block API in adapton-rs 0.4.1 on crates.io.
The older Git tag v0.4.1 predates that API.
