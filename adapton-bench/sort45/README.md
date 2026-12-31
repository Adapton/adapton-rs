# Report 045 · rank of a prepend

Exploratory Rust client at parent c2b500e. Compare the Report 044 mrope editor
with list-to-level-tree conversion. Both call list_tree::sorted_stream with
K6 and identical input cuts. This is a new prepend workload, separate from
Report 027's replacement experiments. No polish rating.

Run from adapton-rs on Linux with AC power. Use Rust 1.91.1 release.

    cargo build --locked --offline --release -p adapton-bench --bin sort45
    target/release/sort45 4096 64 12345 6 middle first rope verify
    taskset -c 2 python3 adapton-bench/sort45/run.py ../pilot45

The LCG and Fisher-Yates shuffle in inputs produce a random permutation.
Before timing, insert the new identities in sorted order at rank 0, floor(m/2),
m or a pseudorandom rank in 0..=m for current length m. Pack each final
ordinal above its creation ID in a u64. Unique keys preserve the initial
relative order across policies. Symbols use prefix 106 and the ID, never rank.
Prepend ID N+1 then N+2 without undo. In the example their zero-based ranks
are 2048 and 2048. Both leave the first 10 sorted items unchanged. The first
input leaf initially contains 70 values. It grows to 71 then 72. The level
of the old front symbol determines whether each prepend creates a leaf.

Each session charges setup and initial read, then 64 prepend-through-read
intervals. Return a contiguous vector through the first sorted chunk (stop
before the first later symbol of level at least K), exactly ceil(N/10)
items, or all items. Only measured multi-leaf inputs are supported for
first-chunk comparisons. The internal lazy merge may force ahead of the
exported prefix. A stable answer thunk follows replacement roots. Group
registers it once and stabilizes before each read. Region, full output only,
stores eager sorted vectors at each join and rebuilds after a new leaf.
Its merge and representation differ, so this does not isolate scheduling.

Fresh inserts into a vector, copies it, then sorts all keys or selects and
sorts the requested prefix. For the first chunk it caches boundary flags
by ID, scans for the smallest qualifying separator after the minimum and
sorts the values before it. Set maintains a BTreeSet and exports the same
keys. Neither receives a rank hint. Input generation, process launch,
checksum, result release and independent verification are outside timing.
Each client runs in its own process. Reversed runs bracket order effects.
The verification process sorts from scratch after each edit, checks exact
length, order and identities, and collects separate engine counters. Each
timed output is checked against its verification digest. Counts cover
elements emitted at every lazy merge level, including lookahead. A zero
for clients without lazy merges is not a measure of their work.
