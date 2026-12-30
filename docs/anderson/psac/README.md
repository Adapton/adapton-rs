# One worker, two runtimes

The raw mode `direct` belongs to our driver. Interpret it with the port column. For `rs` it means Demand driven (DD), labeled Demanded. For `cpp` our client calls `psac_write` for each assignment to a block, then `psac_propagate` once per batch. PSAC++ calls this [change propagation](https://github.com/cmuparlay/psac/blob/2bb497ff29c227867228d4bedc7864af0fe06f52/README.md). The buffered editor is also our client code.

[Tables and ranges](results.md) · [Raw trials](samples.csv) · [C++](blocks.cpp) · [Rust](../../../examples/anderson_blocks.rs) · [Runner](run.py)

Daniel Anderson’s [dissertation](https://csd-web-01.andrew.cmu.edu/sites/default/files/phd-thesis/CMU-CS-23-120.pdf), §10.6, points to [PSAC++](https://github.com/cmuparlay/psac/tree/2bb497ff29c227867228d4bedc7864af0fe06f52). We run the [bundled scheduler](https://github.com/cmuparlay/psac/blob/2bb497ff29c227867228d4bedc7864af0fe06f52/include/parlay/scheduler.h#L232-L245) with PARLAY_NUM_THREADS=1. The executable checks the worker count and Linux thread count. It retains psac_par. Its [PNode](https://github.com/cmuparlay/psac/blob/2bb497ff29c227867228d4bedc7864af0fe06f52/include/psac/types.hpp#L491-L502) skips clean branches during change propagation.

## Matched client

A new PSAC++ client mirrors the [Adapton block benchmark](../blocks/README.md). These are the two adapted reductions. The original C++ list benchmark shuffles linked pieces and the BST benchmark inserts keys. Here both clients have a fixed balanced tree, 1,024 bytes per block and a 30-bit base-257 ordered fingerprint. List toggles membership using byte 255. Filter replaces x with 250 − x and retains bytes below 125. The first two single edits touch positions 3 and 7,922 modulo n. Batch histories start there and write 256 consecutive or uniformly spaced positions per demand. Width stays fixed. Input sizes are binary multiples through 1,048,576 elements.

- Fresh scans the updated flat array in each language.
- The PSAC++ client and Adapton’s Demanded policy publish a block per write. PSAC++ calls psac_propagate once. Adapton forces the root once. Region uses a fixed Standing graph and one terminal demand.
- PSAC++ + buffer uses our C++ editor matching the Standing block API. Both own an extra copy of the input, validate a batch, track blocks in first-touch order and publish one complete snapshot per touched block. The separate buffered rows implement this by hand without the extra copy or validation. The C++ editor is local benchmark code.
- Scripts prepare assignments outside timing. Each run builds its own graph and demands the first answer, then measures 16 batches and their inverses. We include writes, publication, propagation and reading the output. We separately time PSAC++ garbage collection after each repair and add that elapsed time to the primary results. The raw ns field excludes it. Rust has no separate collector call. Parsing, worker initialization, process launch, resetting the editor session between runs, final graph teardown, printing and oracle checks are outside timing.

![Speedup](speedup.png)

Above one, the median paired ratio of Fresh time to repair time favors reuse. Each implementation uses its own Fresh denominator. Compare absolute times to compare implementations.

![Repair time](batches.png)

Median of trial means across all 32 repairs, second run. Spread touches many more blocks than cluster. Dashed curves are C++.

![Cross-over](crossover.png)

The two panels per client include startup at edit zero. Compare PSAC++ with C++ Fresh, and Demanded and Region with Rust Fresh. Cross-over is the first strict lead in pointwise median cumulative time sustained through edit 32. First and second runs occur in one process with new graphs. Neither run reuses the previous graph. The second can reuse runtime initialization and allocator state. At 1M, PSAC++ direct first build took about 44 ms and had no sustained lead on single edits within 32. The second build crossed at edit 1 in both clients. This comparison does not isolate the source of the first-use cost.

## Does the parallel structure participate in repair?

A separate CHECK_WORK build counts leaf evaluations and internal joins, excluding timing claims. On 1,024 initially zero-filled blocks, construction visited 1,024 leaves and 1,023 joins. Editing two bytes in the same block visited 1 leaf and 10 joins. Adjacent blocks visited 2 and 10. Blocks in opposite halves visited 2 and 19. Writing then restoring the first byte before propagating visited 1 leaf and 0 joins. The reader reran, but its result was unchanged.

## Reproduce

Measured 2026-12-29, i7-1165G7 on AC, powersave, CPU 2, Rust 1.91.1 release, GCC 13.3.0 C++17 with the system allocator. This standalone client uses PSAC++ headers directly. Upstream CMake requests jemalloc, which was unavailable here. Single host, one deterministic trace per setting, three shuffled trials (seed 3903), two builds per process. The compiler, allocator, value representation and runtime differ. These results characterize this pairing.

From the repository root, with the parent study’s plot dependencies and an unused temporary directory, run

```sh
work=$(mktemp -d)
git clone https://github.com/cmuparlay/psac.git "$work/psac"
git -C "$work/psac" checkout 2bb497ff29c227867228d4bedc7864af0fe06f52
cargo build --release --locked --example anderson_blocks
driver="$PWD/target/release/examples/anderson_blocks"
cd docs/anderson
g++ -std=c++17 -O3 -DNDEBUG -DMCX16 -mcx16 -pthread -isystem "$work/psac/include" psac/blocks.cpp -latomic -o "$work/blocks"
g++ -DCHECK_WORK -std=c++17 -O3 -DNDEBUG -DMCX16 -mcx16 -pthread -isystem "$work/psac/include" psac/blocks.cpp -latomic -o "$work/check"
taskset -c 2 python3 -B psac/check_work.py "$work/check"
(cd psac && taskset -c 2 python3 -B run.py "$driver" "$work/blocks")
python3 -B plot_psac.py > psac/results.md
```

## First use

Rebuild both drivers as above. From docs/anderson run

```
(cd psac && taskset -c 2 python3 -B prime.py "$driver" "$work/blocks")
python3 -B plot_prime.py > psac/prime.md
```

The follow-up uses rustc 1.91.1 release and g++ 13.3 with the flags above,
CPU 2 on AC with powersave, one Parlay worker. Each of five trials alternates
system and cold/tiny order. Each condition gets a separate process.
List and filter replay the single-edit oracle. d1, d128 and d256 reuse
the changing histories from touch.py, 256 writes per demand and 1, 128
or 256 distinct blocks. Both publish once per touched block. Each trace
has 16 forward and 16 inverse batches at 1,048,576 bytes and width 1024.
Every answer must match, including the initial fingerprint.

Cold starts at editor construction. Tiny first builds, checks and drops
a two-leaf graph over ab. Pool separately allocates and frees one SNode
and PNode through Parlay. This samples only two allocators. Remaining
initialization and eager first evaluation are inside graph construction.
Read is the final value access including clock overhead. Parsing, runtime
selection, process launch and final teardown are outside the timer.
CSV repeats initial phase fields in ns for context. Fresh has no graph
phases. Region has no separate collection pass. Repair excludes GC in
the phase table. Cross-over is the first strict lead over that system’s
Fresh at every remaining prefix, comparing pointwise median totals
including collection. Charged adds pre once per trial before the median.
