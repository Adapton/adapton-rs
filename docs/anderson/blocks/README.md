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
