# Results

Written by `summary.py`. See [README.md](README.md) for how to measure.

Measured on macOS-27.0-arm64-arm-64bit-Mach-O, 10 cores, 30 runs for each command, Heme at commit `e997d0c`, Blood v0.0.23. The machine was busy (load 130), so it gives no times: instructions and memory depend little on other work, times do. CPU time is that of the user and the system together, the median of 30 runs, on virtual machines of GitHub Actions. They share their processors with others, so a few percent mean nothing.

All numbers are medians. Instructions are in millions, peak memory is in MiB. `-`: no counterpart, or its output differs.

## hgrep

![hgrep beside bgrep. The table below has the numbers.](charts/hgrep.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-large-file` | 727.2 | 257.1 | 183.4 | 0.71 | 5.8 | 9.5 | 7.9 | 0.83 | 58.5 | 37.0 | 0.63 | 28.2 | 22.4 | 0.80 |
| `regex-large-file` | 1,507.4 | 1,271.9 | 1,100.8 | 0.87 | 6.5 | 7.9 | 6.2 | 0.79 | 153.4 | 119.3 | 0.78 | 117.9 | 102.1 | 0.87 |
| `walk-literal` | 6,495.1 | 6,014.5 | 5,827.2 | 0.97 | 6.9 | 6.9 | 4.5 | 0.65 | 82.0 | 67.1 | 0.82 | 91.2 | 82.5 | 0.91 |
| `walk-ignore-case-sorted` | 6,881.4 | 6,006.4 | 5,841.0 | 0.97 | 6.5 | 7.7 | 5.2 | 0.68 | 79.5 | 71.5 | 0.90 | 91.5 | 85.0 | 0.93 |
| `multiline-literal-prefix` | 847.0 | 237.4 | 217.8 | 0.92 | 101.0 | 100.6 | 99.4 | 0.99 | 26.5 | 20.7 | 0.78 | 11.3 | 9.4 | 0.83 |

Binary: 3.0 MiB, Blood 3.4 MiB.

Original: rg 13.0.0.

## hfd

![hfd beside bfd. The table below has the numbers.](charts/hfd.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `list-everything` | 4,083.6 | 3,346.2 | 3,585.7 | 1.07 | 12.4 | 5.5 | 4.2 | 0.76 | 58.6 | 54.9 | 0.94 | 88.5 | 84.7 | 0.96 |
| `glob-with-ignore-rules` | 4,296.6 | 3,214.3 | 2,989.9 | 0.93 | 11.5 | 6.1 | 4.5 | 0.73 | 54.8 | 49.1 | 0.90 | 78.6 | 71.5 | 0.91 |
| `regex` | 2,942.2 | 3,248.1 | 3,020.6 | 0.93 | 11.2 | 5.6 | 4.3 | 0.78 | 57.3 | 53.8 | 0.94 | 86.4 | 83.0 | 0.96 |
| `size-filter` | 7,250.8 | 6,221.0 | 5,120.1 | 0.82 | 10.4 | 5.9 | 4.6 | 0.78 | 173.9 | 166.7 | 0.96 | 273.6 | 266.8 | 0.98 |

Binary: 1.7 MiB, Blood 2.0 MiB.

Original: fd 10.4.2.

## hdu

![hdu beside bdu. The table below has the numbers.](charts/hdu.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `total of a nested tree` | 5,337.1 | 2,947.3 | 3,044.0 | 1.03 | 1.4 | 5.7 | 4.5 | 0.78 | 125.0 | 123.4 | 0.99 | 183.7 | 183.5 | 1.00 |
| `every directory of a nested tree` | 3,577.9 | 2,718.7 | 2,523.5 | 0.93 | 1.4 | 5.9 | 4.6 | 0.77 | 126.9 | 125.9 | 0.99 | 183.4 | 182.8 | 1.00 |
| `all paths, largest first` | - | 3,977.4 | 3,851.9 | 0.97 | - | 24.1 | 22.3 | 0.92 | 163.5 | 157.0 | 0.96 | 217.0 | 212.6 | 0.98 |
| `total of one flat directory` | 763.0 | 372.1 | 365.1 | 0.98 | 13.7 | 3.0 | 2.5 | 0.81 | 66.9 | 65.7 | 0.98 | 76.1 | 74.7 | 0.98 |

Binary: 1.5 MiB, Blood 1.7 MiB.

Original: du of macOS.

## hjq

![hjq beside bjq. The table below has the numbers.](charts/hjq.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ndjson-select-project` | 16,534.1 | 1,366.4 | 1,272.2 | 0.93 | 3.1 | 3.7 | 3.0 | 0.82 | 137.1 | 128.0 | 0.93 | 81.7 | 75.2 | 0.92 |
| `ndjson-regex-raw` | 27,860.5 | 5,823.7 | 5,626.9 | 0.97 | 3.7 | 4.7 | 3.8 | 0.80 | 582.6 | 603.5 | 1.04 | 425.9 | 464.6 | 1.09 |
| `array-group-aggregate` | 11,122.1 | 4,322.4 | 4,005.3 | 0.93 | 391.4 | 387.4 | 382.6 | 0.99 | 676.5 | 644.6 | 0.95 | 573.5 | 556.6 | 0.97 |
| `array-pretty-print` | 28,806.0 | 1,351.8 | 1,186.0 | 0.88 | 392.5 | 35.0 | 34.7 | 0.99 | 133.2 | 124.2 | 0.93 | 82.9 | 77.3 | 0.93 |

Binary: 2.8 MiB, Blood 3.1 MiB.

Original: jq 1.8.2.

## hawk

![hawk beside bawk. The table below has the numbers.](charts/hawk.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-sum` | 14,129.1 | 1,029.2 | 901.5 | 0.88 | 2.0 | 4.2 | 3.3 | 0.80 | 104.3 | 87.3 | 0.84 | 58.5 | 46.2 | 0.79 |
| `regex-gsub` | 16,550.7 | 972.3 | 882.8 | 0.91 | 1.5 | 4.2 | 3.6 | 0.84 | 90.7 | 82.5 | 0.91 | 51.6 | 45.2 | 0.88 |
| `literal-filter` | 16,153.7 | 71.1 | 63.1 | 0.89 | 1.4 | 3.7 | 2.9 | 0.77 | 10.9 | 10.7 | 0.99 | 5.9 | 5.3 | 0.89 |
| `interpreter-loop` | 13,640.3 | 6,029.8 | 5,721.1 | 0.95 | 1.9 | 3.6 | 2.9 | 0.82 | 496.4 | 397.4 | 0.80 | 309.5 | 246.6 | 0.80 |
| `print-fields` | 13,890.5 | 144.8 | 150.5 | 1.04 | 1.4 | 3.7 | 3.1 | 0.83 | 15.3 | 15.8 | 1.03 | 8.3 | 8.5 | 1.02 |
| `count-field` | 12,588.4 | 237.9 | 234.6 | 0.99 | 1.4 | 3.5 | 2.8 | 0.80 | 22.5 | 22.2 | 0.98 | 14.0 | 13.4 | 0.96 |
| `gsub-print` | 21,471.4 | 225.0 | 210.7 | 0.94 | 1.5 | 4.2 | 3.3 | 0.79 | 23.5 | 22.7 | 0.97 | 16.6 | 16.0 | 0.96 |
| `sum-loop` | 6,773.9 | 1,108.3 | 1,117.4 | 1.01 | 1.4 | 3.4 | 2.7 | 0.79 | 81.3 | 80.9 | 1.00 | 58.7 | 58.7 | 1.00 |

Binary: 1.9 MiB, Blood 2.4 MiB.

Original: awk of macOS.

## hcsv

![hcsv beside bcsv. The table below has the numbers.](charts/hcsv.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `filter-plain` | - | 233.8 | 215.0 | 0.92 | - | 3.0 | 2.6 | 0.85 | 37.4 | 34.6 | 0.92 | 17.6 | 16.4 | 0.93 |
| `stats-quoted` | - | 645.5 | 456.8 | 0.71 | - | 2.8 | 2.4 | 0.83 | 63.3 | 49.7 | 0.79 | 39.2 | 26.7 | 0.68 |
| `select-quoted` | - | 700.9 | 494.9 | 0.71 | - | 2.9 | 2.5 | 0.84 | 62.2 | 48.4 | 0.78 | 39.9 | 27.6 | 0.69 |
| `to-json-plain` | - | 450.1 | 391.4 | 0.87 | - | 2.9 | 2.5 | 0.86 | 45.6 | 42.4 | 0.93 | 18.2 | 18.5 | 1.01 |

Binary: 1.3 MiB, Blood 1.6 MiB.

## hdiff

![hdiff beside bdiff. The table below has the numbers.](charts/hdiff.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `unified-scattered-edits` | 1,318.6 | 55.3 | 52.4 | 0.95 | 89.5 | 27.7 | 27.4 | 0.99 | 7.9 | 7.5 | 0.96 | 5.8 | 5.8 | 1.01 |
| `ignore-white-space` | 4,137.3 | 190.7 | 178.9 | 0.94 | 89.6 | 49.6 | 49.3 | 0.99 | 28.3 | 27.5 | 0.97 | 20.9 | 20.3 | 0.97 |
| `repetitive-rewrite` | - | 7,200.8 | 7,201.5 | 1.00 | - | 5.9 | 5.5 | 0.93 | 478.7 | 485.6 | 1.01 | 369.0 | 347.7 | 0.94 |
| `side-by-side` | - | 216.4 | 169.2 | 0.78 | - | 31.0 | 30.6 | 0.99 | 20.2 | 15.7 | 0.78 | 12.7 | 10.9 | 0.86 |

Binary: 0.8 MiB, Blood 1.1 MiB.

Original: diff of macOS.

## hsort

![hsort beside bsort. The table below has the numbers.](charts/hsort.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `log-lines` | 1,443.1 | 233.9 | 215.1 | 0.92 | 57.2 | 45.5 | 45.9 | 1.01 | 59.4 | 54.1 | 0.91 | 54.4 | 51.7 | 0.95 |
| `numeric-one-thread` | 10,886.3 | 468.8 | 452.9 | 0.97 | 183.8 | 50.9 | 50.5 | 0.99 | 87.3 | 92.3 | 1.06 | 62.7 | 67.9 | 1.08 |
| `two-csv-keys` | 11,081.7 | 478.3 | 454.3 | 0.95 | 149.4 | 63.9 | 63.9 | 1.00 | 83.5 | 81.2 | 0.97 | 82.4 | 81.1 | 0.98 |
| `spill-with-8m-buffer` | 2,840.4 | 746.1 | 594.4 | 0.80 | 15.9 | 7.5 | 7.1 | 0.94 | 84.4 | 74.6 | 0.88 | 54.5 | 48.2 | 0.88 |

Binary: 0.6 MiB, Blood 0.8 MiB.

Original: sort of macOS.

## htoml

![htoml beside btoml. The table below has the numbers.](charts/htoml.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `json` | - | 177.5 | 162.4 | 0.92 | - | 28.3 | 27.9 | 0.99 | 23.6 | 20.7 | 0.88 | 13.4 | 11.8 | 0.88 |
| `check` | - | 227.2 | 200.6 | 0.88 | - | 17.5 | 16.6 | 0.95 | 29.3 | 23.9 | 0.82 | 17.5 | 14.0 | 0.80 |
| `fmt` | - | 252.9 | 217.5 | 0.86 | - | 22.8 | 21.8 | 0.95 | 30.1 | 26.9 | 0.89 | 21.1 | 16.6 | 0.79 |
| `set` | - | 892.9 | 716.8 | 0.80 | - | 122.1 | 92.8 | 0.76 | 127.0 | 112.7 | 0.89 | 117.5 | 87.9 | 0.75 |
| `check-60-files-memory` | - | 2,198.8 | 1,817.1 | 0.83 | - | 21.5 | 21.0 | 0.97 | 210.9 | 186.9 | 0.89 | 134.0 | 96.1 | 0.72 |
| `fmt-check-60-files-memory` | - | 5,419.4 | 4,418.7 | 0.82 | - | 31.5 | 31.5 | 1.00 | 510.6 | 445.5 | 0.87 | 308.1 | 215.9 | 0.70 |

Binary: 1.2 MiB, Blood 1.2 MiB.

## hpm

![hpm beside bpm. The table below has the numbers.](charts/hpm.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `json snapshot` | - | 159.9 | 151.6 | 0.95 | - | 5.4 | 5.1 | 0.94 | 6.9 | 6.8 | 0.99 | 9.5 | 9.4 | 0.99 |
| `filtered plain snapshot` | - | 143.4 | 140.7 | 0.98 | - | 4.6 | 4.2 | 0.92 | 6.9 | 6.8 | 0.98 | 9.5 | 9.2 | 0.97 |

Binary: 1.2 MiB, Blood 1.3 MiB.

## hbat

![hbat beside bbat. The table below has the numbers.](charts/hbat.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `highlight-rust` | - | 939.6 | 888.3 | 0.95 | - | 16.8 | 16.3 | 0.97 | 61.9 | 58.7 | 0.95 | 35.7 | 32.6 | 0.91 |
| `decorated-json` | - | 508.3 | 510.9 | 1.01 | - | 15.7 | 15.1 | 0.96 | 30.3 | 30.4 | 1.00 | 19.4 | 18.4 | 0.95 |
| `small-file` | - | 17.8 | 16.2 | 0.91 | - | 2.9 | 2.4 | 0.83 | 0.9 | 0.8 | 0.87 | 0.7 | 0.6 | 0.79 |
| `plain-pipe` | 5,206.5 | 17.8 | 16.2 | 0.91 | 8.2 | 2.8 | 2.2 | 0.78 | 0.8 | 0.7 | 0.90 | 0.7 | 0.5 | 0.76 |

Binary: 1.1 MiB, Blood 1.3 MiB.

Original: bat 0.22.1.

## hfzf

![hfzf beside bfzf. The table below has the numbers.](charts/hfzf.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `fuzzy` | 2,528.7 | 178.3 | 153.8 | 0.86 | 12.3 | 27.5 | 26.8 | 0.97 | 35.4 | 34.6 | 0.98 | 28.6 | 26.7 | 0.94 |
| `fuzzy-top-100-score` | - | 227.4 | 193.8 | 0.85 | - | 26.8 | 26.2 | 0.98 | 39.3 | 37.1 | 0.95 | 33.4 | 33.1 | 0.99 |
| `terms` | 5,353.7 | 154.6 | 142.3 | 0.92 | 12.7 | 27.2 | 26.3 | 0.97 | 31.2 | 29.6 | 0.95 | 24.5 | 24.0 | 0.98 |
| `no-sort` | - | 164.3 | 135.7 | 0.83 | - | 25.8 | 25.4 | 0.99 | 30.2 | 29.7 | 0.99 | 21.6 | 20.9 | 0.97 |

Binary: 0.9 MiB, Blood 1.1 MiB.

Original: fzf.

## hhash

![hhash beside bhash. The table below has the numbers.](charts/hhash.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `blake3-256mb` | - | 1,463.7 | 1,368.1 | 0.93 | - | 7.7 | 6.6 | 0.86 | 230.2 | 210.2 | 0.91 | 106.5 | 105.8 | 0.99 |
| `sha256-256mb` | 974.4 | 531.1 | 533.4 | 1.00 | 1.6 | 258.4 | 258.0 | 1.00 | 162.6 | 162.5 | 1.00 | 126.5 | 128.7 | 1.02 |
| `check-2000-small-files` | 892.3 | 491.6 | 490.6 | 1.00 | 2.0 | 3.6 | 2.9 | 0.82 | 26.0 | 25.1 | 0.96 | 27.2 | 26.1 | 0.96 |

Binary: 0.7 MiB, Blood 0.9 MiB.

Original: sha256sum of macOS.

## hloc

![hloc beside blood-loc. The table below has the numbers.](charts/hloc.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `tree-12000-files` | 13,450.4 | 5,778.7 | 5,652.7 | 0.98 | 9.9 | 4.7 | 3.3 | 0.71 | 133.4 | 131.0 | 0.98 | 146.5 | 151.3 | 1.03 |
| `files-json` | - | 5,637.9 | 5,675.7 | 1.01 | - | 9.2 | 7.0 | 0.76 | 139.7 | 136.4 | 0.98 | 151.2 | 154.7 | 1.02 |

Binary: 0.9 MiB, Blood 1.2 MiB.

Original: tokei 12.1.2.

## hsd

![hsd beside blood-sd. The table below has the numbers.](charts/hsd.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `no-match` | - | 57.3 | 38.8 | 0.68 | - | 2.8 | 2.5 | 0.87 | 14.8 | 10.3 | 0.70 | 5.2 | 5.2 | 1.00 |
| `literal-in-place` | - | 111.5 | 73.8 | 0.66 | - | 3.2 | 2.8 | 0.87 | 27.5 | 19.2 | 0.70 | 15.8 | 15.8 | 1.00 |
| `captures-in-place` | - | 96.6 | 92.0 | 0.95 | - | 3.2 | 2.8 | 0.87 | 19.8 | 19.6 | 0.99 | 15.5 | 15.9 | 1.03 |
| `preview` | - | 62.6 | 58.5 | 0.93 | - | 31.1 | 30.6 | 0.98 | 19.5 | 18.3 | 0.94 | 15.5 | 15.5 | 1.00 |
| `captures-in-place-general` | - | 15,015.6 | 13,559.9 | 0.90 | - | 3.9 | 3.7 | 0.96 | 1099.4 | 979.7 | 0.89 | 695.4 | 618.6 | 0.89 |
| `preview-json` | - | 1,280.0 | 1,131.7 | 0.88 | - | 116.0 | 114.3 | 0.99 | 127.8 | 114.3 | 0.89 | 87.2 | 87.8 | 1.01 |
| `preview-many-files-rss` | - | 7,806.7 | 6,537.2 | 0.84 | - | 369.5 | 368.9 | 1.00 | 981.0 | 891.5 | 0.91 | 763.2 | 708.3 | 0.93 |
| `preview-many-files-captures-rss` | - | 8,605.8 | 7,864.3 | 0.91 | - | 143.3 | 144.0 | 1.01 | 732.2 | 680.5 | 0.93 | 495.2 | 471.0 | 0.95 |

Binary: 1.4 MiB, Blood 1.4 MiB.

## hmd

![hmd beside bmd. The table below has the numbers.](charts/hmd.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `mixed-gfm-html` | - | 603.5 | 520.9 | 0.86 | - | 2.9 | 2.6 | 0.92 | 53.2 | 46.5 | 0.87 | 38.7 | 34.5 | 0.89 |
| `mixed-ansi` | - | 786.3 | 753.8 | 0.96 | - | 2.7 | 2.7 | 0.99 | 70.0 | 64.1 | 0.92 | 50.8 | 43.6 | 0.86 |
| `prose-html` | - | 74.9 | 67.2 | 0.90 | - | 2.6 | 2.3 | 0.91 | 6.8 | 5.9 | 0.87 | 3.2 | 2.6 | 0.81 |
| `late-definition-html` | - | 703.7 | 608.3 | 0.86 | - | 3.7 | 3.3 | 0.91 | 62.5 | 54.8 | 0.88 | 44.4 | 38.6 | 0.87 |
| `distinct-headings-html-rss` | - | 1,758.9 | 1,542.8 | 0.88 | - | 15.1 | 14.6 | 0.96 | 161.3 | 146.1 | 0.91 | 125.8 | 104.6 | 0.83 |

Binary: 1.0 MiB, Blood 1.0 MiB.

## hsed

![hsed beside bsed. The table below has the numbers.](charts/hsed.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-global` | 6,808.7 | 106.5 | 63.2 | 0.59 | 1.4 | 4.2 | 3.8 | 0.92 | 20.2 | 11.9 | 0.59 | 6.3 | 6.0 | 0.95 |
| `regex-captures` | 15,434.8 | 233.9 | 210.0 | 0.90 | 1.4 | 4.5 | 4.1 | 0.92 | 22.5 | 21.9 | 0.97 | 15.0 | 14.5 | 0.96 |
| `filter` | 4,724.5 | 511.7 | 483.9 | 0.95 | 1.3 | 3.4 | 3.3 | 0.95 | 40.0 | 38.2 | 0.96 | 26.3 | 25.5 | 0.97 |
| `general-path` | 4,416.6 | 675.2 | 614.4 | 0.91 | 1.4 | 3.9 | 3.5 | 0.89 | 72.7 | 65.0 | 0.89 | 31.0 | 30.0 | 0.97 |
| `regex-captures-general` | 16,112.3 | 16,445.6 | 14,912.3 | 0.91 | 1.5 | 4.6 | 4.3 | 0.93 | 1236.4 | 1135.4 | 0.92 | 781.8 | 692.6 | 0.89 |

Binary: 1.2 MiB, Blood 1.2 MiB.

Original: sed of macOS.

## hsqlite

![hsqlite beside bsqlite. The table below has the numbers.](charts/hsqlite.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-by-scan` | 1,324.6 | 410.8 | 367.4 | 0.89 | 11.4 | 17.1 | 15.4 | 0.90 | 43.2 | 39.5 | 0.91 | 28.9 | 25.8 | 0.89 |
| `dump-300000-rows` | 2,422.3 | 884.2 | 728.0 | 0.82 | 11.5 | 17.1 | 15.3 | 0.90 | 85.7 | 71.5 | 0.83 | 62.0 | 48.9 | 0.79 |
| `indexed-lookups` | 269.6 | 353.3 | 300.3 | 0.85 | 11.4 | 16.4 | 14.6 | 0.89 | 54.4 | 45.4 | 0.83 | 36.3 | 28.5 | 0.78 |
| `insert-select-memory` | 481.5 | 1,341.6 | 1,004.7 | 0.75 | 4.6 | 36.1 | 31.4 | 0.87 | 122.7 | 86.8 | 0.71 | 90.4 | 61.8 | 0.68 |
| `join-rowid` | 452.3 | 469.5 | 405.2 | 0.86 | 11.4 | 16.3 | 14.6 | 0.90 | 77.9 | 68.5 | 0.88 | 49.3 | 43.1 | 0.87 |
| `window-row-number` | 2,924.7 | 2,410.4 | 1,858.1 | 0.77 | 11.5 | 200.8 | 188.5 | 0.94 | 444.0 | 247.5 | 0.56 | 382.6 | 159.9 | 0.42 |
| `union-except` | 393.7 | 2,716.8 | 1,635.5 | 0.60 | 12.1 | 106.3 | 94.6 | 0.89 | 671.2 | 325.9 | 0.49 | 510.0 | 189.5 | 0.37 |
| `long-text-functions` | 1,969.7 | 6,565.6 | 2,726.1 | 0.42 | 11.5 | 16.4 | 14.8 | 0.90 | 871.6 | 263.3 | 0.30 | 106.1 | 125.9 | 1.19 |
| `fts5-build-and-match` | 239.7 | 3,956.9 | 2,697.4 | 0.68 | 5.2 | 14.4 | 11.4 | 0.79 | 326.3 | 220.0 | 0.67 | 223.7 | 150.5 | 0.67 |
| `wal-update-all` | 1,017.1 | 9,145.5 | 6,643.8 | 0.73 | 21.0 | 29.6 | 27.7 | 0.94 | 910.6 | 612.6 | 0.67 | 658.5 | 489.6 | 0.74 |
| `repeated-join` | 7,003.7 | 7,045.5 | 5,376.9 | 0.76 | 7.8 | 37.4 | 28.5 | 0.76 | 1265.8 | 843.2 | 0.67 | 486.3 | 317.6 | 0.65 |

Binary: 4.2 MiB, Blood 4.4 MiB.

Original: sqlite3 of macOS.

## hwc

![hwc beside bwc. The table below has the numbers.](charts/hwc.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `default-ascii-90mb` | 3,469.4 | 148.5 | 108.1 | 0.73 | 2.3 | 4.7 | 4.1 | 0.87 | 23.1 | 17.0 | 0.74 | 9.0 | 10.1 | 1.13 |
| `lines-ascii-90mb` | 866.0 | 49.1 | 48.3 | 0.98 | 2.3 | 4.7 | 4.1 | 0.87 | 10.6 | 9.9 | 0.94 | 7.3 | 9.2 | 1.25 |
| `chars-mixed` | 6,756.9 | 115.5 | 116.3 | 1.01 | 2.3 | 4.8 | 4.1 | 0.87 | 19.1 | 17.4 | 0.91 | 8.4 | 9.3 | 1.11 |
| `words-and-max-line-mixed` | - | 768.2 | 770.7 | 1.00 | - | 4.8 | 4.2 | 0.87 | 98.4 | 96.7 | 0.98 | 46.9 | 47.8 | 1.02 |

Binary: 0.6 MiB, Blood 0.9 MiB.

Original: wc of macOS.

## hbench

![hbench beside bbench. The table below has the numbers.](charts/hbench.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `analyze-16000-samples` | - | 2,516.1 | 1,687.8 | 0.67 | - | 18.1 | 22.2 | 1.23 | 383.1 | 377.1 | 0.98 | 189.3 | 186.1 | 0.98 |
| `launch-200-times` | - | 314.2 | 286.1 | 0.91 | - | 3.5 | 3.2 | 0.92 | 110.3 | 109.8 | 1.00 | 88.8 | 87.5 | 0.98 |

Binary: 1.4 MiB, Blood 1.6 MiB.
