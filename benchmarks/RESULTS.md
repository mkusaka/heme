# Results

Written by `summary.py`. See [README.md](README.md) for how to measure.

Measured on macOS-27.0-arm64-arm-64bit-Mach-O, 10 cores, 30 runs for each command, Heme at commit `b40adaf`, Blood v0.0.25. The machine was busy (load 275), so it gives no times: instructions and memory depend little on other work, times do. CPU time is that of the user and the system together, the median of 30 runs, on virtual machines of GitHub Actions. They share their processors with others, so a few percent mean nothing.

All numbers are medians. Instructions are in millions, peak memory is in MiB. `-`: no counterpart, or its output differs.

## hgrep

![hgrep beside bgrep. The table below has the numbers.](charts/hgrep.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-large-file` | 727.5 | 228.8 | 185.0 | 0.81 | 5.8 | 9.0 | 7.9 | 0.88 | 51.1 | 37.1 | 0.73 | 28.9 | 27.8 | 0.96 |
| `regex-large-file` | 1,507.5 | 1,267.9 | 1,099.7 | 0.87 | 6.5 | 7.4 | 6.4 | 0.87 | 155.1 | 117.3 | 0.76 | 157.6 | 140.0 | 0.89 |
| `walk-literal` | 6,501.7 | 5,858.3 | 5,823.3 | 0.99 | 6.9 | 6.4 | 4.6 | 0.71 | 76.2 | 66.9 | 0.88 | 96.5 | 91.8 | 0.95 |
| `walk-ignore-case-sorted` | 6,913.3 | 5,849.2 | 5,830.2 | 1.00 | 6.5 | 7.7 | 5.5 | 0.72 | 73.8 | 72.1 | 0.98 | 100.1 | 98.1 | 0.98 |
| `multiline-literal-prefix` | 855.0 | 208.2 | 218.0 | 1.05 | 101.0 | 100.2 | 99.4 | 0.99 | 19.6 | 20.5 | 1.04 | 12.9 | 12.5 | 0.97 |

Binary: 3.1 MiB, Blood 3.4 MiB.

Original: rg 13.0.0.

## hfd

![hfd beside bfd. The table below has the numbers.](charts/hfd.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `list-everything` | 3,899.1 | 3,370.0 | 3,363.4 | 1.00 | 12.7 | 5.4 | 4.2 | 0.78 | 56.3 | 53.9 | 0.96 | 96.7 | 93.8 | 0.97 |
| `glob-with-ignore-rules` | 3,678.1 | 2,037.1 | 2,099.1 | 1.03 | 12.0 | 6.0 | 4.5 | 0.75 | 52.0 | 47.7 | 0.92 | 85.4 | 77.9 | 0.91 |
| `regex` | 3,789.4 | 3,361.6 | 3,351.7 | 1.00 | 11.5 | 5.5 | 4.3 | 0.79 | 54.5 | 52.6 | 0.96 | 93.9 | 91.2 | 0.97 |
| `size-filter` | 6,669.4 | 4,804.5 | 4,763.4 | 0.99 | 10.7 | 5.8 | 4.6 | 0.80 | 164.0 | 161.1 | 0.98 | 306.5 | 296.2 | 0.97 |

Binary: 1.8 MiB, Blood 2.1 MiB.

Original: fd 10.4.2.

## hdu

![hdu beside bdu. The table below has the numbers.](charts/hdu.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `total of a nested tree` | 3,334.0 | 1,749.8 | 1,741.1 | 1.00 | 1.4 | 5.6 | 4.5 | 0.79 | 117.9 | 115.8 | 0.98 | 204.7 | 201.6 | 0.98 |
| `every directory of a nested tree` | 3,361.7 | 2,232.0 | 2,116.3 | 0.95 | 1.4 | 5.8 | 4.7 | 0.80 | 118.9 | 117.4 | 0.99 | 204.9 | 200.1 | 0.98 |
| `all paths, largest first` | - | 1,901.7 | 1,886.1 | 0.99 | - | 22.4 | 21.7 | 0.97 | 153.4 | 149.3 | 0.97 | 239.4 | 238.8 | 1.00 |
| `total of one flat directory` | 754.6 | 365.0 | 360.2 | 0.99 | 13.7 | 3.0 | 2.5 | 0.84 | 59.7 | 58.8 | 0.99 | 83.4 | 81.0 | 0.97 |

Binary: 1.6 MiB, Blood 1.8 MiB.

Original: du of macOS.

## hjq

![hjq beside bjq. The table below has the numbers.](charts/hjq.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ndjson-select-project` | 16,546.5 | 1,328.9 | 1,275.5 | 0.96 | 3.1 | 3.5 | 3.1 | 0.88 | 133.5 | 127.9 | 0.96 | 104.7 | 101.8 | 0.97 |
| `ndjson-regex-raw` | 27,893.1 | 5,710.6 | 5,675.9 | 0.99 | 3.7 | 4.5 | 3.9 | 0.85 | 568.2 | 568.7 | 1.00 | 593.3 | 608.1 | 1.03 |
| `array-group-aggregate` | 11,126.8 | 3,565.2 | 3,418.9 | 0.96 | 392.4 | 380.4 | 376.0 | 0.99 | 564.9 | 543.1 | 0.96 | 722.5 | 683.1 | 0.95 |
| `array-pretty-print` | 28,803.2 | 1,364.6 | 1,185.5 | 0.87 | 392.6 | 35.0 | 34.7 | 0.99 | 135.0 | 122.3 | 0.91 | 109.8 | 99.3 | 0.90 |

Binary: 3.0 MiB, Blood 3.3 MiB.

Original: jq 1.8.2.

## hawk

![hawk beside bawk. The table below has the numbers.](charts/hawk.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-sum` | 14,131.8 | 995.7 | 892.9 | 0.90 | 1.9 | 4.1 | 3.4 | 0.82 | 105.2 | 85.9 | 0.82 | 75.4 | 65.2 | 0.87 |
| `regex-gsub` | 16,558.5 | 953.9 | 896.6 | 0.94 | 1.5 | 4.1 | 3.7 | 0.90 | 89.1 | 84.9 | 0.95 | 67.5 | 64.6 | 0.96 |
| `literal-filter` | 16,152.5 | 70.2 | 63.0 | 0.90 | 1.4 | 3.5 | 2.9 | 0.82 | 11.6 | 11.7 | 1.01 | 7.0 | 7.0 | 1.00 |
| `interpreter-loop` | 13,643.7 | 6,124.4 | 5,698.4 | 0.93 | 1.9 | 3.5 | 2.9 | 0.85 | 488.2 | 386.6 | 0.79 | 409.2 | 341.0 | 0.83 |
| `print-fields` | 13,882.3 | 143.4 | 149.9 | 1.05 | 1.4 | 3.7 | 3.1 | 0.84 | 16.0 | 16.8 | 1.05 | 10.5 | 10.8 | 1.04 |
| `count-field` | 12,584.0 | 233.0 | 234.0 | 1.00 | 1.4 | 3.4 | 2.8 | 0.83 | 23.6 | 23.6 | 1.00 | 17.3 | 17.5 | 1.01 |
| `gsub-print` | 21,458.1 | 222.9 | 209.3 | 0.94 | 1.5 | 4.0 | 3.3 | 0.83 | 24.5 | 24.2 | 0.99 | 20.7 | 19.0 | 0.92 |
| `sum-loop` | 6,773.9 | 1,107.1 | 1,116.9 | 1.01 | 1.4 | 3.3 | 2.7 | 0.82 | 81.7 | 80.7 | 0.99 | 71.9 | 75.4 | 1.05 |

Binary: 1.9 MiB, Blood 2.4 MiB.

Original: awk of macOS.

## hcsv

![hcsv beside bcsv. The table below has the numbers.](charts/hcsv.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `filter-plain` | - | 235.3 | 213.4 | 0.91 | - | 2.9 | 2.5 | 0.87 | 36.9 | 34.4 | 0.93 | 22.5 | 21.9 | 0.98 |
| `stats-quoted` | - | 534.5 | 457.0 | 0.85 | - | 2.7 | 2.3 | 0.87 | 53.3 | 48.8 | 0.92 | 39.5 | 36.3 | 0.92 |
| `select-quoted` | - | 556.1 | 494.7 | 0.89 | - | 2.9 | 2.5 | 0.86 | 52.1 | 47.3 | 0.91 | 44.2 | 37.1 | 0.84 |
| `to-json-plain` | - | 448.6 | 391.2 | 0.87 | - | 2.9 | 2.5 | 0.87 | 44.5 | 42.0 | 0.94 | 26.0 | 27.1 | 1.04 |

Binary: 1.3 MiB, Blood 1.6 MiB.

## hdiff

![hdiff beside bdiff. The table below has the numbers.](charts/hdiff.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `unified-scattered-edits` | 1,314.7 | 54.6 | 52.4 | 0.96 | 89.5 | 27.6 | 27.4 | 0.99 | 7.1 | 6.9 | 0.98 | 6.4 | 6.1 | 0.95 |
| `ignore-white-space` | 4,136.3 | 189.8 | 178.4 | 0.94 | 89.6 | 49.5 | 49.3 | 1.00 | 26.7 | 26.1 | 0.98 | 24.0 | 23.5 | 0.98 |
| `repetitive-rewrite` | - | 7,200.9 | 7,199.1 | 1.00 | - | 5.8 | 5.5 | 0.94 | 478.9 | 484.3 | 1.01 | 420.7 | 424.3 | 1.01 |
| `side-by-side` | - | 176.5 | 167.0 | 0.95 | - | 30.7 | 30.5 | 0.99 | 15.8 | 15.1 | 0.95 | 14.0 | 13.6 | 0.98 |

Binary: 0.9 MiB, Blood 1.1 MiB.

Original: diff of macOS.

## hsort

![hsort beside bsort. The table below has the numbers.](charts/hsort.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `log-lines` | 1,438.0 | 221.6 | 214.7 | 0.97 | 56.9 | 46.9 | 45.8 | 0.98 | 49.1 | 45.1 | 0.92 | 61.2 | 61.6 | 1.01 |
| `numeric-one-thread` | 10,881.6 | 457.0 | 450.5 | 0.99 | 183.8 | 50.8 | 50.5 | 0.99 | 75.7 | 77.1 | 1.02 | 75.8 | 76.8 | 1.01 |
| `two-csv-keys` | 11,069.2 | 468.4 | 454.4 | 0.97 | 151.2 | 65.1 | 63.9 | 0.98 | 77.8 | 75.1 | 0.97 | 100.6 | 100.3 | 1.00 |
| `spill-with-8m-buffer` | 2,797.9 | 704.1 | 584.9 | 0.83 | 15.5 | 7.7 | 7.2 | 0.94 | 80.8 | 73.7 | 0.91 | 66.8 | 61.2 | 0.92 |

Binary: 0.6 MiB, Blood 0.8 MiB.

Original: sort of macOS.

## htoml

![htoml beside btoml. The table below has the numbers.](charts/htoml.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `json` | - | 181.4 | 163.8 | 0.90 | - | 28.3 | 27.9 | 0.99 | 21.8 | 19.8 | 0.91 | 14.4 | 14.1 | 0.98 |
| `check` | - | 215.5 | 202.6 | 0.94 | - | 17.4 | 16.6 | 0.96 | 26.5 | 23.1 | 0.87 | 17.2 | 17.5 | 1.02 |
| `fmt` | - | 239.9 | 216.8 | 0.90 | - | 21.0 | 20.1 | 0.95 | 26.9 | 26.2 | 0.97 | 23.0 | 21.4 | 0.93 |
| `set` | - | 833.0 | 704.7 | 0.85 | - | 121.2 | 92.0 | 0.76 | 113.2 | 105.3 | 0.93 | 141.1 | 117.1 | 0.83 |
| `check-60-files-memory` | - | 2,116.2 | 1,845.9 | 0.87 | - | 22.4 | 22.1 | 0.99 | 196.2 | 188.1 | 0.96 | 153.0 | 132.1 | 0.86 |
| `fmt-check-60-files-memory` | - | 5,209.2 | 4,485.5 | 0.86 | - | 31.9 | 32.8 | 1.03 | 465.6 | 446.5 | 0.96 | 336.8 | 299.6 | 0.89 |

Binary: 1.3 MiB, Blood 1.2 MiB.

## hpm

![hpm beside bpm. The table below has the numbers.](charts/hpm.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `json snapshot` | - | 178.8 | 176.3 | 0.99 | - | 5.3 | 5.0 | 0.94 | 6.9 | 6.8 | 0.99 | 10.3 | 10.1 | 0.98 |
| `filtered plain snapshot` | - | 168.7 | 166.7 | 0.99 | - | 4.5 | 4.1 | 0.91 | 6.9 | 6.8 | 0.99 | 10.2 | 10.1 | 0.99 |

Binary: 1.3 MiB, Blood 1.4 MiB.

## hbat

![hbat beside bbat. The table below has the numbers.](charts/hbat.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `highlight-rust` | - | 936.6 | 888.1 | 0.95 | - | 16.7 | 16.3 | 0.98 | 61.0 | 58.3 | 0.96 | 52.6 | 50.6 | 0.96 |
| `decorated-json` | - | 506.4 | 510.7 | 1.01 | - | 15.6 | 15.2 | 0.97 | 29.6 | 29.3 | 0.99 | 27.4 | 27.3 | 0.99 |
| `small-file` | - | 17.2 | 16.2 | 0.94 | - | 2.8 | 2.4 | 0.88 | 0.8 | 0.7 | 0.94 | 0.8 | 0.6 | 0.84 |
| `plain-pipe` | 5,240.4 | 17.2 | 16.1 | 0.94 | 8.2 | 2.7 | 2.2 | 0.82 | 0.7 | 0.7 | 0.92 | 0.7 | 0.6 | 0.82 |

Binary: 1.1 MiB, Blood 1.3 MiB.

Original: bat 0.22.1.

## hfzf

![hfzf beside bfzf. The table below has the numbers.](charts/hfzf.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `fuzzy` | 2,489.9 | 164.4 | 151.0 | 0.92 | 13.2 | 27.4 | 26.7 | 0.97 | 33.3 | 32.0 | 0.96 | 31.9 | 32.0 | 1.00 |
| `fuzzy-top-100-score` | - | 213.7 | 190.4 | 0.89 | - | 26.7 | 26.1 | 0.98 | 37.8 | 35.7 | 0.95 | 39.1 | 37.5 | 0.96 |
| `terms` | 5,502.8 | 150.1 | 139.2 | 0.93 | 12.9 | 27.0 | 26.3 | 0.97 | 28.2 | 27.0 | 0.96 | 28.7 | 28.6 | 1.00 |
| `no-sort` | - | 148.0 | 131.1 | 0.89 | - | 25.8 | 25.5 | 0.99 | 28.3 | 28.0 | 0.99 | 24.7 | 24.9 | 1.01 |

Binary: 0.9 MiB, Blood 1.1 MiB.

Original: fzf.

## hhash

![hhash beside bhash. The table below has the numbers.](charts/hhash.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `blake3-256mb` | - | 1,460.9 | 1,366.5 | 0.94 | - | 6.8 | 5.9 | 0.87 | 228.0 | 207.6 | 0.91 | 135.9 | 137.5 | 1.01 |
| `sha256-256mb` | 970.3 | 530.1 | 533.1 | 1.01 | 1.6 | 258.4 | 258.0 | 1.00 | 162.3 | 162.3 | 1.00 | 154.7 | 155.0 | 1.00 |
| `check-2000-small-files` | 597.2 | 465.4 | 460.4 | 0.99 | 2.0 | 3.6 | 3.0 | 0.83 | 24.6 | 23.7 | 0.96 | 29.2 | 28.2 | 0.96 |

Binary: 0.7 MiB, Blood 0.9 MiB.

Original: sha256sum of macOS.

## hloc

![hloc beside blood-loc. The table below has the numbers.](charts/hloc.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `tree-12000-files` | 13,226.6 | 3,960.9 | 3,999.9 | 1.01 | 9.9 | 4.6 | 3.4 | 0.73 | 128.6 | 127.2 | 0.99 | 185.8 | 191.3 | 1.03 |
| `files-json` | - | 4,022.5 | 4,207.7 | 1.05 | - | 9.2 | 7.0 | 0.76 | 134.6 | 132.7 | 0.99 | 193.3 | 196.9 | 1.02 |

Binary: 1.0 MiB, Blood 1.2 MiB.

Original: tokei 12.1.2.

## hsd

![hsd beside blood-sd. The table below has the numbers.](charts/hsd.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `no-match` | - | 56.7 | 38.6 | 0.68 | - | 2.8 | 2.5 | 0.87 | 13.6 | 9.2 | 0.68 | 6.4 | 6.5 | 1.01 |
| `literal-in-place` | - | 108.5 | 74.7 | 0.69 | - | 3.2 | 2.8 | 0.88 | 25.3 | 17.2 | 0.68 | 17.6 | 17.6 | 1.00 |
| `captures-in-place` | - | 89.7 | 93.5 | 1.04 | - | 3.2 | 2.8 | 0.88 | 17.5 | 17.7 | 1.01 | 17.6 | 18.0 | 1.02 |
| `preview` | - | 62.0 | 60.6 | 0.98 | - | 31.0 | 30.6 | 0.99 | 17.6 | 16.9 | 0.96 | 17.5 | 17.9 | 1.02 |
| `captures-in-place-general` | - | 10,349.8 | 8,824.9 | 0.85 | - | 3.8 | 3.8 | 1.00 | 795.0 | 664.3 | 0.84 | 766.8 | 612.0 | 0.80 |
| `preview-json` | - | 1,212.2 | 1,125.7 | 0.93 | - | 116.1 | 114.6 | 0.99 | 131.6 | 105.9 | 0.80 | 116.6 | 113.1 | 0.97 |
| `preview-many-files-rss` | - | 7,781.4 | 6,557.2 | 0.84 | - | 370.4 | 369.9 | 1.00 | 948.8 | 842.5 | 0.89 | 1039.1 | 963.1 | 0.93 |
| `preview-many-files-captures-rss` | - | 6,763.4 | 6,051.9 | 0.89 | - | 143.8 | 144.3 | 1.00 | 618.9 | 563.7 | 0.91 | 591.5 | 514.9 | 0.87 |

Binary: 1.5 MiB, Blood 1.5 MiB.

## hmd

![hmd beside bmd. The table below has the numbers.](charts/hmd.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `mixed-gfm-html` | - | 592.0 | 520.2 | 0.88 | - | 2.9 | 2.7 | 0.93 | 51.4 | 45.9 | 0.89 | 52.6 | 47.6 | 0.91 |
| `mixed-ansi` | - | 779.0 | 759.6 | 0.98 | - | 2.7 | 2.7 | 1.00 | 67.0 | 63.6 | 0.95 | 65.5 | 63.2 | 0.97 |
| `prose-html` | - | 69.4 | 66.1 | 0.95 | - | 2.6 | 2.4 | 0.90 | 6.0 | 5.7 | 0.94 | 3.9 | 3.5 | 0.92 |
| `late-definition-html` | - | 692.0 | 607.5 | 0.88 | - | 3.5 | 3.3 | 0.93 | 61.1 | 54.5 | 0.89 | 58.9 | 52.6 | 0.89 |
| `distinct-headings-html-rss` | - | 1,732.1 | 1,548.4 | 0.89 | - | 15.5 | 14.7 | 0.95 | 155.3 | 140.0 | 0.90 | 169.2 | 150.4 | 0.89 |

Binary: 1.0 MiB, Blood 1.0 MiB.

## hsed

![hsed beside bsed. The table below has the numbers.](charts/hsed.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-global` | 6,802.0 | 104.0 | 62.7 | 0.60 | 1.4 | 4.1 | 3.8 | 0.94 | 20.2 | 11.9 | 0.59 | 8.2 | 7.8 | 0.95 |
| `regex-captures` | 15,432.5 | 209.0 | 209.3 | 1.00 | 1.4 | 4.4 | 4.2 | 0.95 | 21.5 | 22.5 | 1.04 | 18.6 | 17.9 | 0.96 |
| `filter` | 4,717.4 | 370.6 | 376.2 | 1.02 | 1.3 | 3.3 | 3.2 | 0.98 | 32.5 | 34.7 | 1.07 | 27.1 | 25.9 | 0.95 |
| `general-path` | 4,412.2 | 538.6 | 531.5 | 0.99 | 1.4 | 3.8 | 3.5 | 0.92 | 57.2 | 48.1 | 0.84 | 43.8 | 35.7 | 0.82 |
| `regex-captures-general` | 16,101.9 | 9,789.3 | 8,702.9 | 0.89 | 1.4 | 4.5 | 4.3 | 0.95 | 798.2 | 715.1 | 0.90 | 747.1 | 603.2 | 0.81 |

Binary: 1.2 MiB, Blood 1.2 MiB.

Original: sed of macOS.

## hsqlite

![hsqlite beside bsqlite. The table below has the numbers.](charts/hsqlite.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-by-scan` | 1,324.0 | 399.0 | 367.5 | 0.92 | 11.4 | 16.8 | 15.4 | 0.92 | 41.6 | 38.9 | 0.93 | 37.7 | 34.2 | 0.91 |
| `dump-300000-rows` | 2,422.7 | 858.0 | 736.0 | 0.86 | 11.5 | 16.8 | 15.4 | 0.92 | 81.1 | 70.0 | 0.86 | 83.7 | 67.7 | 0.81 |
| `indexed-lookups` | 269.1 | 345.1 | 299.1 | 0.87 | 11.3 | 16.1 | 14.7 | 0.91 | 45.9 | 40.4 | 0.88 | 46.4 | 38.7 | 0.83 |
| `insert-select-memory` | 481.3 | 1,292.2 | 1,003.5 | 0.78 | 4.6 | 35.1 | 30.9 | 0.88 | 111.9 | 85.4 | 0.76 | 118.8 | 88.3 | 0.74 |
| `join-rowid` | 450.8 | 459.4 | 404.0 | 0.88 | 11.3 | 16.1 | 14.7 | 0.91 | 69.6 | 63.6 | 0.91 | 70.9 | 61.6 | 0.87 |
| `window-row-number` | 2,923.5 | 2,292.8 | 1,852.2 | 0.81 | 11.4 | 200.0 | 187.3 | 0.94 | 346.3 | 213.6 | 0.62 | 345.3 | 221.5 | 0.64 |
| `union-except` | 393.4 | 2,470.5 | 1,637.3 | 0.66 | 12.1 | 106.0 | 94.0 | 0.89 | 540.0 | 250.5 | 0.46 | 442.2 | 232.8 | 0.53 |
| `long-text-functions` | 1,970.4 | 6,293.7 | 2,422.5 | 0.38 | 11.5 | 16.1 | 14.9 | 0.92 | 845.6 | 222.2 | 0.26 | 147.7 | 143.1 | 0.97 |
| `fts5-build-and-match` | 239.7 | 3,896.5 | 2,734.5 | 0.70 | 5.2 | 14.3 | 11.6 | 0.81 | 319.0 | 220.7 | 0.69 | 302.7 | 219.4 | 0.72 |
| `wal-update-all` | 1,021.1 | 8,441.3 | 6,654.0 | 0.79 | 21.1 | 29.3 | 27.6 | 0.94 | 848.3 | 605.7 | 0.71 | 845.3 | 673.4 | 0.80 |
| `repeated-join` | 7,005.5 | 6,639.2 | 5,379.1 | 0.81 | 7.7 | 37.9 | 28.6 | 0.76 | 852.1 | 672.7 | 0.79 | 715.2 | 526.7 | 0.74 |

Binary: 4.4 MiB, Blood 4.5 MiB.

Original: sqlite3 of macOS.

## hwc

![hwc beside bwc. The table below has the numbers.](charts/hwc.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `default-ascii-90mb` | 3,466.9 | 147.2 | 107.3 | 0.73 | 2.3 | 4.7 | 4.1 | 0.87 | 22.3 | 16.4 | 0.73 | 13.5 | 13.8 | 1.02 |
| `lines-ascii-90mb` | 863.7 | 48.3 | 47.9 | 0.99 | 2.3 | 4.7 | 4.1 | 0.87 | 10.0 | 9.3 | 0.93 | 9.9 | 10.7 | 1.09 |
| `chars-mixed` | 6,753.9 | 114.7 | 116.0 | 1.01 | 2.3 | 4.7 | 4.2 | 0.88 | 18.4 | 16.9 | 0.92 | 12.3 | 12.7 | 1.04 |
| `words-and-max-line-mixed` | - | 758.5 | 769.8 | 1.01 | - | 4.7 | 4.2 | 0.89 | 96.2 | 95.8 | 1.00 | 54.8 | 63.1 | 1.15 |

Binary: 0.7 MiB, Blood 0.9 MiB.

Original: wc of macOS.

## hbench

![hbench beside bbench. The table below has the numbers.](charts/hbench.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood | CPU ms, Linux aarch64, Neoverse-N2: Blood | Heme | Heme / Blood | CPU ms, Linux x86_64, AMD EPYC 9V74: Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `analyze-16000-samples` | - | 1,851.4 | 1,685.3 | 0.91 | - | 18.7 | 19.2 | 1.03 | 382.0 | 376.1 | 0.98 | 179.7 | 172.2 | 0.96 |
| `launch-200-times` | - | 277.0 | 277.0 | 1.00 | - | 3.5 | 3.3 | 0.94 | 108.9 | 106.8 | 0.98 | 100.0 | 99.5 | 0.99 |

Binary: 1.4 MiB, Blood 1.7 MiB.
