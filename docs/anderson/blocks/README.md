# Sequence, filter and shading chunks

**Demand driven (DD)** is the most direct use of Adapton’s API. Publish input changes, then explicitly force the root when its value is needed. The dynamic computation graph (DCG) repairs the dependencies on demand. **Demanded** is the short plot and table label. In Adapton driver arguments, source code and raw CSV rows, `direct` means this same DD policy. Preserve that identifier for replay. Group uses the same ordinary graph with a registered Standing observation.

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
cargo build --release --locked -p adapton-bench --bin anderson_blocks
driver="$PWD/target/release/anderson_blocks"
cd docs/anderson
(cd blocks && taskset -c 2 python3 -B run.py "$driver")
python3 -B plot_blocks.py > blocks/results.md
```

## Standing and batch boundaries

[Timings and ranges](standing.md) · [Raw samples](standing.csv) · [Replay](standing.py)

![Speedup](standing-speedup.png)
![Cross-over](standing-crossover.png)
![Speedup for 256 writes](standing-batches.png)

The single-edit comparison reuses the list and filter histories above at widths 1,024 and 4,096. All single-edit results are checked against the earlier samples. **Earlier DCG** (prior) uses those historical timings, including its own Fresh denominator. Its editor gets the old block from a cell. In the new comparison every editor retains the same flat byte array, updates it in place and publishes a copy of a modified block. Fresh needs only the flat array. Use the matched Demanded / mode column for the effect of Standing. A ratio above one favors the mode. Each ratio is a median of three paired time ratios, so dividing two reported medians need not give the third.

- **Demanded** forces the root once after all writes. **Group** registers that same ordinary root with Standing, stabilizes once per batch and reads the observer. Registration includes initial demand.
- **Region** builds a fixed graph of block reductions and pairwise joins with one terminal Standing observation. Each write publishes a new block. Stabilize once after all writes, then read. The region and DCG share the reduction, tree shape and editor contract. They differ in scheduling, memory representation, equality checks and block access. This is a whole-policy comparison.
- **Per write** (eager) stabilizes the region on each write but returns only the final output. **Buffered** marks touched blocks in the editor, publishes each once in first-touch order and stabilizes the region once. The timer includes maintaining the touched set. This client-side optimization assumes no intervening observations or side effects. It does not add isolation or rollback.

For 16 and 256 writes per batch, fix width 1,024 and start at 16,384 elements. The first batch starts at index 3, the next at 7,922. Each successive start advances by 7,919 modulo n. Cluster walks adjacent positions. Spread strides by n divided by batch size. List edits toggle absence and filter edits replace x with 250 − x. At 1,048,576 also replay 256 writes at a single position, either assigning successive values (repeat) or toggling until the initial value returns (cancel). Undo every batch and every write in reverse order. We check the full-demand fingerprint against a flat Python calculation at startup and after every batch. Intermediate eager stabilizations are timed but their outputs are not inspected.

The same machine, compiler flags, CPU and timing definitions as above apply. Three trials per history shuffle the six policies using seed 3901. The cross-over figure shows the three matched single-edit policies and Fresh. The batch chart shows the five incremental policies. The tables include startup, both additional batch histories and timings through 16. One deterministic trace per configuration limits generalization. From docs/anderson with the same driver built above, run

```sh
(cd blocks && taskset -c 2 python3 -B standing.py "$driver")
python3 -B plot_standing.py > blocks/standing.md
```

## Byte-block publisher prototype

[Matched tables](publisher.md) · [Timed samples](publisher.csv) · [History example](publication.json) · [History check](publisher.py)

![Speedup](publisher-speedup.png)
![Cross-over](publisher-crossover.png)
![Speedup with 256 writes per batch](publisher-batches.png)

In this distinct replay, Block API (adapter) owns an editor copy and private Standing inputs. Build it before sealing the region. Wire the read-only leaves into the same binary reduction. Submit a slice or array of byte assignments, stabilize once, then read. An earlier read can perform pending repairs. Use separate calls when an intermediate result matters. No rollback or isolation is provided. The first invalid index rejects the entire list before editing. A trailing short block is valid. Only touched blocks are published, including blocks whose final bytes equal their initial contents.

The five policies are Fresh, Demanded, Region, Buffered and Block API. Region submits every block write and stabilizes once. Buffered is the hand-written first-touch loop. Reuse the Standing traces above with shuffle seed 3902. Preparation of typed assignments is outside timing. API startup includes copying the flat editor input. The other incremental clients reuse the supplied flat input. Timing includes validation, collecting touched blocks, copying, publication, stabilization and demand. Ratios use the paired three-trial median, with the range shown for Fresh speedup. An API ratio above one in the opening table favors the API. This sweep does not measure peak space. History is off during timing.

### Reading History

With History enabled, the optional top-level `standing` array is a side log. It preserves call order without advancing engine meta-time or changing checkpoint indices. The array is omitted from JSON when empty. Clients constructing the native history record explicitly must account for its new field. Reset starts a new log. Separate runs can have different meta-times because the ports allocate clocks at different points.

* `create` records length and width. The one-based ordinal of that entry is the writer ID. The region ID is its first writer’s ID. IDs are local to a history.
* `publish` records all zero-based positions in order, first-touch block IDs and the submitted blocks whose bytes were unchanged relative to the previous publication. A repeated position and a canceled edit are visible without logging the byte values. An empty call still produces an entry. The log describes submissions, not downstream execution counts.
* `reject` records the offending index, an unsealed writer in OCaml, or a foreign region in Rust (region zero if the target has no writers). Engine misuse such as stale sessions may fail before logging.
* `stabilize` and `value` mark explicit demand on the tracked terminal region. `read` denotes a region read from an ordinary consumer. A cached outer force need not reach the region. This log does not instrument unrelated Standing groups or arbitrary writes. Ordinary engine history can separately contain printed values.

From docs/anderson using the same release driver as above, run

```sh
(cd blocks && taskset -c 2 python3 -B standing.py "$driver" --publisher)
python3 -B plot_standing.py --publisher > blocks/publisher.md
(cd blocks && python3 -B publisher.py "$driver" > publication.json)
```

The last command uses History on a separate tiny replay and removes meta-times only after checking their order. Both native test suites also cover rejected edits, saved snapshots, two writers, an early ordinary read and 29,860 two-batch histories against a direct byte array.

## Secondary demand

[Matched trials and counts](demand.md) · [Raw rows](demand.csv) · [Driver](demand.py)

The primary result covers the entire input. Secondary demand means reading the left-half result as well. The two charts use identical samples, with a different numerator in each.

![Fresh recomputation time divided by policy repair time](demand-fresh.png)

![Demanded repair time divided by policy repair time](demand.png)

Always demand the whole ordered fingerprint. After that, ask for its left half every edit, every eighth edit or only after the final undo. Period 32 covers the last case. Width is 1,024 and input sizes run from 16,384 to 1,048,576. Alternate between halves with offsets (7,919 × t + 3) modulo half the length. The first two edits touch 3 and n/2 + 7,922. Use the same list and filter assignments as above. Undo the 16 edits in reverse. Demanded and Group force the already shared left subtree on request. Group registers only the whole result. Region retains the left summary in a bundled output. Rust has no separate pair in this test. OCaml also runs Standing.pair, which scans the selected dependency set to refresh each export. Its roots can be forced separately.

The runner checks both outputs against half scans after each edit. A missing demand is encoded as −1. Five trials per client shuffle schedules and policies together with seed 4101. A sixth replay counts executed leaves and binary joins, omitting elapsed times. Fresh scans the two halves and combines their summaries. OCaml Fresh also copies both slices. The Demanded comparison uses an already incremental baseline. Both comparisons exclude startup. Width, demand and edit schedule match within each ratio. Startup includes constructing and demanding the whole root. Each timed edit includes publishing a snapshot, refreshing the whole answer and reading any requested second view. Timings use the same release setup and pinned CPU above on 29 December under variable machine load. Compare within this replay.

From docs/anderson with the same driver, run

```sh
(cd blocks && taskset -c 2 python3 -B demand.py "$driver")
python3 -B plot_demand.py > blocks/demand.md
```

### Performance profile replay

[Tables](performance.md) · [Samples](performance.csv) · [Fresh comparison](performance-fresh.png) · [Demanded comparison](performance.png)

On 29 December 2026 the same driver ran again on AC, CPU 2, with powerprofilesctl reporting performance, intel_pstate governor powersave and energy preference performance. Rust 1.91.1 release ran first, OCaml 5.4.1 with Dune release second. Each replay reproduced every non-timing field. Machine load varied between runs. The earlier profile was not controlled as one arm of a paired experiment.

To reproduce, run the demand.py command above in a fresh output directory with absolute script and driver paths. Copy its demand.csv to blocks/performance.csv and run `python3 -B plot_demand.py --performance > blocks/performance.md` from docs/anderson.

## Distinct blocks touched

[Tables](touch.md) · [Raw samples](touch.csv) · [Generator](touch.py)

![Time versus touched blocks](touch.png)

Hold the list fingerprint, whole demand, n = 1,048,576, width 1,024 and 256 assignments per batch fixed. At each power of two d from 1 to 256, sample d different blocks and one position in each. Cycle through these positions in the sampled order. In change, the last write to each position differs from the old value. In restore, it restores the old value. At d = 256 restore is necessarily a single unchanged assignment per position. Invert all 16 batches in reverse order. Seeds 42000–42004 select positions and values. Seed 4201 shuffles the policy order. Each fresh process checks 33 answers against a positional polynomial oracle. The first seed also checks the forward endpoint by scanning all bytes.

Each point uses five matched histories. Region publishes on every assignment. Buffered and adapter submit one snapshot per distinct block. Submitted counts and payload bytes are computed from the addresses and policy, excluding runtime copies and construction. Peak memory is the maximum resident size of the whole driver process measured with GNU time, including input and argument parsing. The repeated RSS field is one observation per process. Total includes startup through edit 16. Repair divides summed post-startup time by 32. Wins count strict paired leads out of five. Use the same pinned release setup as above. Timing excludes generating and parsing edits. From docs/anderson run

```sh
(cd blocks && taskset -c 2 python3 -B touch.py "$driver")
python3 -B plot_touch.py > blocks/touch.md
```

## Selective demand

[Trials, first and sustained leads, memory, counts and independent repeat](selective.md) · [Main samples](selective.csv) · [Endpoint repeat](selective-confirm.csv) · [Replay](selective.py)

![Gain over Demanded by share read](selective-gain.png)
![Speedup over Fresh by input size](selective-speedup.png)
![Cumulative elapsed time](selective-crossover.png)

Split the list or filter input into 100 disjoint trees with 1, 2, 4 or 10 leaves each. Each leaf holds 1,024 bytes. Return an ordered vector of 30-bit fingerprints for 1, 5, 10, 25, 50 or 100 trees. There is no global reduction. Fixed starts at tree 0. Moving switches between start 0 and start 50 every four edits, wrapping at 100. At full visibility this rotates the answer order. The two windows are disjoint for all lower shares. Demand zero uses start 0.

Input byte i is (37i + 23) modulo 251. In order, edit trees 0, 50, 1, 51, 4, 54, 9, 59, 24, 74, 49, 99, 0, 50, 1, 51. For zero-based step t the local offset is (7919t + 3) modulo tree length. The first edits therefore hit byte 3 and tree 50 at offset 7922 modulo its length. List writes 255, removing that element. Filter switches membership by replacing a byte below 125 with 250 and any other byte with 0. Undo in reverse. The oracle independently scans each edited subtree, saves the full reference vector and checks every requested component at startup and after each edit. The schedule favors low-index roots in both halves. The percentages describe requested outputs, not random edit probabilities.

- Fresh scans only requested trees. Input preparation and answer storage allocation precede timing. Rust slices the input, OCaml prepares 100 byte arrays for all policies.
- Demanded (`direct`) constructs all 100 ordinary trees and forces only requested roots. Group (all) registers all 100, stabilizes after each edit and reads the requested outputs. Group (visible) registers only the requested prefix, available for fixed windows. Both Groups construct the same trees as Demanded.
- Region builds and observes 100 independent fixed regions. Only the tree receiving a write can be dirty. Region settles that tree immediately. Region on read (`deferred`) leaves it pending until a value request settles it. Both pay for all initial observations. No new API is needed.

Use the release drivers above with GNU time, CPU 2, AC, performance profile and performance energy preference (intel_pstate powersave governor). Measured 29 December 2026, rustc 1.91.1 and OCaml 5.4.1, Dune 3.25. Trial order shuffles policies using seed 4102. Five process trials per cell precede a separate counting replay (trial 5, zero elapsed fields). The confirmation repeats only the largest size at 100% then 1%, seed 4103. The main sweep ran Rust then OCaml, the confirmation in reverse order. Load varied. Compare paired ratios within runs.

Repair includes the edit, publication, any stabilization and filling the result vector. Step zero includes graph construction and the first request. Exclude printing and process launch. Report median paired time ratios over steps 1–32. The first and sustained strict leads use pointwise medians of cumulative times versus Fresh through step 32. GNU time peak RSS is a process high-water mark including runtime and I/O, recorded once per timed trial. The tables report median MiB. Dependency reads count one input per executed leaf and two children per executed join. This measures kernel work, excluding internal validation, registration scans and cached root lookups. A first visit to a previously hidden tree can include its initial reductions.

From docs/anderson, with the absolute driver path in `driver`, run

```sh
(cd blocks && taskset -c 2 python3 -B selective.py "$driver")
(cd blocks && taskset -c 2 python3 -B selective.py "$driver" --confirm)
python3 -B plot_selective.py > blocks/selective.md
```

## When does buffering repay startup?

[All cumulative times, first and sustained leads, width choices and copy control](session.md) · [Compressed samples](session.csv.gz) · [Driver and oracle](session.py)

![Cumulative Region time divided by API time](session-gain.png)
![Cumulative cost including startup](session-crossover.png)

Measure the ordered list fingerprint over 1,048,576 bytes. Every batch has 256 writes and one whole-input observation. Each session contains 512 changing batches followed by their exact inverses. Read the same session at prefixes 16, 64, 256 and 1,024. These are nested prefixes. The first 16 batches come from a new generator, so use the paired controls from this run.

For each of five seeds 42100–42104, select 1, 16, 128 or 256 distinct 4 KiB buckets per batch. Pick one address inside each bucket and cycle through those addresses. Each new byte differs from the value at batch start. The first two assignments revisit the same byte at one bucket and visit different buckets otherwise. The 4 KiB spacing guarantees the same number of touched blocks at widths 256, 1,024 and 4,096 bytes. It excludes closely packed multi-address histories. Order matters. The final write to each address determines the observation.

- Region publishes all 256 writes, then stabilizes once. API validates the batch, edits a private copy and publishes one snapshot per touched block. It also stabilizes once.
- Hand uses the existing flat editor input. Hand + copy adds one timed private input copy before building the same hand-buffered graph. Compare the startup times in paired trials. This estimates the cost in this control, including allocation effects. It does not establish a safe way to remove the API’s private storage.
- Fresh applies the same writes and scans the updated flat input. Width 0 in the data identifies the shared Fresh trial for a given seed and layout. The scan does not depend on width.

The independent positional polynomial updates the reference for each changed address. A full scan verifies the forward endpoint. Reversal must reproduce the forward answers in reverse order. All 1,025 observations in every process must match. The small wire-format test also compares each answer against a full scan and the original argument-based invocation.

The `session-` command reads N initial bytes followed by little-endian unsigned 32-bit assignments on stdin, position in the upper 24 bits and value in the lower 8. This avoids command-line length limits. Decoding, preparing immutable assignments, printing and process launch are outside timing. Step 0 includes graph setup, any private writer copy and the first demand. Totals include step 0. Repair averages steps 1–1,024. Each history uses a separate process per policy and width. Seed 4211 shuffles history order and then the policies and widths within each history.

A heatmap cell is the median of five matched cumulative time ratios plus the number of strict API wins. The first and sustained leads compare pointwise median cumulative times through 1,024. A sustained majority is the first prefix after which the API wins at least three histories at every prefix including that one. The earliest sustained cross-over against Fresh and minimum cumulative cost are separate decisions. Ties retain every winning tested width.

Run under AC power on CPU 2 with the performance profile and performance energy preference, intel_pstate powersave governor. Measured 29 December 2026 on i7-1165G7 with rustc 1.91.1 release followed by OCaml 5.4.1, Dune 3.25 release. Machine load varied. From docs/anderson after building the release driver above, run

```sh
(cd blocks && python3 -B check_session.py "$driver")
(cd blocks && taskset -c 2 python3 -B session.py "$driver")
python3 -B plot_session.py > blocks/session.md
```
