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

## Collections

`list` (cells linked by name, with an editor) and `level_tree` (Pugh and Teitelbaum's level trees; the chunked merge
sort with the balanced cut and lazy merges; demand stopped at a level boundary) are Fumola's `List` and `levelTree`,
ported with the same names, shapes and costs. Symbols hash exactly as Fumola's do, so the same input gives the same
levels, chunks and trees in both.

## Hazel report 92, in Rust

[Hazel report 92](https://matthewhammer.org/hazel/reports/092/) measures Fumola's demand-driven sort when a program
demands only a prefix of the sorted output. `src/bin/report92.rs` is its bench, here; `tools/report92/run.py` runs its
sweeps and draws its figures and tables, with the same renderer as Fumola's:

```
python3 tools/report92/run.py --quick    # seconds
python3 tools/report92/run.py            # report 92's sizes
```

[Hazel report 93](https://matthewhammer.org/hazel/reports/093/) sets the two languages side by side.

## License

Apache-2.0, as Fumola.
