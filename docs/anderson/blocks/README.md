# Sequence, filter and shading chunks

[Two objectives and trial ranges](results.md) · [All observations](samples.csv) · [Original cases](../suite/README.md)

Daniel Anderson’s [*Parallel Batch-Dynamic Algorithms*](https://csd-web-01.andrew.cmu.edu/sites/default/files/phd-thesis/CMU-CS-23-120.pdf), CMU-CS-23-120, §10.6 motivates these sequential adaptations. We keep the observations and edit addresses of the original circuit suite, change the reduction to a balanced tree of contiguous blocks and compare with a flat Fresh scan of the same input. This is a separate implementation experiment. The specialized scan and the older gate interpreter have different costs.

![Speedup](speedup.png)

![Cross-over](crossover.png)

## What changes

- **List contraction** drops positions 3, 7922, then the rest of a stride-7919 sequence modulo n. Byte 255 denotes absence. **BST filter** changes each selected value x to 250 − x and retains values below 125 in traversal order. Both return a 30-bit polynomial fingerprint. A leaf computes the fingerprint and a power of 257 for concatenation. We measure the ordered result, without materializing a linked list or a filtered tree. This version replaces the original list’s randomized contraction schedule.
- **Local material** changes the third sphere’s color from 111 to 4 to 5. **Global light** changes illumination from 2 to 4 to 5. Orthographic rays use the [same geometry](../suite/cases.py) and one reflection. Fixed primary and reflected hits are encoded before timing. Every block reads the global control in the light experiment, including empty blocks. Only blocks containing the third sphere in either hit read the changing material in the local experiment. Both demand the sum of shaded intensities over the image. Blocks follow raster order.

## Measurement

Five sizes from 4,096 to 1,048,576 elements or pixels. All sizes divide evenly into each tested width. Each trial shuffles Fresh and the four widths with a seeded generator (39). Each replay starts a separate process, measures startup and 16 edits followed by their inverses in reverse order. Generation, reading inputs, process startup and printing are outside the timer. Fresh starts with the flat input. Incremental startup builds cells and named thunks and demands the root. Sequence edits copy and replace one block. Shading edits write one shared scalar. Both modes include the edit and demand. The [driver](run.py) checks each answer against a Python scan and at 4,096 also against the original circuit oracle.

Speedup uses the median of three paired Fresh / incremental time ratios over all 32 repairs. Brackets give the observed range. Cross-over compares pointwise medians of cumulative time including startup. Bold marks the shortest incremental total through edit 16 and separately every width tied for earliest sustained strict lead over Fresh through 32. A dash means no sustained lead. Widths are candidates, with no claim of global optimality. Each size has one edit history.

Measured 2026-12-29 on an Intel i7-1165G7, CPU 2, AC, powersave. Timing mode. Run from the repository root with the [plot dependencies](../README.md).

```sh
# Rust 1.91.1
cargo build --release --locked --example anderson_blocks
driver="$PWD/target/release/examples/anderson_blocks"
cd docs/anderson
(cd blocks && taskset -c 2 python3 -B run.py "$driver")
python3 -B plot_blocks.py > blocks/results.md
```

## Standing and batch boundaries

[Timings and ranges](standing.md) · [Raw samples](standing.csv) · [Replay](standing.py)

![Speedup](standing-speedup.png)
![Cross-over](standing-crossover.png)
![Speedup for 256 writes](standing-batches.png)

The single-edit comparison reuses the list and filter histories above at widths 1,024 and 4,096. All single-edit results are checked against the earlier samples. **Earlier DCG** (prior) uses those historical timings, including its own Fresh denominator. Its editor gets the old block from a cell. In the new comparison every editor retains the same flat byte array, updates it in place and publishes a copy of a modified block. Fresh needs only the flat array. Use the matched Direct / mode column for the effect of Standing. A ratio above one favors the mode. Each ratio is a median of three paired time ratios, so dividing two reported medians need not give the third.

- **Direct DCG** forces the root once after all writes. **Group** registers that same ordinary root with Standing, stabilizes once per batch and reads the observer. Registration includes initial demand.
- **Region** builds a fixed graph of block reductions and pairwise joins with one terminal Standing observation. Each write publishes a new block. Stabilize once after all writes, then read. The region and DCG share the reduction, tree shape and editor contract. They differ in scheduling, memory representation, equality checks and block access. This is a whole-policy comparison.
- **Per write** (eager) stabilizes the region on each write but returns only the final output. **Buffered** marks touched blocks in the editor, publishes each once in first-touch order and stabilizes the region once. The timer includes maintaining the touched set. This client-side optimization assumes no intervening observations or side effects. It does not add isolation or rollback.

For 16 and 256 writes per batch, fix width 1,024 and start at 16,384 elements. The first batch starts at index 3, the next at 7,922. Each successive start advances by 7,919 modulo n. Cluster walks adjacent positions. Spread strides by n divided by batch size. List edits toggle absence and filter edits replace x with 250 − x. At 1,048,576 also replay 256 writes at a single position, either assigning successive values (repeat) or toggling until the initial value returns (cancel). Undo every batch and every write in reverse order. We check the full-demand fingerprint against a flat Python calculation at startup and after every batch. Intermediate eager stabilizations are timed but their outputs are not inspected.

The same machine, compiler flags, CPU and timing definitions as above apply. Three trials per history shuffle the six policies using seed 3901. The cross-over figure shows the three matched single-edit policies and Fresh. The batch chart shows the five incremental policies. The tables include startup, both additional batch histories and timings through 16. One deterministic trace per configuration limits generalization. From docs/anderson with the same driver built above, run

```sh
(cd blocks && taskset -c 2 python3 -B standing.py "$driver")
python3 -B plot_standing.py > blocks/standing.md
```
