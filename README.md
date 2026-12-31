# adapton-rs

[Run the type checker and explore the experiment drivers](EXAMPLES.md) · [Benchmark workloads and replay](docs/anderson/README.md)

[Install adapton-bench](https://crates.io/crates/adapton-bench) · [Replay instructions](adapton-bench/README.md#reproduce-the-dashboard) · [Benchmark status](https://adapton.github.io/adapton-reports/benchmarks/)

Adapton is a Rust library for incremental computation. Give a computation a name, change an input, then ask for the answer again. Adapton tracks what each computation read so it can reuse work that still holds.

**[Watch one edit](https://adapton.github.io/adapton-reports/023/#quickhull-movie)** · **[Explore crossover data](https://adapton.github.io/adapton-reports/012/#cumulative)** · **[Rust crossover study](https://adapton.github.io/adapton-reports/027/#first)** · **[All reports](https://adapton.github.io/adapton-reports/)**

## When does the graph pay for itself?

Building the graph takes time. The crossover is the edit where the cumulative cost of building and repairing it falls below the cost of computing fresh answers. Start at edit zero to see the initial cost, then change how much output the client requests.

In [Report 027’s first-chunk experiment](https://adapton.github.io/adapton-reports/027/#first), the specialized sort reached a sustained lead at **edit 8 in Rust** with K10, 100,000 items and 128 distinct key replacements. The client requested only the first sorted chunk. Try the [full-demand replay](https://adapton.github.io/adapton-reports/029/#run-sort100) to see how much more work the graph can contain.

| Question | Explore |
|---|---|
| How does demand affect sorting? | [Select Rust and vary demand](https://adapton.github.io/adapton-reports/012/#cumulative) · [Watch two merge streams rejoin](https://adapton.github.io/adapton-reports/025/#merge) |
| How far does a rename propagate? | [Compare type-checking costs](https://adapton.github.io/adapton-reports/011/#cumulative) · [Follow a binding through the graph](https://adapton.github.io/adapton-reports/026/#movie) |
| What happens when a hull point disappears? | [Remove and restore a pivot](https://adapton.github.io/adapton-reports/029/#run-disk) · [Step through repair](https://adapton.github.io/adapton-reports/023/#quickhull-movie) |
| Which other examples are ready to try? | [Benchmark dashboard](https://adapton.github.io/adapton-reports/022/#inventory) · [DCG collection](https://adapton.github.io/adapton-reports/029/#explore) · [Rust workload inventory](https://adapton.github.io/adapton-reports/022/#inventory) |

The animations illustrate dependencies in recorded examples. Use the timing plots for measurements of a particular implementation.

## How far does a type change travel?

In this [toy type checker](https://github.com/Adapton/adapton-consensus/tree/b9ef46865fb046cac368aec48fb1efb7d947e764/experiments/binding-views), changing an integer to a float creates three errors. A later definition shadows that name, and the visible types agree again. Both engines return the program’s error count, the final binding of `x` and the watched result.

**Fresh** starts from an empty environment on every demand. It loops over the flat array of definitions, resolves `x`, `y` and `z` in a three-entry array and recursively checks each expression, including both branches of a conditional. It uses no chunk tree, hash trie or previous typing results. The shared executable selects Adapton timing mode before measurement. The timed Fresh path makes no Adapton calls.

**Adapton** uses the same recursive checker and three-entry environment. It pays for a tree of chunks at edit zero. Each edit updates one slot, signals its chunk and forces the same root.

![Rust cumulative costs over the first 16 edits at 131,072 definitions](docs/binding-views/crossover.png)

At 131,072 definitions, the graph took **5.26 ms** to build and answer, compared with **1.81 ms** for Fresh. The measured cumulative lead held from **edit 2**. Including startup, the speedup over 512 edits was **112.60×**.

![Rust repair speedup relative to Fresh from 32 through 131,072 definitions](docs/binding-views/speedup.png)

The second plot excludes startup. At 128 definitions the median ratio was 0.76×, favoring Fresh. At 131,072 it reached 345.79×. These are six paired runs per size at K = 6 on one machine, with three names and local type changes. A longer dependency chain can change the result.

[Reproduce the benchmark](https://github.com/Adapton/adapton-consensus/tree/b9ef46865fb046cac368aec48fb1efb7d947e764/experiments/binding-views#measurement-and-replay) · [All sizes](https://github.com/Adapton/adapton-consensus/blob/b9ef46865fb046cac368aec48fb1efb7d947e764/experiments/binding-views/results.md) · [Chunk-size sweep](https://github.com/Adapton/adapton-consensus/blob/b9ef46865fb046cac368aec48fb1efb7d947e764/experiments/binding-views/tuning.md) · [Standard v10](https://github.com/Adapton/adapton-consensus/releases/tag/v10)

## Try two edits

Add the library to a Cargo project with `cargo add adapton-rs`. For the 0.4.1 GitHub release with [v10 agreement](https://github.com/Adapton/adapton-consensus/blob/v10/standard/release-v10.md), use `cargo add adapton-rs --git https://github.com/Adapton/adapton-rs --tag v0.4.1`. Version 0.4.0 added [v9 Standing Demand](https://docs.rs/adapton-rs/0.4.0/adapton_rs/standing/) for observing ordinary roots. The experimental [fixed regions](https://docs.rs/adapton-rs/0.4.0/adapton_rs/standing/region/) require pure maps with fixed dependencies. The v8 APIs below require version 0.3.0 or later. Put this example in `src/main.rs` and run `cargo run`.

```rust
use adapton_rs::*;

fn parity(x: &Cell<u64>) -> u64 { get(x) % 2 }
fn answer(p: &Thunk<u64>) -> u64 { 40 + force(p) }

fn main() {
    let x = cell(sym!(input), 2);
    let p = thunk(sym!(parity), parity, x.clone());
    let result = thunk(sym!(answer), answer, p);

    assert_eq!(force(&result), 40);
    put(&x, 4);
    assert_eq!(force(&result), 40);
    put(&x, 5);
    assert_eq!(force(&result), 41);
}
```

A Rust thunk pairs a function pointer with explicit arguments. Give each logical computation a stable name and pass its inputs as arguments. Stored data implements `Clone + Debug + Eq + Hash + 'static`.

The first force records a **demanded computation graph** (DCG). The answer forces the parity thunk, which reads the input cell. Changing 2 to 4 signals both dependencies. On the next force, parity runs again and still returns zero, so the answer can reuse 40. Changing 4 to 5 changes parity and the answer must run again.

## Measure or inspect a repair

Select the mode before building the graph. Changing modes resets the engine.

| Rust call | Purpose |
|---|---|
| `set_mode(Mode::Timing)` | Measure elapsed time alone |
| `set_mode(Mode::Performance)` | Read ten cumulative counters with `count_vector_v8()` |
| `set_mode(Mode::History)` | Keep the graph history and counters |

After `force(&result)` returns, call `checkpoint(&result)` in history mode. Export with `history::into_json(&history())`. Capture once after each demand to compare with the previous result for that root. The 2-to-4 edit gives parity a new version with the same stored value.

For counts, take snapshots before the edit, after the edit and after the next demand. Subtract adjacent snapshots to separate signaling from repair. See [the ten counters](https://github.com/Adapton/adapton-consensus/blob/main/standard/counts-v8.md) and [checkpoint format](https://github.com/Adapton/adapton-consensus/blob/main/standard/settled-v8.md).

## Develop and reproduce

Run `cargo test --all-targets` in this checkout. Rust is one of three Core implementations of the [Adapton standard](https://github.com/Adapton/adapton-consensus). Shared tests compare outputs and normalized histories across Rust, OCaml and Lean.

[Hash tries](src/hash_trie.rs) · [Level trees](src/level_tree.rs) · [Projected reads](src/proj.rs) · [Engine](src/lib.rs)

[Implementation guide and historical benchmark commands](GUIDE.md) · [Adapton project](https://adapton.org/) · [Apache 2.0](LICENSE)
