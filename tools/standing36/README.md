# Standing versus Incremental

Replay Report 036, using the exact source slots, level-9 cuts and 64 omission addresses from OCaml 5.4.1. For each pair omit a binder, then restore it, over 25 cycles. Open with a complete tree of diagnostics and request the updated tree at each of 3,200 edits. Count negatives in the target chunk at opening and every 9 or 33 edits. Check every slot separately against a sequential scan outside timed runs.

Measure construction through first answer, total time through 3,200 edits and the last 2,048 repairs separately. Aim for at most 5% overhead relative to incremental 0.2.8 in each workload and panel schedule for both latter metrics. Keep the same cutoffs and input representation for both clients.
