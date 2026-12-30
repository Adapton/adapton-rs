# Cut, link and subtree moves in branching forests

[Speedup and cross-over tables](results.md) · [Raw measurements](samples.csv) · [Driver and oracle](run.py) · [Independent regression traces](check.py)

How much can we reuse when an entire branch changes parents? This experiment extends the [comb forest](../forest/README.md) to ordered rooted trees of arbitrary degree. It uses the Euler-tour representation discussed by Daniel Anderson in [*Parallel Batch-Dynamic Algorithms*](https://csd-web-01.andrew.cmu.edu/sites/default/files/phd-thesis/CMU-CS-23-120.pdf), Carnegie Mellon University, June 2023, CMU-CS-23-120, §6.3.2, and the contraction and change propagation ideas in chapters 3–5 and 10.

![Repair speedup by input size](speedup.png)
![Cumulative time by edit](crossover.png)

## Edits and observations

Start with eight trees of equal size. In each group of four there is a random recursive tree, a binary tree, a tree with long unary runs, and a tree with a high-degree root. The size parameter counts all vertices across the eight trees. It ranges from 16,384 to 1,048,576. Node weights are positive and fixed.

Each of the first four trees is paired with one of the last four. First detach a large child subtree into a separate component, then link it under an interior vertex of the paired tree. Next reparent a branch within that tree. Finally move the transferred subtree back under the first root. This gives 16 separately observed edits. Replay inverse operations in reverse order, including restoration of sibling order, for 32 edits total.

Each demand covers either the first original root or all eight original roots. For each root, observe component size, total weight, maximum root-to-leaf path weight, height in vertices and the subtree sum at an initially selected landmark. The landmark stays attached to its vertex identity, including while detached. A detached component has no additional root query. Moving a branch within a component preserves size and total but can change the other answers.

The driver generates valid edits and supplies stable entry and exit handles and a destination position. It excludes choosing a legal parent, cycle checks, initial tree generation and initial tour construction from timing. The native implementations update successor and predecessor links inside the timer. The native interface assumes valid moves, a forest with eight equal initial components, and original roots that remain roots. It does not handle unrooted rerooting or general graph connectivity.

## Representation

A depth-first traversal emits a positive entry token and a negative exit token of equal magnitude for each vertex. A subtree occupies one contiguous logical interval. Its tokens keep stable IDs even when their order changes. A cut unlinks the interval, a link inserts it after a destination token, and a reparenting does both before one demand. At most three successor links change. A predecessor array locates the splice points. Cells hold pages of 64 tokens. Each affected page is copied and published once per edit. Cuts can occur inside a page at any vertex.

Summaries store token count, positive sum, signed weight and depth balances and their prefix maxima. To concatenate two intervals, add balances and take the larger of the left maximum and the right maximum shifted by the left balance. In a complete component, these maxima give path weight and height. For the landmark, sum positive entries up to its matching exit. These ordered reductions are sequential.

The hierarchy groups successive pages by either regular power-of-two boundaries or boundaries selected by a fixed hash of the original page ID. Interior links can jump between pages. The target widths 64, 256, 1,024 and 4,096 count tour events, not vertices. The actual number of events changes with edits and boundary choices. The hash uses one fixed seed. This is an Euler-tour reduction, distinct from dynamically rebuilding a full rake-compress tree.

| Naming policy | Memoized summaries |
|---|---|
| Position | Current offset and level, private to each traversal |
| Vertex leaves | Stable entry or exit token at the bottom level only, with upper levels recomposed directly |
| Private rounds | Stable starting token and level, private to each traversal |
| Shared rounds | Stable starting token and level, shared among complete component queries |

Landmark queries use separate namespaces because each has its own stopping token. Position versus private rounds isolates positional identity. Private versus shared rounds tests reuse across component boundaries. The leaf-only policy also changes how many levels are memoized.

## Measurement

Fresh evaluates the same contraction from scratch using the same schedule and target width. Direct walk follows the tour without intermediate levels. Both read flat pages. Incremental modes pay for constructing all page cells and first demand at step zero. The initial common tour and command parsing are excluded. Each edit includes rewiring and demand. Use the [parent study’s machine and compiler setup](../README.md). CPU 2, AC power, powersave governor. System load varied during collection.

The plot fixes target width at 1,024. Speedup is the median of three paired ratios of total Fresh time to incremental time across all 32 edits, excluding startup. The cross-over plot uses shared rounds at the maximum size. Its marker shows the first step whose cumulative median stays ahead of Fresh through step 32. The tables minimize cumulative time through the first 16 edits and independently find every width tied for earliest cross-over against each baseline. These are measurements on one timed trace per size.

The independent Python oracle stores explicit child lists and parent pointers and recomputes summaries along changed ancestor paths. Every observation checks every demanded scalar, including undo steps. A fourth replay records work outside timing. Page reads count calls to get, including repeated visits. The separate check program uses full DFS after every edit on two more traces with chains, stars, leaf moves and branch moves.

## Reproduce

From the repository root run

```sh
cargo build --release --locked -p adapton-bench --bin anderson_trees
driver="$PWD/target/release/anderson_trees"
cd docs/anderson
(cd trees && python3 -B check.py "$driver")
(cd trees && taskset -c 2 python3 -B run.py "$driver")
python3 -B plot_forest.py --trees > trees/results.md
```
