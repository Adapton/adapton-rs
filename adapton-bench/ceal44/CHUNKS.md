# Report 044 · chunked mrope experiment

Use the pinned CEAL checkout and build.sh in README.md. From adapton-rs run

    cargo build --locked --release -p adapton-bench --bin filter44 --bin mrope44
    (cd ../ceal && bash ../adapton-rs/adapton-bench/ceal44/chunks.sh)
    taskset -c 2 python3 adapton-bench/ceal44/sweep.py ../trial44

Use a new directory. These research clients extend the original driver at 24a8900. Keep the original commands for the earlier sweeps. Build the boundary library with the same rustc as Cargo in a clean target directory. On the loaner we used Rust 1.91.1 release, GCC -O2, OCaml 4.05 bytecode, AC, powersave, CPU 2. Other activity was uncontrolled.

Each process uses the original 32-bit LCG (1664525, 1013904223) modulo 1000, seeds 12345–12347. For N=10000 and seed 12345 the sum changes from 4973616 to 5073615 to 5173614. Filter (>20) keeps 9779 then 9780 then 9781 ordered values. Prepend 99999 twice at the head, IDs N+1 then N+2, never undo. Continue to 512 edits for filter and 2048 for sum at N=100000. Each step demands the sum or the length of the maintained filtered sequence. Check every sum and traverse every filtered value separately. Fresh shifts a Vec and scans or rebuilds. Time initial construction through first read, then each prepend through read. Exclude process startup, data generation and checks. Rotate client order across seeds.

K4/7/10 cut before the same natural-number symbols in all three clients. Count leaves for balance and split. CEAL uses LP64 handles to immutable arrays retained for the process, trading reclamation for allocation and memory growth. The input editor only uses structural lengths. Filter caches survivor counts separately. The historical two-pass filter remains intact. Rust fuses balance into the mrope join. Use the companion count run to distinguish entries from cost. Timings are specific to these drivers, including the CEAL call into Rust to compute boundaries.

For generated function entry counts, run from ceal/chunks-filter with K = 4, 7, 10

    N44=100000 taskset -c 3 python3 ../../adapton-rs/adapton-bench/ceal44/entries.py "$K" 512 verify > "entries-$K.csv"

Rows are initial demand then edits in order. The columns count entries to the generated recursive filter and balance functions. A continuation may execute leaf work without entering either function. The run logs initial input leaves, new leaves and copied input values on stderr. The driver never reads input element counts after initialization. Cached element counts are for the filtered answer only.

## Symbol histories

Use the same build and CPU pinning as above. Run
`taskset -c 2 python3 adapton-bench/ceal44/symbols.py ../symbols44`.
The high 32 bits of each natural symbol are SYMBOL44, default zero. Keep the low word as the creation index. The first two insertions use indices 100001 and 100002. The boundary test uses old heads 1 and 100001. Values and answers stay fixed at seed 12345. Run prefixes 100 through 115 at K7 and K10 plus Fresh in rotating order for each workload. Extend K10 filter for the first four prefixes to 32768 edits as separate sessions. Use history.rs linked against the same release rlib to enumerate predicted K10 edits independently of timing. Long CEAL processes retain arrays for their full lifetime.

Run the structural checks from adapton-rs after building the chunk clients.
The entries binary records recursive entries in generated CEAL C and checks
the output length after each edit. Values are verified by symbols.py separately.

    rustc --edition=2021 -O -L target/release/deps --extern adapton_rs="$(ls target/release/deps/libadapton_rs-*.rlib | head -1)" adapton-bench/ceal44/history.rs -o ../history44
    ../history44 > ../cuts44
    mkdir ../symcounts44
    (cd ../ceal/chunks-filter && N44=100000 SYMBOL44=100 python3 ../../adapton-rs/adapton-bench/ceal44/entries.py 10 2 >/dev/null)
    for s in {100..115}; do
        n=512
        if [ "$s" -lt 104 ]; then n=32768; fi
        SYMBOL44=$s taskset -c 3 ../ceal/chunks-filter/entries 100000 12345 10 "$n" > "../symcounts44/$s.csv"
    done
    python3 adapton-bench/ceal44/events.py ../cuts44 ../symcounts44 > events.json

Each event gives the edit index, filter entries and balance entries.
Missing edits have zero entries in both functions. Predictions use symbol
levels alone. The checker compares every predicted edit with the observed trace.

