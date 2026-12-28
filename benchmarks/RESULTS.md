# Results

Written by `summary.py`. See [README.md](README.md) for how to measure.

Measured on macOS-27.0-arm64-arm-64bit-Mach-O, 10 cores, 30 runs for each command, Heme at commit `ecbc94a`, Blood v0.0.25. The machine was busy (load 158), so it gives no times: instructions and memory depend little on other work, times do. CPU time is that of the user and the system together, the median of 30 runs, on virtual machines of GitHub Actions. They share their processors with others, so a few percent mean nothing.

All numbers are medians. Instructions are in millions, peak memory is in MiB. `-`: no counterpart, or its output differs.

## hgrep

![hgrep beside bgrep. The table below has the numbers.](charts/hgrep.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-large-file` | 728.1 | 229.4 | 184.9 | 0.81 | 5.8 | 9.0 | 7.9 | 0.87 | 48.9 | 34.6 | 0.71 | 20.6 | 20.0 | 0.97 |
| `regex-large-file` | 1,507.8 | 1,266.8 | 1,099.0 | 0.87 | 6.5 | 7.3 | 6.3 | 0.86 | 154.8 | 116.3 | 0.75 | 111.5 | 95.6 | 0.86 |
| `walk-literal` | 5,375.9 | 5,276.5 | 5,264.7 | 1.00 | 6.9 | 6.4 | 4.6 | 0.71 | 70.9 | 62.1 | 0.88 | 75.6 | 72.5 | 0.96 |
| `walk-ignore-case-sorted` | 6,909.5 | 5,846.8 | 5,544.3 | 0.95 | 6.5 | 7.7 | 5.4 | 0.71 | 67.7 | 64.9 | 0.96 | 76.9 | 74.6 | 0.97 |
| `multiline-literal-prefix` | 846.3 | 207.9 | 217.7 | 1.05 | 101.0 | 100.2 | 99.4 | 0.99 | 18.3 | 18.6 | 1.02 | 9.7 | 8.6 | 0.89 |

Binary: 3.1 MiB, Blood 3.4 MiB.

Original: rg 13.0.0.

## hfd

![hfd beside bfd. The table below has the numbers.](charts/hfd.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `list-everything` | 3,126.9 | 2,566.5 | 2,460.6 | 0.96 | 12.5 | 5.4 | 4.3 | 0.80 | 52.1 | 49.6 | 0.95 | 77.4 | 75.0 | 0.97 |
| `glob-with-ignore-rules` | 3,398.7 | 2,076.7 | 2,058.3 | 0.99 | 11.9 | 6.1 | 4.5 | 0.75 | 48.0 | 43.0 | 0.90 | 67.7 | 61.7 | 0.91 |
| `regex` | 2,847.0 | 2,441.0 | 2,423.8 | 0.99 | 11.4 | 5.5 | 4.4 | 0.81 | 49.9 | 47.6 | 0.96 | 75.9 | 72.7 | 0.96 |
| `size-filter` | 5,800.9 | 3,908.9 | 3,865.1 | 0.99 | 10.9 | 5.8 | 4.8 | 0.82 | 156.9 | 152.7 | 0.97 | 257.7 | 249.9 | 0.97 |

Binary: 1.8 MiB, Blood 2.1 MiB.

Original: fd 10.4.2.

## hdu

![hdu beside bdu. The table below has the numbers.](charts/hdu.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `total of a nested tree` | 2,853.8 | 1,830.7 | 1,828.2 | 1.00 | 1.4 | 5.7 | 4.5 | 0.80 | 109.2 | 107.1 | 0.98 | 170.7 | 170.4 | 1.00 |
| `every directory of a nested tree` | 3,137.3 | 1,777.1 | 1,806.1 | 1.02 | 1.4 | 5.8 | 4.7 | 0.81 | 109.2 | 109.8 | 1.01 | 168.5 | 167.9 | 1.00 |
| `all paths, largest first` | - | 1,900.3 | 1,888.2 | 0.99 | - | 23.2 | 21.5 | 0.93 | 143.6 | 140.1 | 0.98 | 194.8 | 194.1 | 1.00 |
| `total of one flat directory` | 755.7 | 365.8 | 361.0 | 0.99 | 13.6 | 3.0 | 2.5 | 0.84 | 52.1 | 51.7 | 0.99 | 63.6 | 59.7 | 0.94 |

Binary: 1.6 MiB, Blood 1.8 MiB.

Original: du of macOS.

## hjq

![hjq beside bjq. The table below has the numbers.](charts/hjq.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ndjson-select-project` | 16,539.1 | 1,328.7 | 1,276.8 | 0.96 | 3.1 | 3.5 | 3.1 | 0.89 | 133.7 | 127.3 | 0.95 | 72.6 | 70.7 | 0.97 |
| `ndjson-regex-raw` | 27,860.3 | 5,708.3 | 5,660.9 | 0.99 | 3.7 | 4.6 | 3.8 | 0.83 | 585.8 | 610.8 | 1.04 | 400.6 | 441.4 | 1.10 |
| `array-group-aggregate` | 11,151.0 | 3,583.8 | 3,420.3 | 0.95 | 392.3 | 379.9 | 376.6 | 0.99 | 548.0 | 543.2 | 0.99 | 515.3 | 526.1 | 1.02 |
| `array-pretty-print` | 28,785.5 | 1,364.0 | 1,185.1 | 0.87 | 392.8 | 35.0 | 34.7 | 0.99 | 134.1 | 121.9 | 0.91 | 80.4 | 75.0 | 0.93 |

Binary: 3.0 MiB, Blood 3.3 MiB.

Original: jq 1.8.2.

## hawk

![hawk beside bawk. The table below has the numbers.](charts/hawk.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-sum` | 14,131.0 | 995.0 | 892.6 | 0.90 | 1.9 | 4.1 | 3.3 | 0.80 | 104.8 | 84.9 | 0.81 | 54.2 | 44.7 | 0.82 |
| `regex-gsub` | 16,545.7 | 953.3 | 895.8 | 0.94 | 1.5 | 4.1 | 3.6 | 0.89 | 88.8 | 83.5 | 0.94 | 48.0 | 43.0 | 0.90 |
| `literal-filter` | 16,147.9 | 70.1 | 63.0 | 0.90 | 1.4 | 3.5 | 2.8 | 0.81 | 10.7 | 10.3 | 0.96 | 5.1 | 4.6 | 0.90 |
| `interpreter-loop` | 13,638.9 | 6,121.8 | 5,696.4 | 0.93 | 1.8 | 3.5 | 2.9 | 0.84 | 488.5 | 383.1 | 0.78 | 296.4 | 232.2 | 0.78 |
| `print-fields` | 13,879.1 | 143.5 | 150.0 | 1.05 | 1.4 | 3.7 | 3.0 | 0.83 | 15.0 | 15.5 | 1.04 | 7.6 | 7.5 | 0.98 |
| `count-field` | 12,582.6 | 233.1 | 234.0 | 1.00 | 1.4 | 3.4 | 2.8 | 0.82 | 23.0 | 22.6 | 0.98 | 12.8 | 12.5 | 0.97 |
| `gsub-print` | 21,453.9 | 223.0 | 209.3 | 0.94 | 1.5 | 4.0 | 3.3 | 0.83 | 24.2 | 23.6 | 0.98 | 15.2 | 14.7 | 0.97 |
| `sum-loop` | 6,772.2 | 1,107.3 | 1,116.7 | 1.01 | 1.4 | 3.3 | 2.7 | 0.81 | 81.7 | 80.7 | 0.99 | 54.7 | 55.3 | 1.01 |

Binary: 1.9 MiB, Blood 2.4 MiB.

Original: awk of macOS.

## hcsv

![hcsv beside bcsv. The table below has the numbers.](charts/hcsv.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `filter-plain` | - | 234.9 | 213.1 | 0.91 | - | 2.9 | 2.5 | 0.86 | 35.8 | 32.5 | 0.91 | 15.8 | 15.3 | 0.96 |
| `stats-quoted` | - | 533.8 | 456.2 | 0.85 | - | 2.7 | 2.3 | 0.86 | 52.3 | 47.8 | 0.92 | 27.0 | 25.1 | 0.93 |
| `select-quoted` | - | 556.0 | 494.7 | 0.89 | - | 2.9 | 2.5 | 0.85 | 51.0 | 46.2 | 0.91 | 30.0 | 26.3 | 0.88 |
| `to-json-plain` | - | 448.6 | 391.2 | 0.87 | - | 2.9 | 2.5 | 0.86 | 43.5 | 40.9 | 0.94 | 17.3 | 17.2 | 0.99 |

Binary: 1.3 MiB, Blood 1.6 MiB.

## hdiff

![hdiff beside bdiff. The table below has the numbers.](charts/hdiff.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `unified-scattered-edits` | 1,313.9 | 54.6 | 52.4 | 0.96 | 89.5 | 27.6 | 27.4 | 0.99 | 6.8 | 6.6 | 0.96 | 4.7 | 4.5 | 0.95 |
| `ignore-white-space` | 4,130.4 | 187.8 | 176.2 | 0.94 | 89.6 | 49.5 | 49.3 | 1.00 | 25.7 | 25.1 | 0.98 | 19.1 | 18.8 | 0.98 |
| `repetitive-rewrite` | - | 7,198.6 | 7,197.5 | 1.00 | - | 5.8 | 5.5 | 0.95 | 478.8 | 486.5 | 1.02 | 330.7 | 312.3 | 0.94 |
| `side-by-side` | - | 176.7 | 167.1 | 0.95 | - | 30.7 | 30.5 | 0.99 | 15.0 | 14.3 | 0.96 | 9.4 | 9.1 | 0.97 |

Binary: 0.9 MiB, Blood 1.1 MiB.

Original: diff of macOS.

## hsort

![hsort beside bsort. The table below has the numbers.](charts/hsort.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `log-lines` | 1,435.8 | 220.7 | 214.3 | 0.97 | 57.0 | 45.9 | 45.6 | 0.99 | 44.9 | 41.9 | 0.93 | 49.0 | 47.3 | 0.97 |
| `numeric-one-thread` | 10,861.5 | 457.0 | 449.7 | 0.98 | 183.8 | 50.8 | 50.5 | 0.99 | 73.5 | 74.6 | 1.02 | 57.1 | 58.3 | 1.02 |
| `two-csv-keys` | 11,046.1 | 465.0 | 452.8 | 0.97 | 151.2 | 64.0 | 64.4 | 1.01 | 73.8 | 70.3 | 0.95 | 74.4 | 74.8 | 1.01 |
| `spill-with-8m-buffer` | 2,794.2 | 712.7 | 592.8 | 0.83 | 15.5 | 7.6 | 7.0 | 0.93 | 78.7 | 71.3 | 0.91 | 48.5 | 45.1 | 0.93 |

Binary: 0.6 MiB, Blood 0.8 MiB.

Original: sort of macOS.

## htoml

![htoml beside btoml. The table below has the numbers.](charts/htoml.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `json` | - | 181.0 | 163.4 | 0.90 | - | 28.3 | 28.0 | 0.99 | 21.4 | 19.4 | 0.90 | 10.7 | 10.8 | 1.01 |
| `check` | - | 215.0 | 202.2 | 0.94 | - | 17.4 | 16.7 | 0.96 | 25.9 | 22.7 | 0.88 | 13.3 | 12.8 | 0.96 |
| `fmt` | - | 239.9 | 216.5 | 0.90 | - | 21.0 | 20.1 | 0.96 | 26.6 | 25.9 | 0.98 | 16.4 | 15.0 | 0.91 |
| `set` | - | 830.0 | 700.9 | 0.84 | - | 121.0 | 92.7 | 0.77 | 110.5 | 103.6 | 0.94 | 106.4 | 84.6 | 0.80 |
| `check-60-files-memory` | - | 2,115.2 | 1,841.8 | 0.87 | - | 22.5 | 20.9 | 0.93 | 194.7 | 185.0 | 0.95 | 110.7 | 91.4 | 0.82 |
| `fmt-check-60-files-memory` | - | 5,209.8 | 4,484.7 | 0.86 | - | 32.5 | 32.8 | 1.01 | 460.7 | 440.7 | 0.96 | 245.4 | 209.0 | 0.85 |

Binary: 1.2 MiB, Blood 1.2 MiB.

## hpm

![hpm beside bpm. The table below has the numbers.](charts/hpm.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `json snapshot` | - | 153.8 | 151.8 | 0.99 | - | 5.2 | 5.0 | 0.97 | 6.7 | 6.6 | 0.99 | 8.4 | 8.3 | 0.98 |
| `filtered plain snapshot` | - | 143.2 | 142.0 | 0.99 | - | 4.4 | 4.1 | 0.93 | 6.7 | 6.6 | 0.99 | 8.4 | 8.2 | 0.98 |

Binary: 1.2 MiB, Blood 1.4 MiB.

## hbat

![hbat beside bbat. The table below has the numbers.](charts/hbat.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `highlight-rust` | - | 936.7 | 888.2 | 0.95 | - | 16.7 | 16.3 | 0.98 | 60.7 | 57.7 | 0.95 | 32.8 | 31.4 | 0.96 |
| `decorated-json` | - | 506.2 | 510.7 | 1.01 | - | 15.6 | 15.2 | 0.97 | 29.3 | 29.2 | 1.00 | 18.2 | 16.4 | 0.90 |
| `small-file` | - | 17.2 | 16.2 | 0.94 | - | 2.8 | 2.4 | 0.88 | 0.8 | 0.7 | 0.87 | 0.7 | 0.6 | 0.82 |
| `plain-pipe` | 5,200.3 | 17.2 | 16.1 | 0.94 | 8.2 | 2.7 | 2.2 | 0.82 | 0.7 | 0.6 | 0.85 | 0.6 | 0.5 | 0.78 |

Binary: 1.1 MiB, Blood 1.3 MiB.

Original: bat 0.22.1.

## hfzf

![hfzf beside bfzf. The table below has the numbers.](charts/hfzf.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `fuzzy` | 2,443.7 | 164.2 | 150.8 | 0.92 | 12.2 | 27.4 | 26.7 | 0.98 | 32.3 | 31.0 | 0.96 | 26.1 | 25.3 | 0.97 |
| `fuzzy-top-100-score` | - | 213.6 | 190.3 | 0.89 | - | 26.8 | 26.0 | 0.97 | 36.7 | 34.5 | 0.94 | 30.5 | 30.5 | 1.00 |
| `terms` | 5,464.4 | 150.0 | 139.1 | 0.93 | 12.9 | 27.1 | 26.3 | 0.97 | 27.1 | 26.2 | 0.96 | 21.3 | 21.1 | 0.99 |
| `no-sort` | - | 148.1 | 131.1 | 0.89 | - | 25.8 | 25.5 | 0.99 | 27.6 | 27.0 | 0.98 | 20.4 | 19.9 | 0.98 |

Binary: 0.9 MiB, Blood 1.1 MiB.

Original: fzf.

## hhash

![hhash beside bhash. The table below has the numbers.](charts/hhash.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `blake3-256mb` | - | 1,461.3 | 1,366.1 | 0.93 | - | 7.0 | 5.8 | 0.82 | 227.1 | 207.0 | 0.91 | 99.8 | 99.9 | 1.00 |
| `sha256-256mb` | 970.3 | 530.0 | 532.4 | 1.00 | 1.6 | 258.4 | 258.0 | 1.00 | 162.3 | 162.2 | 1.00 | 124.5 | 123.2 | 0.99 |
| `check-2000-small-files` | 627.5 | 482.5 | 457.0 | 0.95 | 2.0 | 3.6 | 2.9 | 0.82 | 23.8 | 23.0 | 0.97 | 24.2 | 23.7 | 0.98 |

Binary: 0.7 MiB, Blood 0.9 MiB.

Original: sha256sum of macOS.

## hloc

![hloc beside blood-loc. The table below has the numbers.](charts/hloc.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `tree-12000-files` | 13,298.1 | 5,204.8 | 5,557.2 | 1.07 | 9.9 | 4.6 | 3.3 | 0.72 | 126.2 | 124.7 | 0.99 | 133.8 | 135.2 | 1.01 |
| `files-json` | - | 4,115.6 | 4,067.5 | 0.99 | - | 9.0 | 6.9 | 0.76 | 131.5 | 129.7 | 0.99 | 140.7 | 141.3 | 1.00 |

Binary: 1.0 MiB, Blood 1.2 MiB.

Original: tokei 12.1.2.

## hsd

![hsd beside blood-sd. The table below has the numbers.](charts/hsd.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `no-match` | - | 56.7 | 38.5 | 0.68 | - | 2.8 | 2.5 | 0.88 | 13.3 | 8.6 | 0.64 | 4.7 | 4.7 | 1.00 |
| `literal-in-place` | - | 114.7 | 80.9 | 0.71 | - | 3.2 | 2.8 | 0.89 | 24.9 | 16.8 | 0.68 | 14.1 | 14.1 | 1.00 |
| `captures-in-place` | - | 95.6 | 98.9 | 1.03 | - | 3.2 | 2.8 | 0.89 | 17.0 | 17.0 | 1.00 | 13.8 | 14.1 | 1.02 |
| `preview` | - | 60.5 | 58.3 | 0.96 | - | 31.0 | 30.7 | 0.99 | 16.7 | 16.2 | 0.97 | 14.2 | 14.6 | 1.02 |
| `captures-in-place-general` | - | 10,353.5 | 8,829.3 | 0.85 | - | 3.8 | 3.7 | 1.00 | 782.7 | 663.5 | 0.85 | 533.1 | 407.6 | 0.76 |
| `preview-json` | - | 1,204.8 | 1,120.2 | 0.93 | - | 116.1 | 114.7 | 0.99 | 130.4 | 103.6 | 0.79 | 83.8 | 80.9 | 0.97 |
| `preview-many-files-rss` | - | 7,754.4 | 6,533.1 | 0.84 | - | 370.4 | 370.8 | 1.00 | 922.2 | 823.8 | 0.89 | 744.7 | 701.0 | 0.94 |
| `preview-many-files-captures-rss` | - | 6,750.1 | 6,042.3 | 0.90 | - | 143.2 | 144.1 | 1.01 | 608.3 | 545.8 | 0.90 | 406.7 | 365.7 | 0.90 |

Binary: 1.4 MiB, Blood 1.5 MiB.

## hmd

![hmd beside bmd. The table below has the numbers.](charts/hmd.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `mixed-gfm-html` | - | 592.0 | 520.3 | 0.88 | - | 2.9 | 2.7 | 0.93 | 51.6 | 45.2 | 0.88 | 36.2 | 32.6 | 0.90 |
| `mixed-ansi` | - | 778.6 | 759.6 | 0.98 | - | 2.7 | 2.7 | 1.00 | 68.3 | 62.9 | 0.92 | 46.1 | 43.8 | 0.95 |
| `prose-html` | - | 69.4 | 66.0 | 0.95 | - | 2.6 | 2.4 | 0.90 | 5.6 | 5.2 | 0.92 | 2.7 | 2.3 | 0.86 |
| `late-definition-html` | - | 691.8 | 607.1 | 0.88 | - | 3.6 | 3.3 | 0.91 | 61.0 | 52.8 | 0.87 | 40.4 | 36.9 | 0.91 |
| `distinct-headings-html-rss` | - | 1,730.8 | 1,542.3 | 0.89 | - | 15.3 | 14.5 | 0.95 | 154.5 | 138.1 | 0.89 | 116.0 | 94.9 | 0.82 |

Binary: 1.0 MiB, Blood 1.0 MiB.

## hsed

![hsed beside bsed. The table below has the numbers.](charts/hsed.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-global` | 6,799.8 | 103.9 | 62.6 | 0.60 | 1.4 | 4.1 | 3.8 | 0.94 | 19.1 | 10.5 | 0.55 | 5.8 | 5.6 | 0.97 |
| `regex-captures` | 15,426.7 | 208.9 | 209.2 | 1.00 | 1.4 | 4.4 | 4.2 | 0.95 | 20.6 | 21.4 | 1.04 | 13.2 | 14.1 | 1.07 |
| `filter` | 4,715.0 | 370.2 | 376.1 | 1.02 | 1.3 | 3.3 | 3.2 | 0.97 | 31.6 | 33.5 | 1.06 | 17.9 | 18.0 | 1.01 |
| `general-path` | 4,410.2 | 538.1 | 531.1 | 0.99 | 1.4 | 3.8 | 3.5 | 0.92 | 56.4 | 46.5 | 0.83 | 29.4 | 24.1 | 0.82 |
| `regex-captures-general` | 16,097.6 | 9,787.7 | 8,701.5 | 0.89 | 1.4 | 4.5 | 4.2 | 0.94 | 798.5 | 718.3 | 0.90 | 520.4 | 416.1 | 0.80 |

Binary: 1.2 MiB, Blood 1.2 MiB.

Original: sed of macOS.

## hsqlite

![hsqlite beside bsqlite. The table below has the numbers.](charts/hsqlite.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-by-scan` | 1,325.0 | 398.9 | 367.4 | 0.92 | 11.4 | 16.8 | 15.5 | 0.92 | 41.0 | 37.9 | 0.93 | 26.3 | 23.7 | 0.90 |
| `dump-300000-rows` | 2,421.5 | 860.2 | 738.7 | 0.86 | 11.5 | 16.8 | 15.5 | 0.92 | 80.3 | 69.3 | 0.86 | 58.5 | 45.8 | 0.78 |
| `indexed-lookups` | 268.9 | 345.1 | 299.3 | 0.87 | 11.3 | 16.1 | 14.7 | 0.91 | 44.6 | 37.2 | 0.84 | 29.7 | 24.5 | 0.82 |
| `insert-select-memory` | 480.9 | 1,293.7 | 1,004.1 | 0.78 | 4.6 | 36.1 | 31.0 | 0.86 | 113.7 | 84.4 | 0.74 | 78.3 | 56.0 | 0.72 |
| `join-rowid` | 452.5 | 460.9 | 405.0 | 0.88 | 11.3 | 16.1 | 14.7 | 0.91 | 65.1 | 59.5 | 0.91 | 44.0 | 36.1 | 0.82 |
| `window-row-number` | 2,924.0 | 2,292.8 | 1,850.9 | 0.81 | 11.4 | 200.0 | 187.2 | 0.94 | 305.2 | 206.1 | 0.68 | 229.9 | 145.6 | 0.63 |
| `union-except` | 393.2 | 2,468.2 | 1,636.1 | 0.66 | 12.1 | 106.0 | 94.0 | 0.89 | 370.5 | 233.1 | 0.63 | 434.8 | 167.6 | 0.39 |
| `long-text-functions` | 1,969.2 | 6,292.1 | 2,421.5 | 0.38 | 11.6 | 16.1 | 14.9 | 0.92 | 844.4 | 224.0 | 0.27 | 94.9 | 102.5 | 1.08 |
| `fts5-build-and-match` | 239.6 | 3,895.7 | 2,733.6 | 0.70 | 5.2 | 14.3 | 11.6 | 0.81 | 320.6 | 220.0 | 0.69 | 211.8 | 151.4 | 0.71 |
| `wal-update-all` | 1,028.5 | 8,453.4 | 6,668.0 | 0.79 | 21.1 | 29.2 | 27.8 | 0.95 | 864.8 | 602.4 | 0.70 | 602.8 | 483.7 | 0.80 |
| `repeated-join` | 7,002.6 | 6,636.4 | 5,374.2 | 0.81 | 7.7 | 37.8 | 28.7 | 0.76 | 803.1 | 654.8 | 0.82 | 439.3 | 310.8 | 0.71 |

Binary: 4.3 MiB, Blood 4.5 MiB.

Original: sqlite3 of macOS.

## hwc

![hwc beside bwc. The table below has the numbers.](charts/hwc.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `default-ascii-90mb` | 3,467.1 | 147.3 | 107.4 | 0.73 | 2.3 | 4.7 | 4.1 | 0.87 | 21.4 | 15.2 | 0.71 | 8.2 | 9.8 | 1.20 |
| `lines-ascii-90mb` | 864.0 | 48.3 | 47.9 | 0.99 | 2.3 | 4.7 | 4.2 | 0.88 | 9.1 | 8.3 | 0.91 | 7.2 | 8.6 | 1.20 |
| `chars-mixed` | 6,751.2 | 114.7 | 116.0 | 1.01 | 2.3 | 4.7 | 4.2 | 0.88 | 17.9 | 16.4 | 0.92 | 8.1 | 8.7 | 1.08 |
| `words-and-max-line-mixed` | - | 758.5 | 769.3 | 1.01 | - | 4.7 | 4.2 | 0.88 | 95.6 | 95.2 | 1.00 | 43.1 | 46.8 | 1.09 |

Binary: 0.7 MiB, Blood 0.9 MiB.

Original: wc of macOS.

## hbench

![hbench beside bbench. The table below has the numbers.](charts/hbench.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V45: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `analyze-16000-samples` | - | 1,851.7 | 1,684.0 | 0.91 | - | 19.8 | 21.2 | 1.07 | 381.6 | 375.8 | 0.98 | 178.6 | 175.9 | 0.98 |
| `launch-200-times` | - | 275.8 | 275.3 | 1.00 | - | 3.5 | 3.1 | 0.89 | 98.8 | 99.3 | 1.01 | 83.4 | 82.6 | 0.99 |

Binary: 1.4 MiB, Blood 1.7 MiB.
