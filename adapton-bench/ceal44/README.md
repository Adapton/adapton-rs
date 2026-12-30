# Report 044 · front insertion and sum

Use disposable sibling checkouts named ceal and adapton-rs. The build modifies the CIL configure script and two OCaml files in the CEAL checkout. Tested on Debian 13 x86-64, GCC 14.2, OCaml 4.05.0 bytecode with Unix and Str, Rust 1.101.0. The CIL front end needs mutable strings. On a modern GCC use -fcommon and enable the socket support required by OCaml Unix. From the parent directory run

    git clone https://github.com/matthewhammer/ceal.git
    (cd ceal && git checkout cc67ef1ad336649b2362c39faaccdd08ba59d728 && bash ../adapton-rs/adapton-bench/ceal44/build.sh)
    cd adapton-rs
    cargo build --release --locked -p adapton-bench --bin mrope44
    taskset -c 2 python3 adapton-bench/replay44.py > runs.json

The ring build retains the original --ceal-hobble flag. Inspect its intermediate diagnostics (signedness and pointer versus integer types). The driver substitutes a controlled scalar stream, compiles against the runtime declarations, replaces a returned stack address with an allocated pair, and adds a result reader. It times one change, propagation and scalar read. Runtime setup precedes the clock. The C and Rust representation code differ. The Rust port stores editor metadata outside the cells and uses level_tree::reduce over a binary shape with dummy levels. Only the level client uses level-based construction. Fresh shifts a Rust Vec then scans. Each process prints startup and 128 edits. Counts come from separate Performance runs. Seeds control values, while level symbols use only positions at creation. The hobbled compilation and one edit family limit generalization. See the report for the pre-replay runs.

## Stable filter and chunk sweep

After the build above, from the adapton-rs checkout, use a new empty sample directory per replay.

    (cd ../ceal && bash ../adapton-rs/adapton-bench/ceal44/filter.sh)
    cargo build --release --locked -p adapton-bench --bin filter44
    taskset -c 2 python3 adapton-bench/filter44.py ../samples-new > filter.json
    (cd ../ceal/filter44 && taskset -c 5 python3 ../../adapton-rs/adapton-bench/ceal44/entries.py) > entries.csv

The replay retains completed sample files. CEAL timing and verification were collected first and reused for the Rust sweep. Entries are filter, balance calls in generated CEAL C, measured separately for seed 12345 at 10000 leaves. The CEAL filter driver reads the output length and uses a second run for exact values. It replaces the historical shape checker with an ordered traversal. Rust verifies against a fresh traversal in a separate process too. The mrope output fuses the bottom-up balancing check into the join. Level output retains the surviving grouping. Neither Rust output is flattened during timing. Chunked input uses chunk_input and a list of chunk heads, updating the first chunk at the same symbol-level boundary. The K parameter is a level threshold. It is not a fixed number of items.
