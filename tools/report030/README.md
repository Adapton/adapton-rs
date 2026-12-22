# Report 030 · Rust

Run `cargo build --release --locked` here with Rust 1.95.0. Pass
`adapton`, `salsa` or `fresh`, a [Report 030](https://github.com/Adapton/adapton-reports/tree/main/reports/030/study) plan file, and `check` or `time`
to `target/release/report030`. Each process executes one complete trace.
Check mode writes every answer. Time mode emits nanoseconds per demand,
including construction at zero. All three methods share the evaluator and
immutable vectors. Salsa tracks a query per node. Adapton names input cells
and operation thunks by their plan indices. Fresh evaluates every node once
in order on each demand. This standalone workspace keeps Salsa out of the
library dependencies.
