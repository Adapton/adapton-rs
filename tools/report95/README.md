# tools/report95

**The measurements behind [Hazel report 95](https://matthewhammer.org/hazel/reports/095/): an incremental, lazy merge
sort in two Rust systems for incremental computing, [salsa](https://github.com/salsa-rs/salsa) and
[adapton-rs](https://github.com/Adapton/adapton-rs).** Both run Hazel report 92's program (the same input, chunks and
removals): a chunked merge sort with the balanced cut whose output is a lazy stream of sorted chunks, a *demand* that
says how much of that stream a program needs, and one removal from the input as each edit, kept.

This crate makes the plots and tables, nothing else; the discussion is the report's, written from them. It lives in
adapton-rs so it can be measured again as the crate changes: it depends on adapton-rs by path (`../..`), so a run measures
the adapton-rs of this checkout. It is its own workspace, so salsa stays out of adapton-rs's dependencies and lock file.
The report's own data came from [Adapton/report95](https://github.com/Adapton/report95), the same code against
adapton-rs 0.1.3 from crates.io.

On GitHub: every push and pull request runs `cargo test` here in both of adapton-rs's modes and the search over small
inputs (the *correctness* job in [`ci.yml`](../../.github/workflows/ci.yml)), and a quick sweep (the *reports* job);
[`reports.yml`](../../.github/workflows/reports.yml), dispatched by hand, runs the report's sizes and uploads the page.

| file | what |
|---|---|
| [`src/adapton.rs`](src/adapton.rs) | the program in adapton-rs: the crate's own `level_tree` |
| [`src/salsa_sort.rs`](src/salsa_sort.rs) | the same program in salsa: inputs, tracked functions and interned keys, keeping adapton-rs's shape |
| [`src/plain.rs`](src/plain.rs) | the baselines with no incremental system: the array plain sort, the tree plain sort, the lazy plain sort |
| [`src/bin/bench.rs`](src/bin/bench.rs) | one measured run, one JSON row; every result checked against a sort from scratch |
| [`tests/agree.rs`](tests/agree.rs) | both programs agree with a sort from scratch after every kept removal, every demand |
| [`tools/run.py`](tools/run.py), [`tools/render.py`](tools/render.py) | the sweeps (each system tuned for K on its own), then the page |

```
cd tools/report95
python3 tools/run.py --quick     # 5,000 elements, a minute or two
python3 tools/run.py             # the report's sizes
cargo test --release             # both programs agree with a sort from scratch
```

Writing the agreement test found a bug in adapton-rs 0.1.0: after a few kept, queried removals its sort lost an
element, because the crate recorded no allocation edges. 0.1.1 records, dirties and checks them as Nominal Adapton's
semantics does; [`examples/repair_after_reallocation.rs`](examples/repair_after_reallocation.rs) is the smallest
case, and [`examples/search_small_inputs.rs`](examples/search_small_inputs.rs) the search that found it.

Apache-2.0.
