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
cargo build --locked --release --example anderson_splice --example anderson_rake
taskset -c 2 python3 -B "$p/static_replay.py" target/release/examples/anderson_splice "$out/splice"
taskset -c 2 python3 -B "$p/static_replay.py" --tree target/release/examples/anderson_rake "$out/roots"
```
