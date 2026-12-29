# Batch size and locality in rake-compress trees

How much of an earlier computation survives when a batch changes k distinct pendant weights? This sequential experiment uses the comb from the [tree suite](README.md). It draws on Daniel Anderson, [*Parallel Batch-Dynamic Algorithms*](https://csd-web-01.andrew.cmu.edu/sites/default/files/phd-thesis/CMU-CS-23-120.pdf), CMU-CS-23-120 (2023), §§3.2–3.3 and 4.4–4.5.

## Speedup

![Fixed batches across input sizes](batch-scaling.png)

![Fixed input sizes across batches](batch-speedup.png)

Each point is the median of three paired ratios of Fresh time to Adapton time. Both include the writes and one full demand. Startup is excluded. The dashed line marks equal time. See [ranges and counts](batch-results.md) and [raw per-trial timings](batches.csv). A batch below parity tells us Fresh won that comparison. This differs from the cumulative cross-over experiment, which charges for building the graph.

## Work

![Reevaluated thunks and reference curve](batch-work.png)

The graph has n spine vertices and n pendants. Raking adds each pendant weight to its spine vertex. Compressing adjacent pairs composes affine maps until one root remains. We retain this circuit for comparability with the single-batch-size suite, including the multiplication by a constant link value.

Each update increases a weight by one, so sums cannot cancel. Predict the number of thunk bodies reevaluated by starting with two per edit (reader and rake) plus one final projection. At each compression level count the distinct affected parents once, plus one product for each affected right child. Repeat on the parent indices. The driver checks this prediction and requires zero new cache misses during repair. Signals and validation checks come from separate counter runs. The dashed work curve shows k log₂(1 + n/k) for scale. This experiment changes values on a fixed topology and does not test a general structural update bound.

## Replay

For n in 4,096, 16,384, 65,536 and 262,144, sweep powers of two from k = 1 through n/4. Compare a random contiguous interval, uniform sampling without replacement and evenly spaced edits with a random offset. Within each batch, process indices in ascending order. Each trial shuffles the combinations using seed 9100, 9101 or 9102 and starts with all weights equal to one. Each combination occurs once in each trial. The earlier suite uses a different repeating trace, so compare timings within this sweep.

Fresh evaluates the complete arithmetic circuit into an array. Each trial alternates which timed mode runs first, then replays the same inputs with counters. Direct summation checks every result. All input generation, circuit preparation and reporting are outside the timers. Measurements use the [parent study’s setup](../README.md) on AC power. Three observations give an exploratory range, especially for small batches.

After building the native suite executable as in the parent study, set `driver` to its absolute path. From docs/anderson run

```sh
(cd suite && taskset -c 2 python3 -B batches.py "$driver")
python3 -B plot_batches.py > suite/batch-results.md
```
