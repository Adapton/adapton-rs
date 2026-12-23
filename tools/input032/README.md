# Edited input chunks · Report 032
For the isolated input-span experiment use 5e7c1149e5ae2f1256f03c27660cac117469965f. Later builds also pack sorted entries.


First-chunk and 10% mergeSort read the original Rc vector in order. Apply the newest write at each changed offset. A single edit needs no temporary vector. Multiple edits use stable sorting and deduplication of only the patches. Filtering, tie identity, sticky separators and the fallback demand remain unchanged. The repeated-write test also checks that the base is unchanged.

Run from the repository root with Cargo, Rust (tested with 1.100.1) and Python 3. Use a checkout containing the base commit. The two builds use temporary trees and separate allocation probes.

    d=$(mktemp -d)
    mkdir "$d/old"
    git archive 204f900e785ae47cde45350bfd048dcf6c3b0571 | tar -x -C "$d/old"
    python3 tools/input032/build.py "$d/base" "$d/old"
    python3 tools/input032/build.py "$d/trial" .
    python3 tools/input032/replay.py "$d/base" "$d/trial" > samples.jsonl

Each build uses the locked Report 030 driver. The audit binary counts successful allocation requests including the full requested size for reallocations, from immediately before construction to the last demand. Run time uses a separate binary without the allocator wrapper. The validator compares all 129 demanded answers against stable order. See tools/report030/src/bin/demand/README.md for the edit stream. Output fields are language, demand, seed, repetition, variant and either requested bytes (−1) or cumulative wall nanoseconds.
