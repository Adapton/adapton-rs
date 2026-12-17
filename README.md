# adapton-rs

**Adapton as a Rust library**: named cells and thunks over ordinary Rust data, kept in a demanded computation graph
(DCG) and repaired after an edit by change propagation, with the patterns of
[Fumola](https://github.com/Adapton/fumola)'s Adapton primitives.

```rust
use adapton_rs::*;

fn double(c: &Cell<u64>) -> u64 { 2 * get(c) }

let c = cell(sym!(input), 21);
let t = thunk(sym!(double), double, c.clone());
assert_eq!(force(&t), 42);
put(&c, 50);
assert_eq!(force(&t), 100);   // repaired: the read of `input` was marked when it changed
```

| Fumola | adapton_rs |
|---|---|
| `` `name ``, `3`, `s(t)` | `sym!(name)`, `Symbol::nat(3)`, `s.call(&t)` |
| `name := value` | `cell(name, value)` |
| `@c` | `get(&c)` |
| `c := value` | `put(&c, value)` |
| `name := thunk { body }` | `thunk(name, f, args)` |
| `force t` | `force(&t)` |
| `force (name := thunk { body })` | `memo(name, f, args)` |
| `do within space s { .. }` | `within_space(&s, \|\| ..)` |
| `A.peek`, `A.poke`, `A.scratch`, `A.reset` | `peek`, `poke`, `scratch`, `reset` |

Values are any Rust type that is `Data`: `Clone + Debug + Eq + Hash + 'static`. A thunk is a function pointer and its
arguments (Rust closures cannot be compared, and a put must compare the thunk it puts with the one under its name).
The engine is Fumola's *performance mode*: no history, the newest version of each node, a replaced thunk's trace
removed with it. See the [crate documentation](src/lib.rs) for the semantics.

## History mode and the event log

With `ADAPTON_HISTORY=1` (or `set_history_mode(true)`) the engine runs Fumola's default mode and keeps its history:
`history()` returns every event, node version and edge, with Fumola's meta-times, node ids `(space, time, meta-time)`
and edge ids (from 1001), and `history::into_json` writes them in the JSON of Fumola's `IntoJSON`
(`{ "events": [...], "nodes": [...], "edges": [...] }`). The same program logs the same history in Fumola, here and in
[adapton-ml](https://github.com/Adapton/adapton-ml), up to how each language prints values and thunk bodies;
[adapton-consensus](https://github.com/Adapton/adapton-consensus) checks it on report 92's merge sort.
`tests/history.rs` checks Fumola's own tests' event lists. Performance mode, the default, keeps no history.

## Consensus

[Standard v6](https://github.com/Adapton/adapton-consensus/pull/25) checks the eight manifest histories,
including two rename cases and a scope edit that changes the target of a use without changing its type.
The [general chunking suite](https://github.com/Adapton/adapton-consensus/blob/main/standard/general-chunking.md)
adds 155 bounded histories and 4,499 demands. Each output must agree with a fresh checker. The suite compares
normalized graph histories including edge status. Timing and crossover positions are experimental results.

CI's `consensus` job checks this crate against the **standard**: the history that Fumola, adapton-rs and adapton-ml
agreed on for the experiments in [adapton-consensus](https://github.com/Adapton/adapton-consensus), where no
implementation is canonical. A change that alters the history fails the job, which names the first differing item; a
new semantics is proposed there, as a pull request updating the standard, named in this repository's `consensus-ref`
file (normally `main`) while the three implementations follow it. See its
[WORKFLOW.md](https://github.com/Adapton/adapton-consensus/blob/main/WORKFLOW.md).

## The engine's graph, and what it costs

Since 2026-12-15 (Adapton/adapton-rs#6) the engine has the shape of [adapton-ml](https://github.com/Adapton/adapton-ml)'s
after Adapton/adapton-ml#4, which took its ideas from Jane Street's Incremental:

- **The graph by index.** A name is looked up once, by its symbol's own hash, to find its *slot*; a slot holds the
  node and its readers; an edge holds its source's and target's slots; a thunk's trace is an array of edge
  references. Slots and edges sit in two arenas. An edge reference carries a generation: in performance mode a removed
  edge's place is used again, and a reference to the removed edge no longer finds it. Reader lists drop removed
  edges lazily, once they are half.
- **Performance mode only:** the top level records no edges (it reads as Incremental's observers do), and a thunk
  that re-evaluates takes up its old edges again where it reads the same names at the same point of its trace.
- **History-only fields kept apart**, filled in history mode only: an edge is 48 bytes in performance mode.
- `scratch` runs on a copy of the engine (time linear in the graph; everything is an index, so the copy needs no
  pointer fixed) and puts the original back, as adapton-ml's does. Before, the graph was im_rc persistent maps and
  `scratch` was O(1).

History mode's output is byte for byte what it was; performance mode's counts and outputs too. On CI
(adapton-consensus's `bench-rs-perf` branch, runs 49618073885 and 49618073949; before, after and adapton-ml
alternating in one job; medians):

| benchmark | first run (ms): before → after (ml) | repair: before → after (ml) | peak (MB): before → after (ml) |
|---|---|---|---|
| list tree, merge sort, edits on the tree, 100,000, K 3 | 2,215 → 402 (947) | 3.3 ms → 0.53 ms (0.58) | 1,944 → 296 (489) |
| list tree, merge sort, 300,000 | 8,827 → 1,525 (3,575) | 5.6 ms → 0.80 ms (0.83) | 7,228 → 976 (1,613) |
| list tree, tree alone, 100,000 | 1,330 → 186 (479) | 448 → 64 µs (66) | 1,283 → 175 (242) |
| merge sort (report 92's), 100,000, K 3 | 2,564 → 469 (935) | 356 ms → 7.9 ms (9.0) | 1,365 → 215 (259) |
| merge sort, 100,000, K 6 | 329 → 108 (191) | 16.0 → 1.10 ms (1.56) | 211 → 59 (73) |
| typecheck, small, 5,000 definitions | 747 → 115 (224) | 195 → 38 µs (39) | 466 → 64 (68) |
| typecheck, large, 5,000 definitions | 841 → 156 (223) | 277 → 62 µs (49) | 513 → 100 (73) |

The merge sort's repair on the list tree (0.53 ms at 100,000) is now below Rust's own sort of the edited input (1.7
ms). Two of the gains are in the libraries, not the engine: a list editor's previous cells as a persistent stack (a
walk to the n-th element had copied a vector at every step, O(n^2): a removal near the end of 100,000 elements took
over a second on a laptop before any repair), and a
loop's inputs shared with its thunks instead of copied. Typecheck's large shape is the one place behind adapton-ml: its
driver copies each definition's expression tree deeply where OCaml shares it.

## Collections

`list` (cells linked by name, with an editor) and `level_tree` (Pugh and Teitelbaum's level trees; the chunked merge
sort with the balanced cut and lazy merges; demand stopped at a level boundary) are Fumola's `List` and `levelTree`,
ported with the same names, shapes and costs. Symbols hash exactly as Fumola's do, so the same input gives the same
levels, chunks and trees in both.

For the second consensus experiment, `typecheck` (a toy of Hazel report 98's statics kept up to date across edits),
three pieces follow [adapton-ml](https://github.com/Adapton/adapton-ml)'s (Adapton/adapton-ml#3), with the same names,
shapes and order of puts:

- **projections** (`proj`, `get_at`, `force_at`): an edge that depends on part of a value, a path of steps (`.i`,
  `[i]`, `{k}`, several at once) kept as data on the edge. Signaling applies it to the new value and marks the edge
  only if that part changed; a repair compares the projected parts. A type says how its parts are reached by
  implementing `proj::Project`.
- **hash tries** (`hash_trie`): persistent maps from symbols whose nodes are cells named by version and path, each
  keeping its subtree's size; the empty map built whole to a fixed depth; lookups by projected gets, so a binding
  beside a key signals its lookups nothing.
- **loops** (`loops::Loop`): a level tree of thunks over a sequence of steps, each step putting its value in a
  destination cell for the next, chunked at whole level K; an edit is repaired along one path of the tree.

## Hazel report 92, in Rust

[Hazel report 92](https://matthewhammer.org/hazel/reports/092/) measures Fumola's demand-driven sort when a program
demands only a prefix of the sorted output. `src/bin/report92.rs` is its bench, here; `tools/report92/run.py` runs its
sweeps and draws its figures and tables, with the same renderer as Fumola's:

```
python3 tools/report92/run.py --quick    # seconds
python3 tools/report92/run.py            # report 92's sizes
```

[Hazel report 93](https://matthewhammer.org/hazel/reports/093/) sets the two languages side by side.

## Hazel report 94: report 92 in Rust, 50,000 to 1,000,000 elements

[Hazel report 94](https://matthewhammer.org/hazel/reports/094/) runs report 92's study on this crate: a chunked merge sort whose output is a lazy stream of
sorted chunks, a **demand** that says how much of that stream a program needs (`#one`, the first chunk; `#fraction` f;
`#all`), and one removal from the input as each edit. K, the chunk level (chunks of about 2<sup>K</sup> elements), is
tuned for Rust at each size. Every ratio is Rust against Rust: the same program with the graph against the same program
without it. Every repair is checked against a sort from scratch, outside the clock.

- **The DCG pays for itself within about four edits at every size.** For the first chunk it pays within the first
  edit (0.25 to 0.72 edits against the array plain sort); for the whole output after 1.1 to 4.0.
- **The best K rises with the input:** 10 at 50,000, 12 from 100,000 to 1,000,000.
- **Laziness and reuse, apart** (the 2 × 2): against a lazy sort from scratch that stops at the same prefix, the first
  chunk pays after 1.2 to 1.9 edits; a repair costs about 5 to 14 times less than that lazy sort for the first chunk,
  and up to 31 times less for the whole output. Reuse grows with the input.
- **The minimum element never pays against a plain scan** in Rust: a scan costs less than one repair.
- **Memory over kept edits grows with the input** for the whole output (0.03 MB an edit at 50,000, 0.87 at
  1,000,000); what holds it is not yet measured.

Measured on adapton-rs 0.1.1, every result checked element for element against a sort from scratch; the report's
first version measured 0.1.0, whose missing allocation edges could lose an element after kept edits (fixed in 0.1.1).

### Crossover plots

Total time against edits, one line per demand: each solid line is the first run with a DCG and then one repair per
edit; the dashed line sorts again from scratch after every edit. Where a solid line crosses the dashed one is that
demand's crossover. At each size's fastest-repairing K:

| 50,000 elements, K = 10 | 100,000 elements, K = 12 |
|---|---|
| ![50,000 elements, K = 10](docs/report94/figure-2.svg) | ![100,000 elements, K = 12](docs/report94/figure-4.svg) |
| **500,000 elements, K = 12** | **1,000,000 elements, K = 12** |
| ![500,000 elements, K = 12](docs/report94/figure-6.svg) | ![1,000,000 elements, K = 12](docs/report94/figure-8.svg) |

<details><summary>At each size's soonest-crossing K (12, 14, 16, 16)</summary>

| 50,000 elements, K = 12 | 100,000 elements, K = 14 |
|---|---|
| ![50,000 elements, K = 12](docs/report94/figure-3.svg) | ![100,000 elements, K = 14](docs/report94/figure-5.svg) |
| **500,000 elements, K = 16** | **1,000,000 elements, K = 16** |
| ![500,000 elements, K = 16](docs/report94/figure-7.svg) | ![1,000,000 elements, K = 16](docs/report94/figure-9.svg) |

</details>

Every size at its two tuned levels: overhead is the first run with a DCG ÷ the array plain sort; the crossover is the
edits after which the first run plus a repair per edit costs less than a plain sort per edit.

| elements | K | chunks | plain sort | overhead, #one | overhead, #all | repair, #one | repair, #all | crossover, #one | crossover, #all |
|---|---|---|---|---|---|---|---|---|---|
| 50,000 | 10 | 54 | 5.8 ms | 1.42 | 2.85 | 862 µs | 1.1 ms | 0.49 | 2.29 |
| 50,000 | 12 | 14 | 5.7 ms | 1.21 | 1.79 | 1.0 ms | 1.6 ms | 0.26 | 1.10 |
| 100,000 | 12 | 34 | 11.8 ms | 1.23 | 2.19 | 952 µs | 1.7 ms | 0.25 | 1.39 |
| 100,000 | 14 | 10 | 11.8 ms | 1.26 | 1.79 | 3.4 ms | 5.1 ms | 0.37 | 1.38 |
| 500,000 | 12 | 115 | 59.5 ms | 1.67 | 4.36 | 4.0 ms | 9.1 ms | 0.72 | 3.96 |
| 500,000 | 16 | 9 | 61.0 ms | 1.79 | 2.51 | 27.5 ms | 34.4 ms | 1.43 | 3.45 |
| 1,000,000 | 12 | 238 | 120 ms | 1.42 | 3.91 | 5.6 ms | 10.1 ms | 0.44 | 3.19 |
| 1,000,000 | 16 | 18 | 117 ms | 1.70 | 2.55 | 21.2 ms | 36.3 ms | 0.86 | 2.25 |

How a repair and the plain sort grow with the input (log–log):

![A repair and the plain sort against size](docs/report94/figure-10.svg)

### Laziness and reuse, apart: the 2 × 2

The plain sorts above make the whole output even when the DCG makes only a prefix. The **lazy plain sort** is the
DCG's own algorithm with call-by-need cells and no graph, stopped at the demanded prefix. With it, laziness (A ÷ B),
reuse (B ÷ D), and laziness inside repairs (C ÷ D) come apart, the algorithm, chunks and representation held fixed:

| elements | K | demand | elements held | tree plain sort (values only) | A: lazy plain sort, whole output | B: lazy plain sort, this demand | C: repair, whole output | D: repair, this demand | laziness from scratch (A ÷ B) | reuse at this demand (B ÷ D) | laziness in repairs (C ÷ D) | crossover, the DCG against B (edits) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 50,000 | 10 | #one | 478 | 6.3 ms | 6.6 ms | 3.9 ms | 1.1 ms | 862 µs | 1.7× | 4.5× | 1.3× | 1.46 |
|  |  | #fraction 0.1 | 8,146 | 6.4 ms | 6.6 ms | 4.4 ms | 1.1 ms | 899 µs | 1.5× | 4.9× | 1.2× | 1.62 |
|  |  | #all | 50,000 | 6.4 ms | 6.6 ms | 6.6 ms | 1.1 ms | 1.1 ms | 1.0× | 6.0× | 1.0× | 1.81 |
| 100,000 | 12 | #one | 1,656 | 12.8 ms | 12.2 ms | 5.6 ms | 1.7 ms | 952 µs | 2.2× | 5.9× | 1.8× | 1.90 |
|  |  | #fraction 0.1 | 17,958 | 12.7 ms | 12.2 ms | 6.8 ms | 1.7 ms | 1.1 ms | 1.8× | 6.3× | 1.5× | 1.71 |
|  |  | #all | 100,000 | 12.9 ms | 12.2 ms | 12.2 ms | 1.7 ms | 1.7 ms | 1.0× | 7.3× | 1.0× | 1.30 |
| 500,000 | 12 | #one | 405 | 64.9 ms | 195 ms | 47.9 ms | 9.1 ms | 4.0 ms | 4.1× | 11.9× | 2.3× | 1.17 |
|  |  | #fraction 0.1 | 27,138 | 64.9 ms | 195 ms | 54.9 ms | 9.1 ms | 4.1 ms | 3.6× | 13.5× | 2.2× | 1.12 |
|  |  | #all | 500,000 | 64.5 ms | 195 ms | 195 ms | 9.1 ms | 9.1 ms | 1.0× | 21.5× | 1.0× | 0.35 |
| 1,000,000 | 12 | #one | 481 | 130 ms | 313 ms | 77.8 ms | 10.1 ms | 5.6 ms | 4.0× | 13.8× | 1.8× | 1.28 |
|  |  | #fraction 0.1 | 1,000,000 | 129 ms | 313 ms | 319 ms | 10.1 ms | 9.9 ms | 1.0× | 32.3× | 1.0× | 0.50 |
|  |  | #all | 1,000,000 | 128 ms | 313 ms | 313 ms | 10.1 ms | 10.1 ms | 1.0× | 30.9× | 1.0× | 0.50 |

### Memory

Resident memory over 100 kept removals (no scratch: each repair starts from the last), each approach its own
process. At 50,000 elements:

![Memory and total time over 100 kept edits](docs/report94/figure-12.svg)

Growth in MB an edit, at each size's fastest-repairing K:

| elements | array plain sort | DCG sort, #one | DCG sort, #all | minimum element |
|---|---|---|---|---|
| 50,000 | 0.004 | 0.009 | 0.029 | 0.003 |
| 100,000 | 0.015 | 0.008 | 0.050 | 0.001 |
| 500,000 | 0.000 | 0.082 | 0.434 | 0.012 |
| 1,000,000 | 0.005 | 0.124 | 0.867 | 0.005 |

### The code measured

The [code page](https://matthewhammer.org/hazel/reports/094/code.html) has every piece with margin notes. The first run with a DCG, as the bench times it
([`src/bin/report92.rs`](src/bin/report92.rs), [notes](https://matthewhammer.org/hazel/reports/094/code.html#bench)):

```rust
// the first run with a DCG
let tb = Instant::now();
let chunks = lt::chunk_input(&lt::sticky_input(&st.raw), st.k);
let total = chunks.len() as u64;
let dlevel = lt::demand_level(parse_demand(if min { "one" } else { demand }), total, k).unwrap_or(0);
let head = within_space(&sym!(inputList), || cell(sym!(inputHead), list::from_iter(chunks)));
let tree = thunk(sym!(LevelTreeFromList), tree_body, head.clone());
let sorted = within_space(&sym!(mergeSort), || lt::balanced_chunk_sort_by(&head, k, nat_le));
let min_t = thunk(sym!(MinTree), |t: &Thunk<Option<lt::Tree<InChunk<u64>>>>| force(t).and_then(|t| min_body(&t)), tree.clone());
let out_tree = thunk(sym!(OutTree), out_tree_body, (sorted.clone(), demand.to_string(), total, k));
let (delems, mut ok) = if min {
    let m = force(&min_t);
    (1, m == Some(pm) && ptm == Some(pm))
} else {
    let t0 = force(&out_tree);
    let _ = us(tb);
    let out0 = lt::chunk_tree_vals(&t0);
    let ok0 = !out0.is_empty() && out0[..] == plain_sorted[..out0.len()] && pts == plain_sorted && lazy_out == out0;
    (out0.len(), ok0)
};
let build = us(tb);
```

The demand and where its tree stops ([`src/level_tree.rs`](src/level_tree.rs), [notes](https://matthewhammer.org/hazel/reports/094/code.html#demand)):

```rust
/// How much of the sorted output a program asks for (Fumola: `Demand`), said as what it means.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Demand {
    /// the first chunk alone
    One,
    /// all of it
    All,
    /// about this fraction of the chunks
    Fraction(f64),
    /// about this many chunks
    Count(u64),
}

/// The level tree over what a demand asks for (Fumola: `chunkStreamTreeDemand`): the first chunk alone, the whole
/// stream, or the stream up to its first chunk above the demand's level. Where it stops depends only on the chunks'
/// own symbols, so no step carries a count an edit could change.
pub fn chunk_stream_tree_demand<X: Data>(c: &ChunkList<X>, d: Demand, total: u64, k: u64) -> Option<Tree<OutChunk<X>>> {
    match d {
        Demand::One => c.as_ref().map(|cl| out_leaf(&cl.name, &cl.chunk)),
        _ => match demand_level(d, total, k) {
            None => chunk_stream_tree(c),
            Some(l) => chunk_stream_tree_up_to_level(c, (l + 1) * LEVEL_UNIT - 1),
        },
    }
}
```

The array plain sort, the baseline every crossover above is against ([notes](https://matthewhammer.org/hazel/reports/094/code.html#plain-sort)):

```rust
fn merge_into(l: &[u64], r: &[u64]) -> Vec<u64> {
    let mut acc = Vec::with_capacity(l.len() + r.len());
    let (mut i, mut j) = (0, 0);
    while i < l.len() && j < r.len() {
        if l[i] <= r[j] {
            acc.push(l[i]);
            i += 1;
        } else {
            acc.push(r[j]);
            j += 1;
        }
    }
    acc.extend_from_slice(&l[i..]);
    acc.extend_from_slice(&r[j..]);
    acc
}
fn plain_sort(a: &[u64]) -> Vec<u64> {
    if a.len() <= 1 {
        return a.to_vec();
    }
    let (l, r) = a.split_at(a.len() / 2);
    merge_into(&plain_sort(l), &plain_sort(r))
}
```

The lazy plain sort's prefix, the 2 × 2's demand-driven baseline from scratch ([notes](https://matthewhammer.org/hazel/reports/094/code.html#lazy-plain-sort)):

```rust
/// the demanded prefix's values, from scratch, lazily
fn lazy_prefix(cs: &[(Symbol, InChunk<u64>)], k: u64, d: Demand, total: u64) -> Vec<u64> {
    let cs = Rc::new(cs.to_vec());
    let mut cur = lazy_run(&cs, 0, cs.len(), k);
    let bound = lt::demand_level(d, total, k).map(|l| (l + 1) * LEVEL_UNIT - 1);
    let mut out = Vec::new();
    let mut first = true;
    while let Some(c) = cur {
        if !first && (d == Demand::One || bound.is_some_and(|b| c.chunk[0].1.level() > b)) {
            break;
        }
        first = false;
        out.extend(c.chunk.iter().map(|(x, _)| *x));
        cur = c.next.force();
    }
    out
}
```

To measure it again at one size: `python3 tools/report92/run.py --n 1000000 --ks 12,16 --mem-ks 12,16`, or the
`report92.yml` workflow with the same inputs. At every size, K tuned at each: `python3 tools/report94/run.py` (see
[Measuring the reports again](#measuring-the-reports-again)).

## Measuring the reports again

Each report's measurements are scripts here, so they can be run again as the crate changes. Each makes the report's
plots and tables (not its discussion) from what it measures, and checks every result against a sort from scratch.

| report | script | what it runs |
|---|---|---|
| [92](https://matthewhammer.org/hazel/reports/092/), [93](https://matthewhammer.org/hazel/reports/093/) | [`tools/report92/run.py`](tools/report92/run.py) | report 92's demand, minimum-element and memory sweeps at one size |
| [94](https://matthewhammer.org/hazel/reports/094/) | [`tools/report94/run.py`](tools/report94/run.py) | the same at several sizes, K tuned at each, and a page across the sizes |
| [95](https://matthewhammer.org/hazel/reports/095/) | [`tools/report95/`](tools/report95) | the same lazy sort in [salsa](https://github.com/salsa-rs/salsa) beside adapton-rs (its own crate, adapton-rs by path) |

On GitHub, [`ci.yml`](.github/workflows/ci.yml) runs on every push and pull request:

- **correctness**: [`tools/correctness.py`](tools/correctness.py) runs report 92's and report 95's benches at small sizes, in
  both of the crate's modes (performance, and history with `ADAPTON_HISTORY=1`), and fails on any result that differs from
  a sort from scratch; with report 95's agreement tests and the search over small inputs that found 0.1.0's bug. Timings
  are ignored here.
- **reports**: each script above at a small size, so they keep working; the pages are the `reports-quick` artifact.

[`reports.yml`](.github/workflows/reports.yml), dispatched by hand, runs the reports' own sizes and uploads each page and
its data (`report92-rust-N`, `report94-out`, `report95-out`).

## License

Apache-2.0, as Fumola.
