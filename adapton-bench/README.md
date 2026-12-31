# Adapton benchmarks

[Moving from adapton-lab](#moving-from-adapton-lab) · [Reproduce the dashboard](#reproduce-the-dashboard)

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

    cargo install adapton-bench --version '=0.1.2' --locked
    adapton-bench-replay-rust --list
    adapton-bench-replay-rust --output rust.jsonl --note "my machine and build"

This release needs the byte-block API in adapton-rs 0.4.1 on crates.io.
The older Git tag v0.4.1 predates that API.

## Report 45 width sweep

Install Python 3.10 or newer. Run on an idle machine with stable power.
Use a new pair of filenames per run. Record compiler, revision, build profile,
power and load alongside them. Without arguments the command checks five
demands across three widths at 10,000 entries with one seed.

    adapton-bench-mergesort-rust --sweep --size 10000 --demand first >raw.jsonl 2>summary.jsonl

Omit --demand for all demands or --size for the five published sizes.
Omit both to run the full width experiment. This can take hours.
The runner checks every answer against an independent sorted order and
requires matching chunk counts and prefix lengths within each group.
Then it rotates client order for three timed trials per seed and three seeds.
Each raw line contains size, demand, seed, trial traces in cumulative
nanoseconds, K and the input chunk count followed by all answer lengths.
Check the exit status before importing summary.jsonl in the benchmark dashboard.
A failure writes diagnostics to stderr and stops the sweep.

For each client take the pointwise median over trials and then over seeds.
Compare against Fresh at the same K. First is the first strictly cheaper edit,
sustained is the earliest edit after which every observation stays cheaper
(including that edit), and speedup divides final Fresh time by repair time.
Zero includes setup. A null crossing means no lead of that kind.
Changing K can change the answer length. Compare within each port.

## Moving from adapton-lab

The retired [adapton-lab](https://crates.io/crates/adapton-lab) catalog has
15 registered names. Run their current counterparts with Rust alone.

    cargo install adapton-bench --locked
    adapton-lab-bench --list
    adapton-lab-bench all
    adapton-lab-bench list-lazy-filter 10000 16 50

Arguments after the catalog name are initial length, edit count and requested
output length. The list workloads prepend an item per edit. The examples use
fixed inputs and edits. The driver checks each answer against a vector calculation
at startup and after every edit. See [the driver](src/bin/adapton-lab-bench.rs).

| Historical names | Current computation |
| --- | --- |
| eg-clean-dirty | Square and cap a changing signed input. A sign flip leaves the square unchanged. |
| eg-oopsla2015-sec2, eg-oopsla2015-sec2-rev1, eg-oopsla2015-sec2-rev2 | Insert the missing element before the last one and map squares. Both revisions use the longer input. |
| list-lazy-map, list-eager-map | Map squares over a demanded prefix or the whole list. |
| list-lazy-filter, list-eager-filter | Keep multiples of three until demand is satisfied or the list ends. |
| list-tree | Build a level tree and check the leaves in order. |
| list-tree-max, list-tree-sum | Reduce the tree using maximum or addition. |
| list-lazy-mergesort1, list-lazy-mergesort2, list-lazy-mergesort3 | Merge a level tree into a lazy chunk stream and request a prefix. |
| list-reverse | Read a named list and reverse the collected values. |

The historical revision names share current kernels. The random generator,
tree layout and measurement harness differ from the original. Disabled homework
and prototype registrations are outside this catalog. The old visualization
and library interfaces are preserved in the historical source.

Times are diagnostic totals. Fresh starts with the input vector and uses a
full native sort for the prefix oracle. Adapton includes graph setup, edits
and materializing answers. Use the matched Report 45 replay above for
crossover claims. Each invocation resets the graph and per-case counters.
