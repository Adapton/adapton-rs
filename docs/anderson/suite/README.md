# Tree, graph and rendering experiments

[Rake-compress chunk tuning](CHUNKS.md) · [Batch size and locality](BATCHES.md) · [Batch measurements](batch-results.md)

[Daniel Anderson, *Parallel Batch-Dynamic Algorithms*, CMU-CS-23-120 (2023)](https://csd-web-01.andrew.cmu.edu/sites/default/files/phd-thesis/CMU-CS-23-120.pdf) motivates these sequential experiments. Section numbers below refer to the dissertation. We use independence within a round to identify reusable subcomputations. We implement restricted instances and observations. The timings say nothing about parallel span or the dissertation's performance bounds.

![Speedup by workload](speedup.png)
![Cross-over by workload](crossover.png)

## How to read the measurements

[The generator](cases.py) fixes each topology and builds the same arithmetic program for both languages. Its input consists of mutable integers, gates in topological order and batches of edits. Each native executable runs this program in two ways.

* **Fresh** evaluates all gates in order into a flat array, reusing storage. This measures complete evaluation of the same program. A specialized algorithm can be faster.
* **Adapton** installs a cell and reader for each input and a named thunk per gate. One force observes the root after the whole batch. The indirect lookup gate follows a computed pointer into an earlier round, so changes can replace dependency edges. Static gates keep their wiring.

The timer includes installing the graph and the first demand at zero. Input generation, parsing, scheduling the contraction, precomputing ray hits, process launch, printing and checks are outside timing. These fine-grained graphs deliberately expose bookkeeping costs. They use a different baseline from the two native kernels in the parent directory.

Each case runs at 64, 256, 1,024, 4,096, 16,384, 65,536 and 262,144 units. List contraction and BST filter also run at 1,048,576 elements, and the greedy and randomized tree contractions at 1,048,576 vertices. A cycle makes 16 batches then undoes them in reverse order. We time three pairs, alternating which implementation runs first. Speedup uses the median ratio of total Fresh time to total Adapton time over the first cycle excluding startup. Shading spans the three ratios. Cross-over is measured at 16,384 units. It is the first batch where the median cumulative time stays below Fresh through the last measured batch, including startup. We extend the inexpensive traces at 16,384 to 32 cycles to observe late crossings. Plots zoom near the first sustained lead. The table lists the full observation window.

The sizes above 16,384 extend the original five-size sweep. They use the same executables and one 32-batch cycle per pair. The original measurements are preserved. Compare the same case across sizes. A result above 1× means repair beat Fresh at that size. Growth means the ratio increased between sizes. Some cases change a constant fraction of the input, so a rising curve is not guaranteed. Measurements on this shared machine include scheduling noise.

Each run checks every step against a Python calculation outside the timed program. Checksums summarize ordered output or a collection of queries. They are weaker than checking every element. See [samples](runs.csv) and [speedup by input size and cross-over results](results.md).

## Workloads and limits

### Contraction and tree queries (§§3.2–3.5, 4.2–4.5, 5.2 and 8.4)

* **Greedy tree and randomized tree** use identical irregular rooted binary trees on n vertices. Rake removes leaves and adds their contribution to the parent. Compress removes unary vertices by composing the two edge maps. Each map sends a child count x to bias + link × x. An independent set of eligible vertices is chosen greedily in ID order or shuffled order in each round. Two edges are cut per batch, then linked on undo. Parent traversal checks the component size at the root. This maintains cluster values on a precomputed contraction. It does not dynamically rebuild the contraction hierarchy or implement the dissertation’s specific deterministic selection algorithm.
* **Clustered RC, scattered RC and random RC** use a comb with n spine vertices and n pendant vertices. Rake a pendant into each spine vertex and compress adjacent segments. The two deterministic schedules differ only in the spacing of eight edited pendant weights. Compare contiguous updates with stride n/8. Random RC uses the clustered edits and randomized adjacent contraction. The oracle traverses the spine.
* **Forest cut/link** switches spine edges off and on in the comb. **Nearest mark** uses a min-plus summary to find the closest marked pendant from the left endpoint. A direct scan checks both.
* **Mixed path** changes a short interval of edge weights and selects the maximum over the whole path or its right half. Queries see the entire batch. This is a restricted version of interleaving path updates and queries.
* **Forest roots, LCA and list splice** use pointer doubling on n vertices. Root queries follow reparented vertices. LCA changes a sibling’s parent at fixed depth and queries lowest common ancestors of leaf pairs. List splice swaps adjacent nodes using three predecessor writes and queries the predecessor n/4 steps back at every node. Direct parent walks or reconstructing list order check aggregate answers. Binary lifting is a comparison implementation of these query workloads.

### Graphs (chapters 6–9)

* **Connectivity, MSF insertion and minimum cut** use n triangles sharing consecutive articulation vertices. Each triangle offers a direct edge and a two-edge detour. Remove and restore edges for endpoint connectivity. Inserting a cheaper parallel edge is represented by reducing the stored minimum edge weight. Kruskal and disjoint sets check forest weight and connectivity. The global minimum cut is the lightest two incident edges in any triangle, checked by enumerating local cuts. This family admits simple summaries. It avoids a general graph replacement-edge search.
* **Bipartite window and cycle-free window** use a fixed path with n optional chords. Four chords enter and expire in FIFO order, creating odd or even cycles. A full graph traversal checks the two predicates (§7.4).
* **Two-respecting cut** uses a cycle with n edges and a spanning path. A minimum cut uses the two lightest edges and crosses at most two tree edges. Compare merging pairs of minima with sorting (§9.6). This isolates a special case of the cut problem and omits tree packing.

### Sequence, filter and rendering (§10.6, Tables 10.2, 10.4–10.6)

* **List contraction** randomly contracts neighbors, dropping and restoring elements at fixed positions. **BST filter** uses a balanced partition of n ordered keys with mutable payloads, retaining values below 125. Both observe an ordered polynomial fingerprint modulo 2^30, checked by a sequential scan. These cases measure summary maintenance without materializing an output tree.
* **Local material and global light** use n primary rays in a square orthographic image of three spheres with one reflected ray. We precompute intersections and time only shading and summing integer intensities. The two traces change one sphere’s material or the shared light. The oracle sums contributions from the same hits. Expensive geometry is excluded, so shared readers can dominate even when only part of the image changes.
