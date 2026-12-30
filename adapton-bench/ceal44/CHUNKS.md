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
