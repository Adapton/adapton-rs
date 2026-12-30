# Speedup by input size

Each cell is the median Fresh / Adapton time ratio for the first 32 batches, excluding startup. Growth compares 262,144 to 16,384 for every row. A dash means the larger input was not measured.

| Case | 64 | 256 | 1,024 | 4,096 | 16,384 | 65,536 | 262,144 | 1,048,576 | Growth |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| List contraction | 0.126× | 0.388× | 0.926× | 2.783× | 8.065× | 49.126× | 174.245× | 608.447× | 21.61× |
| BST filter | 0.129× | 0.416× | 0.969× | 3.252× | 8.698× | 44.805× | 170.299× | 757.423× | 19.58× |
| Local material | 0.024× | 0.028× | 0.022× | 0.025× | 0.024× | 0.021× | 0.031× | — | 1.32× |
| Global light | 0.011× | 0.012× | 0.010× | 0.011× | 0.007× | 0.007× | 0.012× | — | 1.63× |
| Clustered RC | 0.041× | 0.137× | 0.467× | 1.701× | 5.683× | 29.984× | 142.262× | — | 25.03× |
| Scattered RC | 0.023× | 0.062× | 0.198× | 0.445× | 1.467× | 4.944× | 30.661× | — | 20.90× |
| Random RC | 0.039× | 0.137× | 0.480× | 1.619× | 4.559× | 28.536× | 167.638× | — | 36.77× |
| Forest cut/link | 0.092× | 0.295× | 0.732× | 2.218× | 5.897× | 22.080× | 106.329× | — | 18.03× |
| Nearest mark | 0.207× | 0.304× | 2.098× | 3.509× | 10.680× | 54.346× | 156.878× | — | 14.69× |
| Mixed path | 0.018× | 0.054× | 0.195× | 0.687× | 2.263× | 7.768× | 47.342× | — | 20.92× |
| Connectivity | 0.151× | 0.497× | 1.659× | 4.760× | 15.081× | 61.369× | 249.483× | — | 16.54× |
| MSF insertion | 0.212× | 0.720× | 2.308× | 6.134× | 17.145× | 87.359× | 384.597× | — | 22.43× |
| Minimum cut | 0.201× | 0.784× | 2.109× | 5.361× | 18.419× | 89.146× | 278.587× | — | 15.12× |
| Two-respecting cut | 0.062× | 0.197× | 0.575× | 1.432× | 4.994× | 21.386× | 86.744× | — | 17.37× |
| List splice | 0.030× | 0.059× | 0.122× | 0.092× | 0.098× | 0.104× | 0.101× | — | 1.03× |
| Forest roots | 0.055× | 0.193× | 0.693× | 2.333× | 7.589× | 35.205× | 105.474× | — | 13.90× |
| LCA | 0.176× | 0.641× | 2.077× | 7.253× | 39.064× | 190.163× | 699.458× | — | 17.91× |
| Bipartite window | 0.091× | 0.217× | 0.677× | 2.341× | 7.715× | 25.801× | 95.530× | — | 12.38× |
| Cycle-free window | 0.081× | 0.241× | 0.804× | 2.874× | 5.642× | 33.254× | 138.848× | — | 24.61× |
| Greedy tree | 0.098× | 0.238× | 0.644× | 1.740× | 4.672× | 19.231× | 89.913× | 573.186× | 19.24× |
| Randomized tree | 0.081× | 0.197× | 0.596× | 1.575× | 4.918× | 14.024× | 92.692× | 518.346× | 18.85× |

## Cross-over at 16,384

| Case | First sustained lead | Batches observed |
|---|---:|---:|
| List contraction | 441 | 1024 |
| BST filter | 416 | 1024 |
| Local material | Unreached | 32 |
| Global light | Unreached | 32 |
| Clustered RC | 622 | 1024 |
| Scattered RC | 1004 | 1024 |
| Random RC | 625 | 1024 |
| Forest cut/link | 602 | 1024 |
| Nearest mark | 467 | 1024 |
| Mixed path | Unreached | 1024 |
| Connectivity | 596 | 1024 |
| MSF insertion | 461 | 1024 |
| Minimum cut | 450 | 1024 |
| Two-respecting cut | 483 | 1024 |
| List splice | Unreached | 32 |
| Forest roots | Unreached | 32 |
| LCA | Unreached | 32 |
| Bipartite window | 957 | 1024 |
| Cycle-free window | 681 | 1024 |
| Greedy tree | 477 | 1024 |
| Randomized tree | 499 | 1024 |
