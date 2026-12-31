# Retired · Use adapton-bench

This historical benchmark suite is retired. For current Rust benchmarks,
install **[adapton-bench](https://crates.io/crates/adapton-bench)**.

    cargo install adapton-bench --locked
    adapton-lab-bench --list
    adapton-lab-bench all

See the [algorithm migration guide](https://github.com/Adapton/adapton-rs/blob/main/adapton-bench/README.md#moving-from-adapton-lab)
and the [benchmark dashboard](https://adapton.github.io/adapton-reports/benchmarks/).
The replacement provides current implementations of the registered algorithms.
The historical visualization harness and library API remain specific to this crate.

Version 0.1.1 is a retirement notice. It preserves the 0.1.0 Rust sources and
licenses. The old code requires historical Rust features and dependencies and
does not build on current stable Rust. The original README follows for archival use.

---
