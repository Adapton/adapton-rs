# Local benchmark histories

Build the drivers from the current checkout and replay the histories from the repository root.

```sh
cargo build --locked --release \
  --example anderson --example anderson_suite --example anderson_comb \
  --example anderson_blocks --example anderson_forest --example anderson_trees \
  --example anderson_bst --example anderson_splice --example anderson_roots --example anderson_rake
python3 -B docs/anderson/ci.py
```

These histories belong to this repository. They have no effect on the consensus standard.
A history fixes an input, the order of edits and demands, and the answer at each observation.
CI checks every answer, including startup, intermediate changes and undo where applicable.
Elapsed times never determine success. A full performance run remains a separate experiment.

[ci.py](ci.py) uses the benchmark generators with small fixed sizes and seeds. It exercises
hash and spelling, every [circuit](suite/cases.py), batched comb edits, two forest traversals,
block reductions, shading, repeated and spread writes, cancellation, shared previews and
fixed and moving windows. The Rust job also replays splices, ranges, search-tree splits and joins, equal-depth swaps and unequal-depth rake/compress. The reference answers come from the Python models. Running PSAC++ is unnecessary for these checks.

[histories.json](histories.json) records the number of steps and runs and fingerprints the
ordered arguments, input bytes and expected answers for each case. The arguments select
the input for hash and spelling. Their Fresh results are checked against the recorded
answer fingerprint. Other cases use independent Python answers. The runner also compares
packed sessions with argument-based replay and checks the Standing publication event log.
It preserves event order, touched blocks and unchanged blocks. The publisher checks clock
order before removing absolute timestamps. Only Standing publication records an internal
event log here. Other histories describe the benchmark’s observable behavior.

## Reviewing changes

A mismatch names the history and, for a wrong answer, the policy and step. Reproduce the
failure before changing expectations. For an intentional change, inspect the generator,
the expected answers and the driver together. Generate a candidate outside the checkout.

```sh
python3 -B docs/anderson/ci.py --candidate > /tmp/anderson-candidate.json
diff -u docs/anderson/histories.json /tmp/anderson-candidate.json
```

Explain each changed history in the review. Update the fixture only after checking the
new observations. Add a local replay when adding a benchmark or a new observation mode.

The two list-rounds histories check Demanded list contraction for one prefix
and four ranges. They pin the coin masks in the stream and reuse the original
splice oracle. The optional [cross-engine audit](psac/STATIC.md) also compares
the exit round, neighbours and gap sum of every vertex against PSAC++ Seq.
