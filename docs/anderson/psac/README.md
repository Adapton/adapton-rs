# One worker, two runtimes

The raw mode `direct` belongs to our driver. Interpret it with the port column. For `rs` it means Demand driven (DD), labeled Demanded. For `cpp` our client calls `psac_write` for each assignment to a block, then `psac_propagate` once per batch. PSAC++ calls this [change propagation](https://github.com/cmuparlay/psac/blob/2bb497ff29c227867228d4bedc7864af0fe06f52/README.md). The buffered editor is also our client code.

[Tables and ranges](results.md) · [Raw trials](samples.csv) · [C++](blocks.cpp) · [Rust](../../../adapton-bench/src/bin/anderson_blocks.rs) · [Runner](run.py)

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
cargo build --release --locked -p adapton-bench --bin anderson_blocks
driver="$PWD/target/release/anderson_blocks"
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

## First-use attribution

[All medians and ranges](first_use.md) · [Process samples](first_use.csv) · [Runner](first_use.py)

![First-use allocation and charged cross-over](first-use.png)

The 16-byte summary triggers indirect storage in [PSAC++ AnyMod](https://github.com/cmuparlay/psac/blob/2bb497ff29c227867228d4bedc7864af0fe06f52/include/psac/types.hpp#L222-L232).
The [indirect constructor](https://github.com/cmuparlay/psac/blob/2bb497ff29c227867228d4bedc7864af0fe06f52/include/psac/types.hpp#L172-L188)
uses Parlay p_malloc. Its first call initializes the [default allocator](https://github.com/cmuparlay/psac/blob/2bb497ff29c227867228d4bedc7864af0fe06f52/include/parlay/alloc.h#L194-L213).
Each small bucket [reserves and links lists](https://github.com/cmuparlay/psac/blob/2bb497ff29c227867228d4bedc7864af0fe06f52/include/parlay/block_allocator.h#L105-L141) for at least 16 hardware slots even on one scheduler worker. This explains why touching only the sequential and parallel node pools failed to prime the graph.

Three builds use unchanged pinned headers. Wide uses the original flags and two uint64_t fields. Matched keeps the wide summary and also defines DNDEBUG, the separate layout guard in this revision. Inline uses the matched flags and two uint32_t fields. Both fields are reduced modulo 2^30 and both builds widen before multiplication. The initial inline attempt with just NDEBUG failed the two-byte smoke test. On this compiler the inline wrapper occupied 32 bytes for a 24-byte slot. The driver now rejects incompatible inline size or alignment at compile time. Keep the build flags consistent across translation units. Compare matched with inline to isolate representation.

From docs/anderson with the same work directory and pinned source as above, in Bash:

```sh
flags=(-std=c++17 -O3 -DNDEBUG -DMCX16 -mcx16 -pthread -isystem "$work/psac/include")
for mode in wide matched inline; do
  extra=()
  if [ "$mode" != wide ]; then extra+=(-DDNDEBUG); fi
  if [ "$mode" = inline ]; then extra+=(-DINLINE_SUMMARY); fi
  g++ -DFIRST_USE "${extra[@]}" "${flags[@]}" psac/blocks.cpp -latomic -o "$work/first-$mode"
  g++ -DCHECK_WORK "${extra[@]}" "${flags[@]}" psac/blocks.cpp -latomic -o "$work/work-$mode"
  taskset -c 2 python3 -B psac/check_work.py "$work/work-$mode"
done
(cd psac && taskset -c 2 python3 -B first_use.py "$work/first-wide" "$work/first-matched" "$work/first-inline")
python3 -B plot_first_use.py > psac/first_use.md
```

Measured 29 December 2026 on AC, CPU 2, performance profile and energy preference, GCC 13.3.0, one worker and one Linux thread. List and filter use the single-edit histories above, 1,048,576 bytes, 1,024-byte blocks, 16 changes and 16 inverse edits. For each client, seven repetitions shuffle all 21 combinations of build and condition (seed 4002). Each uses a new process. Fresh scans the input. Cold runs the graph with no prelude. Other conditions first touch the two node pools, run a one-leaf graph, construct a single type-erased summary modifiable, run a two-leaf graph or initialize only Parlay’s default allocator. This last diagnostic uses an internal entry point of the pinned source.

Check every fingerprint against a sequential scan and the power field against 257 raised to the surviving length modulo 2^30. The separate CHECK_WORK runs compare propagation counts. Startup includes editor setup, eager graph evaluation, final read and any prelude. The phase bars stack individual medians. The table computes charged totals before taking medians. Cross-over uses pointwise cumulative medians against the same binary’s Fresh and includes collection after repairs. The lower figure uses matched and inline binaries. First lead and sustained lead are strict through edit 32.

Step zero carries initial phase fields, repeated for context on later rows. Times are ns. The minor fault counts surround the prelude and the input reset, editor setup and first graph result, respectively. Fresh has no graph phase. GNU time reports peak process RSS in KiB. Wall time includes launch, input, printing, teardown and the time wrapper. Neither is a measurement of graph storage alone. The result applies to the pinned Parlay allocator and this client, which first uses it for an intermediate summary. Costs outside the graph timer remain even for Fresh.

## One worker with inline PSAC++ summaries

[Five-trial tables and paired counts](inline.md) · [Raw observations](inline.csv)

Repeat the setup above through the first-use flags, using the same driver and pinned headers. From docs/anderson run

```bash
g++ -DINLINE_SUMMARY -DDNDEBUG "${flags[@]}" psac/blocks.cpp -latomic -o "$work/inline"
(cd psac && taskset -c 2 python3 -B run.py "$driver" "$work/inline" --inline)
python3 -B plot_psac.py --inline > psac/inline.md
```

29 December 2026, Intel i7-1165G7, AC performance profile, CPU 2, one worker, GCC 13.3.0 and rustc 1.91.1 locked release at b6f2e77. Five repetitions shuffle nine policies per cell with seed 4003. Each repeats the same edit history. C++ stores two 30-bit quantities in two 32-bit fields. Rust retains two 64-bit fields. All 77,220 answers matched the original histories. Use the matched first-use experiment above to isolate representation costs.

![Cross-over](inline-crossover.png)

At 1M both per-write PSAC++ and Standing Region recoup startup at edit one for both single-edit histories. Demanded does so at edit two.

![Speedup](inline-speedup.png)

Each curve uses its own language’s Fresh scan. Compare absolute repair times across clients.

![Batch repair](inline-batches.png)

At 1M the Standing block API beats the C++ editor in all five clustered trials for each workload. With spread writes PSAC++ wins all five list trials and Standing wins all five filter trials. These are fixed reductions and repeated timings of one history per cell.

## Cut and splice

[Sequential baselines, list contraction and scaling runs](STATIC.md)

[Measurements](splice.md) · [Raw rows](splice.csv) · [Generator](splice.py) · [C++ driver](splice.cpp) · [Demanded](../../../adapton-bench/src/bin/anderson_splice.rs)

We use the [upstream DynamicSequence](https://github.com/cmuparlay/psac/blob/2bb497ff29c227867228d4bedc7864af0fe06f52/include/psac/examples/listcontraction.hpp) and adapt its [shuffle of pieces](https://github.com/cmuparlay/psac/blob/2bb497ff29c227867228d4bedc7864af0fe06f52/benchmarks/bench_listcontraction.cpp#L231-L278). Three cuts break all three adjacencies between four pieces. Rejoin in shuffled order and query the inclusive prefix from the new head through the node ending at the original midpoint. Repeat 16 times, then undo in reverse order. Cuts fall on 4 KiB boundaries so both widths move identical bytes. The oracle reorders an array of original node IDs and sums their weights. Each size has one history. Five trials vary timing and policy order.

The unit of input size is bytes. At 1 MiB there are 1,024 or 256 nodes. Every node contains an immutable sequence of bytes. Fresh follows successor links and sums the prefix bytes. Walk maintains successor links and scans cached node sums. Demanded stores a successor thunk in each link cell and forces the chain to a fixed endpoint. Moving a piece rewires which thunk gets forced. No Standing graph is assumed. PSAC++ maintains a general range-sum structure via batch_split, batch_join and update, then calls query. The benchmark supplies the new head and changed links to everyone. This compares costs for one observation, with different supported query sets.

Startup includes building links or contraction, computing cached sums where applicable, and answering the first query. Edits include publishing links, repair, query and PSAC++ collection. Input generation, decoding, process launch and teardown are outside. Each process builds twice with distinct graphs. The second build can reuse allocator state. The constructor initializes randomness before we overwrite its coins with seed 4004. We did not isolate the first-use costs here.

![Speedup](splice-speedup.png)
![Cross-over](splice-crossover.png)

Reproduce from repo root with the pinned checkout and work directory above. Measured 29 December 2026 on AC performance profile, CPU 2, Intel i7-1165G7, rustc 1.91.1 locked release, GCC 13.3.0. Library base 9553a30. One Parlay worker, seed 4005 for policy order.

```bash
cargo build --release --locked -p adapton-bench --bin anderson_splice
driver="$PWD/target/release/anderson_splice"
cd docs/anderson
g++ -DDNDEBUG -std=c++17 -O3 -DNDEBUG -DMCX16 -mcx16 -pthread -isystem "$work/psac/include" psac/splice.cpp -latomic -o "$work/splice"
(cd psac && taskset -c 2 python3 -B splice.py "$driver" "$work/splice")
python3 -B plot_splice.py > psac/splice.md
```

## Ranges after a shuffle

[Both builds](ranges.md) · [Raw times](ranges.csv) · [Runner](splice.py) · [PSAC++ driver](splice.cpp) · [Demanded driver](../../../adapton-bench/src/bin/anderson_splice.rs)

Use the cut-and-splice build commands above on this revision. From docs/anderson run

```bash
(cd psac && taskset -c 2 python3 -B splice.py "$driver" "$work/splice" --ranges)
python3 -B plot_ranges.py > psac/ranges.md
```

At 1 MiB, reuse the original 16 shuffles and their inverses. After each shuffle and at startup, choose pairs of distinct 4 KiB boundaries uniformly with replacement across queries. Supply inclusive node IDs in current list order. Each count takes a prefix of the same query stream per step (seed 4006 plus step). Thus widths and policies see the same bytes, with independently selected ranges across steps. The runner checks every individual answer against an array oracle before recording the sum of answers for that step.

PSAC++ calls DynamicSequence::query on each range after one update per edit. Demanded uses one thunk per node for the suffix sum starting there. Subtract the suffix after the last requested node from the suffix at the first. The terminal suffix is zero. Fresh scans bytes. Walk adds cached node weights. Index traverses the edited list once to rebuild inclusive prefix sums by node ID, then subtracts two prefix sums and adds back the starting weight. Index and walk are specialized update/query controls. Index charges for its temporary table inside the timer.

Every timed step returns a vector of answers. Query generation, decoding, reserving the answer buffer, output and validation are outside. Startup includes computing any cached weights, graph construction and the initial query set. Later steps include link changes, propagation or rebuilding, all queries and measured PSAC++ collection. As before, build two independent graphs per process. Use one worker, CPU 2, AC performance profile on the i7-1165G7, rustc 1.91.1 release and GCC 13.3.0, same upstream commit and build flags as above. Measured 29 December 2026 with library base 3fdb277. Five trials shuffle policy order with seed 4007. They repeat the same history. This study varies query count at fixed input size.

![Step time](ranges-time.png)

![Speedup](ranges-speedup.png)

![Cross-over](ranges-crossover.png)

## BST splits and inverse merges

[Trials](bst.csv) · [Tables and capacity choices](bst.md) · [Runner](bst.py) · [C++](bst.cpp) · [Rust](../../../adapton-bench/src/bin/anderson_bst.rs)

The [PSAC++ dynamic BST benchmark](https://github.com/cmuparlay/psac/blob/2bb497ff29c227867228d4bedc7864af0fe06f52/benchmarks/bench_bst_mapreduce.cpp) inserts batches and propagates map-reduce. We use its [Bst implementation](https://github.com/cmuparlay/psac/blob/2bb497ff29c227867228d4bedc7864af0fe06f52/include/psac/examples/bst.hpp) with integer keys as values and ask for the sum of their squares. This inexpensive aggregate can also be maintained by adding or subtracting the contribution of each changed key. It differs from the original string edit-distance minimum.

Start with n = 2^h − 1 even keys from 2 through 2n. Each full leaf has capacity 2^d − 1. Pick one absent odd key per selected leaf at the largest tested capacity, so all smaller capacities also receive at most one insertion per original leaf. Sorted batches are identical across policies and widths for each size and batch count. Each of 16 insertion steps creates a new fork and two children per key. Undo the batches in reverse order. There are no rotations or arbitrary deletions in this workload.

- PSAC++ calls upstream batch_insert and mapreduce. The pinned Bst has no public erase operation. Our driver follows separators to the original leaf depth, joins the two children around the pivot, erases the key and writes a new leaf with the upstream tree builder. This extension only undoes isolated splits. The root remains internal throughout. Call psac_propagate once per batch and include measured collection.
- Demanded stores a leaf or a fork in a cell with a reduction thunk. At a split the thunk starts forcing two new children. At a merge it reads the replacement leaf. Names are fresh for newly created nodes. The batch publishes changes sequentially and forces the root once.
- std::set uses sorted hinted insertions at startup. BTreeSet collects the sorted input. Both maintain the total alongside the set and check membership changes. A set alone does not supply this aggregate.
- Fresh edits a sorted contiguous vector and recomputes the sum over all keys. It reserves space for the planned inserts at startup. Time includes shifting elements, once per changed key, so batch ratios include this representation cost.

Each process builds twice. Startup charges constructing the representation from sorted input and producing the first result. Step time includes updates and observing the new total. Timers exclude generating and decoding keys, output, final traversal and teardown. The two graph drivers verify the full in-order key sequence after all inverse merges. The runner checks every result against the closed-form initial sum plus signed deltas. All totals fit in 64 bits.

At 1,048,575 initial keys we sweep eight capacities for singles and six for batches of 16. The latter stop at 4,095 because 256 isolated splits require at least 256 original leaves. Smaller sizes use 31, 127 and 511. Capacity 127 is the common plot setting. Tuned curves select the lowest median cumulative time through step 32 for each graph on the same trials. Treat this as descriptive. The tables independently select the earliest sustained lead against each language’s Fresh. A dash means no sustained lead by step 32.

![Speedup](bst-speedup.png)
![Cross-over](bst-crossover.png)
![Leaf capacity](bst-width.png)
![Cross-over at lowest observed totals](bst-tuned-crossover.png)

Measured 29 December 2026, Intel i7-1165G7, AC performance profile, CPU 2, one Parlay worker, rustc 1.91.1 locked release, GCC 13.3.0. Rust library base 4acb4b7, PSAC++ 2bb497ff. Five repetitions of one history per case, seeded with 4008 + n + batch size. Seed 4009 shuffles policy order within each repetition. Use the pinned checkout and work directory above. From repository root run

```bash
cargo build --release --locked -p adapton-bench --bin anderson_bst
driver="$PWD/target/release/anderson_bst"
cd docs/anderson
g++ -DDNDEBUG -std=c++17 -O3 -DNDEBUG -DMCX16 -mcx16 -pthread -isystem "$work/psac/include" psac/bst.cpp -latomic -o "$work/bst"
(cd psac && taskset -c 2 python3 -B bst.py "$driver" "$work/bst")
python3 -B plot_bst.py > psac/bst.md
```

We repeated the entire sweep because system load varied during the [first sweep](bst-first.md) ([raw data](bst-first.csv)). The plots and main tables use the repeat. Both use the same seed and each has five trials. The first sweep’s tables can be reproduced by supplying bst-first.csv as the optional argument to plot_bst.py. Both sweeps used a shared machine. Exact width rankings can change, especially for close timings.

## Component roots after cuts and links

[Tables](roots.md) · [Head-to-head trials](roots.csv) · [Matched comb trials](roots-controls.csv) · [Generator and oracle](roots.py) · [C++](roots.cpp) · [Demanded](../../../adapton-bench/src/bin/anderson_roots.rs)

Daniel Anderson’s [dissertation](https://csd-web-01.andrew.cmu.edu/sites/default/files/phd-thesis/CMU-CS-23-120.pdf) motivates this structural experiment. The [upstream driver](https://github.com/cmuparlay/psac/blob/2bb497ff29c227867228d4bedc7864af0fe06f52/benchmarks/bench_treecontraction.cpp) cuts and reconnects pieces. We keep eight components and swap two equal-depth subtrees at a time. The pinned [DynamicTree](https://github.com/cmuparlay/psac/blob/2bb497ff29c227867228d4bedc7864af0fe06f52/include/psac/examples/treecontraction.hpp) supports find_rep. Its path and subtree aggregates are commented out.

Each forest contains either eight combs (one pendant per spine vertex) or eight shallow binary heaps. Start with one designated tip per component. Pick two of these tips and walk up the same number of edges from each. Cut both incoming edges, exchange the parents and link. The two selected tips trade components. Repeat 16 times, then undo in reverse order. Each observation queries all eight tips, optionally adding 248 other leaves fixed for the session. The Python oracle labels descendants from every root, checks forest coverage, degree, changed tips and exact restoration, then compares every returned ID before recording a position-weighted sum. The two query counts share all edits.

- PSAC++ uses the original degree-two DynamicTree, batch_cut, batch_link, one update per swap and find_rep per query. The constructor samples coins before we set the contraction seed to 4010. Measured collection is included. The graph covers the entire forest. The per-vertex, per-round allocation was the reason to stop this comparison at 65,536 vertices.
- Fresh in each language keeps a parent array and walks to the root for each query.
- Demanded jumps use cells for parent links. A deterministic rank from the vertex ID sets cluster boundaries. At base rank 4 or 8 the thunk follows links until it finds a vertex of sufficient rank or a root. Higher levels memoize sequences of lower-level jumps. Rank 33 stops only at a root. This computes demanded ancestor paths and does not maintain the upstream contraction.
- Demanded comb is a specialized rake and compress calculation. Rake each immutable pendant into its spine vertex. For each depth, an eight-entry map identifies which spine contains each parent. Compress consecutive layers by composing these maps. The swap changes two entries at one depth. Publish one changed block and force the summaries needed for each requested prefix, walking the residual partial block directly. The hierarchy has fixed boundaries and assumes equal-depth swaps. We test 16, 64 and 256 layers per block.

![Speedup over fresh parent walks](roots-speedup.png)
![Cross-over against fresh parent walks](roots-crossover.png)

The separate comb sweep uses 64 layers per block through 1,048,576 vertices. Rebuild and manual repair use a flat array with the same composition, query traversal and block partition as Demanded. Rebuild recomputes every block and join from the updated layers. Manual repair recomputes just the changed block and its ancestors. Both reuse the allocated array. Demanded uses its trace to discover affected summaries. The denominator in each plotted speedup is the repair policy’s time. The numerator is the rebuild time. The parent walk is included in the tables.

![Speedup over full contraction rebuild](roots-control-speedup.png)
![Cross-over against full contraction rebuild](roots-control-crossover.png)

For each policy a new process starts from an initial parent array. Startup includes representation construction and the initial queries. Each subsequent step includes changing the representation, repair and all queries. Timers exclude edit selection, decoding, output, checking and teardown. Five repetitions of one history per size and shape. Seeds 4011 + vertex count for swaps and 4012 + vertex count for extra leaves. Execution order shuffled with 4013 and 4014. Measured 29 December 2026 on AC performance profile, Intel i7-1165G7 CPU 2, one Parlay worker, GCC 13.3.0, rustc 1.91.1, library base e951e55 and PSAC++ 2bb497ff. From repo root using the pinned checkout above run

```bash
cargo build --release --locked -p adapton-bench --bin anderson_roots
driver="$PWD/target/release/anderson_roots"
cd docs/anderson
g++ -DDNDEBUG -std=c++17 -O3 -DNDEBUG -DMCX16 -mcx16 -pthread -isystem "$work/psac/include" psac/roots.cpp -latomic -o "$work/roots"
(cd psac && taskset -c 2 python3 -B roots.py "$driver" "$work/roots")
(cd psac && taskset -c 2 python3 -B roots.py "$driver" --controls)
python3 -B plot_roots.py > psac/roots.md
```

## Unequal-depth rake and compress

[32 swaps and work counts](rake.md) · [256 swaps](rake-long.md) · [Short trials](rake.csv) · [Long trials](rake-long.csv) · [Counts](rake-work.csv) · [Rust](../../../adapton-bench/src/bin/anderson_rake.rs) · [C++](roots.cpp) · [Oracle](rake.py)

The [PSAC++ implementation](https://github.com/cmuparlay/psac/blob/2bb497ff29c227867228d4bedc7864af0fe06f52/include/psac/examples/treecontraction.hpp#L378-L420) associated with Daniel Anderson’s [dissertation](https://csd-web-01.andrew.cmu.edu/sites/default/files/phd-thesis/CMU-CS-23-120.pdf) supplies the transition rule. Both drivers use the same 31-bit mask each round. Parity of the masked vertex ID determines its coin. A non-root leaf rakes into its parent. A root with no children finishes. A unary non-root vertex compresses when its child has children, the vertex flips heads and its parent flips tails. Surviving neighbors bypass it in the next round.

The Rust kernel derives each next vertex from the previous round’s neighborhood. Demanded names the computation by vertex and round. A second memoized result records the round and parent when that vertex leaves. A root query follows those recorded parents. The flat Rust rebuild runs the same transition on every live vertex, keeps a dense list of survivors and records the exits for the same lookup. PSAC++ propagates over the forest and calls find_rep. Rust and C++ walks follow parent links directly. The Rust walk uses the shared parent and child representation. The C++ walk keeps just parents.

Start with eight combs or eight binary heaps. Choose two designated tips from distinct components. Select ancestors at different nonzero depths on their paths, allowing the tips themselves. Exchange parents with two cuts and two links. The components can change height and size. Each block performs 16 swaps, then their inverses. The long sweep extends the first block with seven further blocks using the continuing random stream. Queries name the eight tips or those tips plus 248 fixed additional vertices. Each swap must exchange exactly two designated tips’ roots. The generator checks complete forest coverage, binary degree and final restoration. The supported edit history consists of paired swaps within rooted binary forests. There is no public general link-cut interface in this example.

Every returned root is checked against a traversal from all eight roots before recording a weighted sum. The separate audit at 512, 2,048 and 4,096 vertices demands all exits at startup and after every swap. For each of the 439,296 vertex observations it compares both Rust implementations with the PSAC++ removal round D and parent at D. These extra demands are excluded from timings. The work build counts calls to the Rust transition on a live vertex. It excludes memo hits, graph maintenance, absent states and root lookup. Work figures are counts, not time estimates.

![Speedup against the same Rust rebuild](rake-speedup.png)
![Speedup against parent walks](rake-walk-speedup.png)
![Cross-over](rake-crossover.png)
![Cross-over through 256 swaps](rake-long-crossover.png)

Measured 30 December 2026, Intel i7-1165G7 CPU 2, AC performance profile, one Parlay worker, GCC 13.3.0 and rustc 1.91.1 locked release. Library base bdfea9b, PSAC++ 2bb497ff. Five shuffled trials repeat the same history per case. Seeds 4015, 4016 and 4017 plus vertex count select edits, extra queries and masks. Seeds 4018 and 4019 shuffle short and long execution order. Host load varied. Compare policies within each sweep. Startup includes representation construction and initial queries. Each step includes publishing changed edges, propagation, queries and measured PSAC++ collection. Exclude input generation, decoding, output, checking and teardown. Each process builds once. From repo root with the pinned checkout above run

```bash
cargo build --release --locked -p adapton-bench --bin anderson_rake
driver="$PWD/target/release/anderson_rake"
ADAPTON_COUNT_ROUNDS=1 cargo build --release --locked -p adapton-bench --bin anderson_rake --target-dir "$work/count"
cd docs/anderson
g++ -DDNDEBUG -std=c++17 -O3 -DNDEBUG -DMCX16 -mcx16 -pthread -isystem "$work/psac/include" psac/roots.cpp -latomic -o "$work/rake"
(cd psac && taskset -c 2 python3 -B rake.py "$driver" "$work/rake" --audit)
(cd psac && taskset -c 2 python3 -B rake.py "$driver" "$work/rake")
(cd psac && taskset -c 2 python3 -B rake.py "$driver" "$work/rake" --long)
(cd psac && taskset -c 2 python3 -B rake.py "$work/count/release/anderson_rake" --work)
python3 -B plot_rake.py > psac/rake.md
python3 -B plot_rake.py --long > psac/rake-long.md
```
