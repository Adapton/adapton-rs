# Release notes

## 0.3.0 (unreleased)

This release targets [Adapton standard v8](https://github.com/Adapton/adapton-consensus/blob/v8/standard/release-v8.md).

- Measure repair without recording a history. Count snapshots now include edge signals, edge alignments, aligned repairs and repair checks. Update exhaustive matches and code that assumes six counters. The on-wire timing event still carries the original six.
- In history mode, request a settled checkpoint after a demand to distinguish a new node version from a changed value. Checkpoints are optional.
- Regression coverage includes repeated single-leaf edits that could leave obsolete readers. The README links to runnable examples, crossover measurements and graph replays.
