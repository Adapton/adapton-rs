# Release notes

## 0.4.1

- Verify [Adapton standard v10](https://github.com/Adapton/adapton-consensus/blob/v10/standard/release-v10.md) in CI. The new type-checking experiment checks answers, graph histories and span counters across OCaml, Rust and Lean 4.
- Add the [binding-view benchmark](https://github.com/Adapton/adapton-consensus/tree/v10/experiments/binding-views) and its crossover and repair speedup plots to the README. Fresh checks every definition in order. Adapton reuses the same checker in chunks.
- The engine, public API and history format are unchanged from 0.4.0.

## 0.4.0

- Support [Adapton v9](https://github.com/Adapton/adapton-consensus/tree/main/standard) Standing Demand. A group can observe ordinary roots, stabilize them after an edit, read current values and release registrations.
- Add experimental fixed regions for pure maps over owned inputs. A named clock connects the output to ordinary thunks. Maps must declare all dependencies and the clock name must be reserved for the region.
- Compare fixed regions with Rust Incremental in the [Report 036 driver](https://github.com/Adapton/adapton-rs/tree/main/tools/standing36).

## 0.3.1

Expose the existing chunk merge helper for external level-tree clients. It remains an undocumented implementation detail. Add regression coverage for signed sparse inputs. The packed sorting client is available separately in `tools/report030` in the repository.

## 0.3.0

This release targets [Adapton standard v8](https://github.com/Adapton/adapton-consensus/blob/v8/standard/release-v8.md).

- Measure repair without recording a history. Count snapshots now include edge signals, edge alignments, aligned repairs and repair checks. Update exhaustive matches and code that assumes six counters. The on-wire timing event still carries the original six.
- In history mode, request a settled checkpoint after a demand to distinguish a new node version from a changed value. Checkpoints are optional.
- Regression coverage includes repeated single-leaf edits that could leave obsolete readers. The README links to runnable examples, crossover measurements and graph replays.
