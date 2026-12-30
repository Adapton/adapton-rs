# Unequal-depth swaps and component roots

Five trials. Step time is the median of trial means over 256 swaps including queries. Speedups divide the stated baseline time by policy time over those swaps, paired by trial. Walk uses the same language. Rebuild is the flat Rust contraction. Cross-over gives the first sustained lead through step 256 on median cumulative curves. A dash means no lead.

## Comb · 8 queries

| Vertices | Policy | Startup ms | Step µs | Walk speedup | Walk cross-over | Rebuild speedup [range] | Rebuild cross-over | Total ms |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 65,536 | PSAC++ | 346.6553 | 238.778 | 0.2147× | — | 14.009× [13.449, 15.848] | 112 | 407.7826 |
| 65,536 | Demanded | 167.0043 | 544.869 | 0.1009× | — | 6.264× [4.214, 6.586] | 57 | 304.1703 |
| 65,536 | Rust rebuild | 3.8906 | 3413.057 | 0.01611× | — | 1.000× [1.000, 1.000] | — | 877.6331 |
| 65,536 | C++ walk | 0.1389 | 48.256 | 1× | — | 70.550× [65.190, 72.689] | 0 | 12.5045 |
| 65,536 | Rust walk | 0.5167 | 54.935 | 1× | — | 62.082× [55.679, 63.146] | 0 | 14.5444 |

## Comb · 256 queries

| Vertices | Policy | Startup ms | Step µs | Walk speedup | Walk cross-over | Rebuild speedup [range] | Rebuild cross-over | Total ms |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 65,536 | PSAC++ | 332.3807 | 270.382 | 3.29× | — | 12.533× [11.142, 14.693] | 107 | 401.9675 |
| 65,536 | Demanded | 169.9533 | 1267.694 | 0.8483× | — | 2.677× [1.922, 3.134] | 80 | 496.4228 |
| 65,536 | Rust rebuild | 4.1695 | 3324.976 | 0.3074× | — | 1.000× [1.000, 1.000] | — | 855.3632 |
| 65,536 | C++ walk | 0.9255 | 872.180 | 1× | — | 3.812× [3.295, 4.554] | 0 | 224.2206 |
| 65,536 | Rust walk | 1.4280 | 1028.056 | 1× | — | 3.253× [2.899, 3.358] | 0 | 264.6103 |

## Binary · 8 queries

| Vertices | Policy | Startup ms | Step µs | Walk speedup | Walk cross-over | Rebuild speedup [range] | Rebuild cross-over | Total ms |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 65,536 | PSAC++ | 312.2077 | 74.684 | 0.003565× | — | 31.302× [24.215, 41.822] | 138 | 331.3269 |
| 65,536 | Demanded | 87.8551 | 435.996 | 0.0007576× | — | 5.246× [3.762, 7.923] | 47 | 199.9155 |
| 65,536 | Rust rebuild | 3.0855 | 2327.880 | 0.0001446× | — | 1.000× [1.000, 1.000] | — | 599.0229 |
| 65,536 | C++ walk | 0.0993 | 0.333 | 1× | — | 6999.170× [6748.633, 12665.159] | 0 | 0.1769 |
| 65,536 | Rust walk | 0.4717 | 0.375 | 1× | — | 6917.628× [5589.299, 6968.089] | 0 | 0.5676 |

## Binary · 256 queries

| Vertices | Policy | Startup ms | Step µs | Walk speedup | Walk cross-over | Rebuild speedup [range] | Rebuild cross-over | Total ms |
|---:|---|---:|---:|---:|---:|---:|---:|---:|
| 65,536 | PSAC++ | 284.1359 | 88.725 | 0.04265× | — | 22.546× [21.277, 24.205] | 146 | 306.8495 |
| 65,536 | Demanded | 85.6043 | 995.405 | 0.005948× | — | 2.024× [1.912, 2.122] | 82 | 339.9921 |
| 65,536 | Rust rebuild | 2.8252 | 2034.126 | 0.002917× | — | 1.000× [1.000, 1.000] | — | 523.5615 |
| 65,536 | C++ walk | 0.0940 | 3.767 | 1× | — | 539.987× [527.487, 602.329] | 0 | 1.0596 |
| 65,536 | Rust walk | 0.4556 | 5.920 | 1× | — | 342.801× [337.345, 384.180] | 0 | 1.9670 |