## Input size

Run `taskset -c 2 python3 adapton-bench/ceal44/scale.py ../scale44`.
Use 100000, 250000, 500000 and 1000000 initial values, seed 12345, symbol
prefixes 100–102, identical clients at K10 and Fresh/vector. Prepend 99999
using index N+1 then N+2 without undo, sampling the filtered length or full
sum through 512 or 2048 edits respectively. Keep the LCG prefix and symbol
prefix fixed across sizes. The new IDs start after N, so the edit boundaries
can vary with N. Use separate timed and verification runs in rotating order.
The baseline is shared within each size, prefix and workload. Run the largest
case first. Keep the symbol and size sweeps separate.

## Demanded and Standing

After applying modes.patch rebuild filter44 as above. From adapton-rs run

    taskset -c 2 python3 adapton-bench/ceal44/modes.py ../modes44

Keep seed 12345 and prefixes 100–102. Repeat the size workloads at K10
and include K4 and K7 at 100000 inputs. The same editor, publishing cell,
answer thunk and reduction serve both modes. The input name changes on
each prepend (N+1, N+2, ...). A persistent cell holds the current tree,
including replacement roots. Both modes pay for the editor and tree conversion
before publishing. Demanded forces the answer. Standing registers it once
with Group.observe during startup, stabilizes after each edit and reads
Group.value. Registration forces immediately. Group.value forces again.
The physical publication boundary differs from the direct memo calls in
the size experiment, so rerun both clients. Each edit has one observation.

Take one Fresh/vector baseline for every size, prefix and workload. Run
each mode pair twice, reversing the order, then verify both in separate
processes and count thunk bodies and signals separately at 100000 inputs.
Keep the two runs for each prefix together when computing paired ratios.
Verify every ordered result and sum. A driver with no API option still
uses the original memo call. Registration teardown is outside timing.

Run `taskset -c 3 python3 adapton-bench/ceal44/audit.py > audit44.jsonl`
for a separate build with diagnostic output, using the release dependencies
from the same checkout. Each line gives sums in Demanded and Standing and
the minimum and maximum pointwise difference (Standing minus Demanded).
The columns are index, result, forces, misses, reevaluations, edge signals,
reuses and repair checks. Include construction and all edits.

## Standing Region

After applying region.patch, rebuild filter44. Run from adapton-rs

    taskset -c 2 python3 adapton-bench/ceal44/region.py ../region44

Keep the editor and complete result checks from the Group study. Compare
Demanded with a fixed Region built over the edited chunk tree. Every chunk
feeds an input and a map. Every binary join feeds a map2. An update to
the first chunk leaves all gaps intact, so set the first input, stabilize
and read. A new leaf changes the topology. Drop the old graph, construct
a Region from the updated tree and observe its root. Charge that work to
the triggering edit. Report the rebuild edit indices and verify them on
both trees. Teardown after the final answer is outside timing. This design
rebuilds on every new leaf even if the change is small.

Seed 12345, one input size and width per trial, prepend 99999 at indices
N+1 then N+2 in creation order, always at the front. Prefix 100 has no
K10 cuts in the short 100000-element filter, 102 has one, 106 has three.
We selected them to contrast boundary frequencies. They are not a random
sample. Compare only within these trials. Run each mode in both orders.

Run `python3 adapton-bench/ceal44/region_summary.py ../region44` to
verify the trial matrix and write region.json and region-runs.json.
Each client triple sums startup, ordinary edits and edits adding a leaf
separately, then averages the two run orders. Each trial uses one Fresh
session. All times are nanoseconds. K4 and K7 run at 100000 inputs,
K10 at 100000, 250000, 500000 and 1000000 inputs. There are 512 filter
edits and 2048 sum edits. The first answer precedes those edits.

For the Linux x86-64 thread CPU check, run

    taskset -c 3 python3 adapton-bench/ceal44/thread44.py ../cpu44

This compiles the same Rust driver with rustc -O against the release
library, replacing Instant with CLOCK_THREAD_CPUTIME_ID. Run the
100000-input filter trials with the same prefixes, alternating order and
checks. This clock excludes time descheduled and has its own reading cost.
The control is independent of the elapsed-time runs. Never subtract
readings across processes to estimate scheduler delay.
