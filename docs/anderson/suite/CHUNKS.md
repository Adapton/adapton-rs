# Tuning rake-compress chunks

[Full results and ties](comb-results.md) · [Per-batch samples](comb-traces.csv) · [Trace generator](comb_chunks.py)

We use the fixed comb from the [batch experiment](BATCHES.md), motivated by Daniel Anderson, [*Parallel Batch-Dynamic Algorithms*](https://csd-web-01.andrew.cmu.edu/sites/default/files/phd-thesis/CMU-CS-23-120.pdf), CMU-CS-23-120 (2023), §§3.2–3.3. The size parameter n counts spine vertices. Each has one pendant, so the comb has 2n vertices in total. Every spine link stays present. Raking adds a pendant weight to its spine vertex and compressing composes transfers of the form x ↦ weight + x. Their composition reduces to addition.

## Two objectives

![Total and cross-over by chunk width](comb-chunks.png)

Minimize median cumulative time including startup through 16 forward batches. Separately, find the earliest batch at which the cumulative median beats the baseline and stays ahead through batch 32. Zero means the lead begins at startup. A first lead at 32 has no later observation to confirm it. None means the lead was not observed within this window. The bottom panels offset coincident markers horizontally for visibility. The [tables](comb-results.md) list ties against both baselines.

## Scaling

![Speedup with 256 vertices per chunk](comb-speedup.png)

The plot fixes width at 256 across all sizes and layouts so the implementation stays the same along each curve. This illustrative width was selected after the sweep. Speedup excludes startup and uses median paired ratios of total time over 32 batches.

- **Circuit Fresh** reevaluates the original arithmetic gates into an array. **Original graph** uses one thunk per gate. Both use the existing suite executable.
- **Direct scan** adds all spine and pendant weights in a flat array with no graph operations. This uses the same specialized loop as the chunked leaves. It is the closer baseline for isolating the benefit of reuse. Maintaining a running total manually would be a different incremental algorithm.
- **Chunked Adapton** stores each contiguous chunk in a named cell with one leaf thunk. Internal thunks combine adjacent summaries in a balanced tree. The driver applies sorted writes to the flat input and copies each touched chunk once before the root demand. Width one still fuses operations, so the comparison with the original graph includes specialization as well as grouping.

## Protocol

For each n in 4,096, 16,384, 65,536, 262,144 and 1,048,576, test every power-of-two width from 1 to n. Each of three trials shuffles the layout order and the order of the six workload segments. All implementations replay identical edits in a trial. Each batch changes 8 or 64 distinct pendant weights, either in a contiguous interval, uniformly without replacement, or at a fixed stride with a random offset. After 16 increments per segment, undo the batches in reverse order to restore the input.

Each trial builds one graph per layout. Each segment is charged that layout’s measured startup once. Later segments start from restored weights and can inherit warmed caches or garbage collection costs. Cumulative medians are computed from per-trial sums. Every answer is checked against 2n plus the number of outstanding increments. The raw data store one startup row per trial and layout. The original circuit and direct scan are remeasured on this trace. Ratios from earlier experiments use different traces.

The machine, flags and timing boundaries are described in the [parent study](../README.md). Measurements used CPU 2 on AC power. Small differences between nearby widths can reflect noise with only three trials.

## Reproduce

From the repository root run

```sh
cargo build --release --locked --example anderson_suite --example anderson_comb
circuit="$PWD/target/release/examples/anderson_suite"
comb="$PWD/target/release/examples/anderson_comb"
cd docs/anderson
(cd suite && taskset -c 2 python3 -B comb_chunks.py "$circuit" "$comb")
python3 -B plot_comb.py > suite/comb-results.md
```
