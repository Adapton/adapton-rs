# Chunk sizes

Two objectives matter. **Total** is median elapsed time for startup and 16 edits. **Cross-over** is the first edit from which median cumulative time stays below Fresh through edit 16. A zero means a lead from startup. Bold marks every tied minimum at full precision. The two objectives can favor different layouts.

Each randomized trial includes one Fresh replay (group 0) shared by all layouts. The number of inputs and logical positions edited stay fixed. Every answer is checked against the size sweep. Each changed chunk is copied and reevaluated in full. Per-edit time is the median of trial means excluding startup. All timing columns use medians, so the total need not equal the sum of the displayed components.

There are six trials at 65,536 units and three at 1,048,576. Small differences are sensitive to system load. See [individual timings and execution order](chunk-traces.csv). Group size counts original 256-byte blocks or individual words.

## String fingerprint · 16 MiB

Fresh took 163.74 ms through edit 16.

| Bytes per chunk | Startup (ms) | Per edit (µs) | Total (ms) | Cross-over |
|---:|---:|---:|---:|---:|
| 256 | 85.07 | 11.29 | 85.23 | 8 |
| 512 | 48.51 | 9.27 | 48.65 | 5 |
| 1,024 | 32.15 | 8.21 | 32.28 | 3 |
| 2,048 | 23.95 | 8.20 | 24.10 | 2 |
| 4,096 | 19.10 | 8.24 | 19.23 | **1** |
| 8,192 | 17.72 | 10.46 | 17.88 | **1** |
| 16,384 | 16.67 | 15.56 | 16.92 | **1** |
| 32,768 | 16.22 | 27.26 | **16.64** | **1** |
| 65,536 | 15.92 | 51.97 | 16.78 | **1** |
| 131,072 | 16.02 | 133.46 | 18.24 | **1** |
| 262,144 | 15.82 | 258.42 | 19.96 | **1** |

## String fingerprint · 256 MiB

Fresh took 2,633.69 ms through edit 16.

| Bytes per chunk | Startup (ms) | Per edit (µs) | Total (ms) | Cross-over |
|---:|---:|---:|---:|---:|
| 256 | 1,507.21 | 13.91 | 1,507.43 | 9 |
| 1,024 | 555.41 | 12.03 | 555.61 | 3 |
| 4,096 | 325.86 | 11.92 | 326.05 | 2 |
| 16,384 | 276.25 | 19.72 | 276.56 | **1** |
| 65,536 | 264.75 | 53.94 | 265.62 | **1** |
| 262,144 | 259.80 | 264.31 | **264.03** | **1** |
| 1,048,576 | 258.72 | 1,059.96 | 275.68 | **1** |

## Spellcheck · 65,536 words

Fresh took 203.14 ms through edit 16.

| Words per chunk | Startup (ms) | Per edit (µs) | Total (ms) | Cross-over |
|---:|---:|---:|---:|---:|
| 1 | 80.28 | 6.24 | 80.38 | 6 |
| 2 | 45.22 | 5.59 | 45.30 | 3 |
| 4 | 28.10 | 5.27 | 28.18 | 2 |
| 8 | 20.02 | 5.58 | 20.11 | **1** |
| 16 | 15.89 | 5.72 | 15.98 | **1** |
| 32 | 14.17 | 8.39 | 14.31 | **1** |
| 64 | 13.42 | 14.05 | 13.64 | **1** |
| 128 | 12.86 | 25.41 | **13.26** | **1** |
| 256 | 12.56 | 48.77 | 13.35 | **1** |
| 512 | 12.45 | 96.34 | 13.99 | **1** |
| 1,024 | 12.44 | 192.63 | 15.52 | **1** |

## Spellcheck · 1,048,576 words

Fresh took 3,272.24 ms through edit 16.

| Words per chunk | Startup (ms) | Per edit (µs) | Total (ms) | Cross-over |
|---:|---:|---:|---:|---:|
| 1 | 1,549.29 | 7.88 | 1,549.41 | 8 |
| 4 | 521.07 | 7.81 | 521.25 | 2 |
| 16 | 289.26 | 9.68 | 289.41 | **1** |
| 64 | 222.49 | 18.27 | 222.78 | **1** |
| 256 | 205.78 | 53.11 | **206.63** | **1** |
| 1,024 | 204.32 | 204.58 | 207.60 | **1** |
| 4,096 | 203.60 | 773.74 | 215.98 | **1** |
