# Demanding a sorted prefix

From tools/report030 run `cargo build --locked --release --bin demand` and `python3 demand.py`. One trace is `target/release/demand 12345 first adapton check`. Select first or 10, then fresh, adapton, incremental or salsa, and check or time.

These are the two Rust policies rated Polished by Report 022. The executable code derives from [Report 027](https://github.com/Adapton/adapton-reports/tree/856864d8ceb5868537f889a07f5c2c2829301709/reports/027/ports) trial.rs, compact.py, defer.py, guard.rs, rank.rs, sizes.rs, limited.rs, share.py and plain.rs. No report checkout is needed. We expose the existing merge helper for this standalone crate. Counter probes are omitted.

The generator and initial symbol names precede the clock. All clients receive the original boundary keys for decoding whole chunks. Fresh selects the rank, retains through the next cut and sorts the retained packed keys. The incremental clients build their balanced input tree, cutoff and slot index on the clock. Each of 128 distinct replacement positions edits one leaf. One request returns the first chunk (K10) or the complete chunk containing rank 10000 (K9). Sorting breaks ties by original position. Adapton keeps its named streaming output. The two peers use the same balanced splits and bounds with packed immutable runs and materialize the selected prefix at the root. Incremental watches a tree of maps, Salsa tracks a query per subtree. A backup bound handles a short run. Incremental creates the second graph only if the primary run is too short. Neither peer relies on the answer oracle.

Check mode compares every prefix with a full stable order and independently finds its exact length. Timed runs record cumulative elapsed nanoseconds from construction in a new process per trace. Rotate four clients for each of seven seeds. No per-step answer walk enters timing.

## Integrated comparison

The bounded Adapton stream stores a u32 key, 31-bit original position and a
separator bit in one word. Actual keys are below 13,700,000 and positions
below 100,000. The all-ones word is above every real entry. Cut selection
and peer code still use their original representations. Filters read patches
over immutable Rc leaves and retain the original symbol beside each packed
entry. This is specific to this driver.

Run cargo test --locked --release --bin demand from tools/report030.
From the repository root with Python 3.12 and the full git history, run
python3 tools/report030/paired.py > paired.jsonl. Use a clean checkout.
The baseline is 204f900, before edited spans and compact entries. Scope is
unchanged across revisions, so it appears once. Each method runs check
mode before five cyclic timing rotations on a seed. Each process runs
one complete trace. Rows contain case, seed, rotation, method, net live
bytes and cumulative ns. Rotation -1 is a separate instrumented build
with cumulative requested bytes instead of ns. Count full successful
resize requests and the net change in outstanding allocation layouts
above the starting baseline while the final state is still alive.
This excludes prepared inputs and does not measure RSS.
