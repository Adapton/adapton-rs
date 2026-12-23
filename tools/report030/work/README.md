# Merge work at 10% demand
Use a full git checkout. The harness restores the Report 031 demand client from 204f900e785ae47cde45350bfd048dcf6c3b0571 in the temporary tree before applying these transformations. The library comes from HEAD. Use paired.py for the integrated client.


Run python3 tools/report030/work/run.py from a committed checkout. It builds a git archive of HEAD in a temporary directory, saves a clean executable with a physical identity control at the leaf and merge nodes, then adds diagnostic probes. The control changes only the run cutoff policy. Check each result against a full sort before the clean rotation.

Each check row has 128 records after setup. Fields give edited slot, merge calls (one lazy chunk or one map join), items emitted into new merge runs, items copied at publication, input slots in reevaluated leaves, run cutoff tests, equal cutoffs, Adapton value comparisons including thunk arguments, and allocation bytes requested from the global allocator (full new capacity on realloc). Exclude the oracle, logging and preparation. Logical output items exclude sort scratch and vector growth. Count equality decisions, not element comparisons. Adapton can also skip a dynamic comparison via pointer reuse. The probes do not count hash-table comparisons or comparisons inside the sorting algorithm.

## Storage experiment

From the repo root run python3 tools/report030/work/storage.py. The original and three experimental Adapton builds use the same algorithms, equality, edits and demands. Bounded starts a merge with the number of remaining visible input entries capped at the original reservation. Keep omits shrink_to_fit. Neither changes the installed library. Compare each with Incremental using the same packed run client as before.

The storage job records ALLOC rows with kind, client, seed, offset or rotation, and payload. Each bytes trace contains the opening demand followed by 128 edits in blocks of up to 32. The first eight fields match the check records above (opening slot is a sentinel). The final array records the following in order.

1. Bytes requested outside tagged sites, merge reserve, merge growth, merge shrink, leaf processing and publication buffers.
2. Request count, resize count, resize target bytes, moved resizes, shrink calls reaching the allocator, moved shrinks and positive byte increases (fresh requests plus positive capacity changes).
3. Net change in live requested bytes, and high water above the live starting point for this step. These use requested layouts, not RSS. A resize is a single change of size. Allocator-internal copies or slack are invisible. The driver is single-threaded. The opening window includes graph construction. Oracle, output formatting and counters are excluded from the clean timing runs.

The check verifies every demanded prefix against a full sort. All Adapton policies must agree on each edit's work counters. The ns traces rotate five clean executables or clients through all positions. No timings from instrumented builds enter the comparison.
