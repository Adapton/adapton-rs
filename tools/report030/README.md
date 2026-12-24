# Report 030 · Polished scope checking

From this directory run `python3 scope.py` to check all 129 answers before timing, then rotate Fresh, General, Bespoke, Salsa and incremental-rs over five rounds per seed. The script prints cumulative nanoseconds. Run a single check with `cargo run --locked --release --bin scope -- 8 50000 9 12345 general check`. The arguments are spelling count, slots, level threshold, seed, client (fresh, general, bespoke, peer for Salsa, incremental for incremental-rs) and mode (check or time).

[scope.rs](src/bin/scope.rs) carries forward the scope client, K9 partition, generators, edits and oracle from Report 027, trial.rs at adapton-reports 4316da29. Each removal and each restoration demands the complete result. The scanner accepts Rc or Arc so Salsa can share immutable chunks without copying on each edit. Its queries separate the outgoing environment from the answer and combine all answers into one observed tree. Incremental 0.2.8 maps the same scanner over a watched input and the preceding environment. It projects exports separately and observes a binary tree of result chunks. One stabilisation follows each edit. The check pass traverses the actual returned tree. Inputs and edit indices precede the timer. Setup and each edit plus demand are timed. The historical graph driver below remains available for reproduction.

## Earlier plan experiment

Run `cargo build --release --locked` here with Rust 1.95.0. Pass
`adapton`, `salsa` or `fresh`, a [Report 030](https://github.com/Adapton/adapton-reports/tree/main/reports/030/study) plan file, and `check` or `time`
to `target/release/report030`. Each process executes one complete trace.
Check mode writes every answer. Time mode emits nanoseconds per demand,
including construction at zero. All three methods share the evaluator and
immutable vectors. Salsa tracks a query per node. Adapton names input cells
and operation thunks by their plan indices. Fresh evaluates every node once
in order on each demand. This standalone workspace keeps Salsa out of the
library dependencies.
