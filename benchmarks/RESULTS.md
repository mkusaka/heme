# Results

Written by `summary.py`. See [README.md](README.md) for how to measure.

Measured on macOS-27.0-arm64-arm-64bit-Mach-O, 10 cores, 30 runs for each command, Heme at commit `6682277`, Blood v0.0.28. The machine was busy (load 14), so it gives no times: instructions and memory depend little on other work, times do.

All numbers are medians. Instructions are in millions, peak memory is in MiB. `-`: no counterpart, or its output differs.

## hgrep

![hgrep beside bgrep. The table below has the numbers.](charts/hgrep.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-large-file` | 725.6 | 227.2 | 184.7 | 0.81 | 5.8 | 8.7 | 7.8 | 0.90 |
| `regex-large-file` | 1,505.3 | 1,185.8 | 1,092.1 | 0.92 | 6.5 | 7.1 | 6.3 | 0.88 |
| `walk-literal` | 4,374.5 | 3,642.7 | 3,624.0 | 0.99 | 7.1 | 6.6 | 4.6 | 0.70 |
| `walk-ignore-case-sorted` | 4,765.5 | 3,759.9 | 3,745.8 | 1.00 | 6.5 | 7.1 | 5.1 | 0.73 |
| `multiline-literal-prefix` | 845.6 | 205.8 | 217.4 | 1.06 | 101.0 | 100.0 | 99.4 | 0.99 |

Binary: 3.1 MiB, Blood 3.4 MiB.

Original: rg 13.0.0.

## hfd

![hfd beside bfd. The table below has the numbers.](charts/hfd.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `list-everything` | 2,790.9 | 2,280.3 | 2,264.1 | 0.99 | 11.1 | 5.3 | 4.2 | 0.80 |
| `glob-with-ignore-rules` | 3,179.4 | 1,916.1 | 1,899.3 | 0.99 | 10.9 | 6.0 | 4.5 | 0.76 |
| `regex` | 2,663.3 | 2,270.3 | 2,253.6 | 0.99 | 10.2 | 5.3 | 4.3 | 0.82 |
| `size-filter` | 5,650.3 | 3,744.3 | 3,716.8 | 0.99 | 10.0 | 6.0 | 4.8 | 0.80 |

Binary: 1.9 MiB, Blood 2.0 MiB.

Original: fd 10.4.2.

## hdu

![hdu beside bdu. The table below has the numbers.](charts/hdu.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `total of a nested tree` | 2,503.2 | 1,641.8 | 1,642.3 | 1.00 | 1.4 | 5.6 | 4.3 | 0.77 |
| `every directory of a nested tree` | 2,529.6 | 1,644.6 | 1,644.3 | 1.00 | 1.4 | 5.8 | 4.6 | 0.79 |
| `all paths, largest first` | - | 1,798.2 | 1,786.4 | 0.99 | - | 23.9 | 22.1 | 0.92 |
| `total of one flat directory` | 754.8 | 362.8 | 360.5 | 0.99 | 13.6 | 3.0 | 2.4 | 0.80 |

Binary: 1.6 MiB, Blood 1.8 MiB.

Original: du of macOS.

## hjq

![hjq beside bjq. The table below has the numbers.](charts/hjq.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `ndjson-select-project` | 16,520.9 | 1,309.0 | 1,273.1 | 0.97 | 3.2 | 3.5 | 3.1 | 0.88 |
| `ndjson-regex-raw` | 27,830.9 | 5,757.1 | 5,628.4 | 0.98 | 3.7 | 4.5 | 3.8 | 0.84 |
| `array-group-aggregate` | 11,164.4 | 3,653.3 | 3,451.8 | 0.94 | 390.5 | 380.4 | 375.5 | 0.99 |
| `array-pretty-print` | 28,829.0 | 1,331.1 | 1,187.0 | 0.89 | 391.8 | 35.1 | 34.7 | 0.99 |

Binary: 3.1 MiB, Blood 3.2 MiB.

Original: jq 1.8.2.

## hawk

![hawk beside bawk. The table below has the numbers.](charts/hawk.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-sum` | 14,124.6 | 993.2 | 891.3 | 0.90 | 1.9 | 3.9 | 3.3 | 0.84 |
| `regex-gsub` | 16,541.9 | 934.8 | 882.6 | 0.94 | 1.5 | 3.9 | 3.5 | 0.89 |
| `literal-filter` | 16,145.3 | 69.9 | 62.7 | 0.90 | 1.4 | 3.3 | 2.8 | 0.84 |
| `interpreter-loop` | 13,636.9 | 6,079.0 | 5,706.0 | 0.94 | 1.8 | 3.4 | 2.9 | 0.85 |
| `print-fields` | 13,875.8 | 142.9 | 150.9 | 1.06 | 1.4 | 3.6 | 3.0 | 0.84 |
| `count-field` | 12,579.0 | 236.4 | 233.2 | 0.99 | 1.4 | 3.4 | 2.8 | 0.83 |
| `gsub-print` | 21,448.1 | 223.9 | 207.3 | 0.93 | 1.5 | 3.8 | 3.3 | 0.86 |
| `sum-loop` | 6,771.1 | 1,187.0 | 1,116.1 | 0.94 | 1.4 | 3.2 | 2.6 | 0.81 |

Binary: 2.0 MiB, Blood 2.3 MiB.

Original: awk of macOS.

## hcsv

![hcsv beside bcsv. The table below has the numbers.](charts/hcsv.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `filter-plain` | - | 226.3 | 212.9 | 0.94 | - | 3.0 | 2.5 | 0.84 |
| `stats-quoted` | - | 518.0 | 464.7 | 0.90 | - | 2.9 | 2.3 | 0.81 |
| `select-quoted` | - | 555.8 | 486.6 | 0.88 | - | 3.1 | 2.5 | 0.81 |
| `to-json-plain` | - | 448.3 | 391.0 | 0.87 | - | 3.0 | 2.5 | 0.83 |

Binary: 1.4 MiB, Blood 1.6 MiB.

## hdiff

![hdiff beside bdiff. The table below has the numbers.](charts/hdiff.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `unified-scattered-edits` | 1,317.6 | 54.9 | 52.7 | 0.96 | 89.5 | 27.8 | 27.4 | 0.99 |
| `ignore-white-space` | 4,134.6 | 206.6 | 177.9 | 0.86 | 89.6 | 49.7 | 49.3 | 0.99 |
| `repetitive-rewrite` | - | 7,198.3 | 7,196.1 | 1.00 | - | 5.2 | 4.7 | 0.91 |
| `side-by-side` | - | 176.3 | 167.0 | 0.95 | - | 30.9 | 30.5 | 0.99 |

Binary: 0.9 MiB, Blood 1.1 MiB.

Original: diff of macOS.

## hsort

![hsort beside bsort. The table below has the numbers.](charts/hsort.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `log-lines` | 1,434.8 | 222.0 | 214.5 | 0.97 | 55.7 | 45.7 | 45.2 | 0.99 |
| `numeric-one-thread` | 10,853.5 | 462.3 | 449.3 | 0.97 | 183.8 | 50.9 | 50.5 | 0.99 |
| `two-csv-keys` | 11,038.0 | 466.0 | 452.0 | 0.97 | 149.1 | 65.0 | 63.7 | 0.98 |
| `spill-with-8m-buffer` | 2,795.0 | 599.6 | 523.2 | 0.87 | 14.9 | 9.8 | 9.4 | 0.95 |

Binary: 0.6 MiB, Blood 0.8 MiB.

Original: sort of macOS.

## htoml

![htoml beside btoml. The table below has the numbers.](charts/htoml.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `json` | - | 179.6 | 163.6 | 0.91 | - | 28.4 | 28.0 | 0.98 |
| `check` | - | 215.5 | 202.5 | 0.94 | - | 17.6 | 16.7 | 0.95 |
| `fmt` | - | 240.7 | 217.7 | 0.90 | - | 22.7 | 21.5 | 0.94 |
| `set` | - | 860.7 | 707.9 | 0.82 | - | 121.5 | 92.4 | 0.76 |
| `check-60-files-memory` | - | 2,110.6 | 1,837.1 | 0.87 | - | 20.1 | 20.3 | 1.01 |
| `fmt-check-60-files-memory` | - | 5,167.3 | 4,470.5 | 0.87 | - | 30.1 | 30.8 | 1.02 |

Binary: 1.3 MiB, Blood 1.3 MiB.

## hpm

![hpm beside bpm. The table below has the numbers.](charts/hpm.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `json snapshot` | - | 169.9 | 162.0 | 0.95 | - | 4.9 | 4.5 | 0.94 |
| `filtered plain snapshot` | - | 155.0 | 153.4 | 0.99 | - | 4.2 | 3.9 | 0.91 |

Binary: 1.3 MiB, Blood 1.4 MiB.

## hbat

![hbat beside bbat. The table below has the numbers.](charts/hbat.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `highlight-rust` | - | 930.1 | 888.4 | 0.96 | - | 16.9 | 16.4 | 0.97 |
| `decorated-json` | - | 506.2 | 510.6 | 1.01 | - | 15.8 | 15.2 | 0.97 |
| `small-file` | - | 17.3 | 16.4 | 0.95 | - | 3.0 | 2.5 | 0.83 |
| `plain-pipe` | 5,232.8 | 17.2 | 16.4 | 0.95 | 8.2 | 2.8 | 2.3 | 0.81 |

Binary: 1.4 MiB, Blood 1.7 MiB.

Original: bat 0.22.1.

## hfzf

![hfzf beside bfzf. The table below has the numbers.](charts/hfzf.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `fuzzy` | 2,330.1 | 158.6 | 146.4 | 0.92 | 11.6 | 27.2 | 26.2 | 0.96 |
| `fuzzy-top-100-score` | - | 207.2 | 186.5 | 0.90 | - | 27.2 | 26.2 | 0.97 |
| `terms` | 5,157.0 | 146.1 | 134.7 | 0.92 | 11.5 | 27.5 | 26.4 | 0.96 |
| `no-sort` | - | 140.3 | 124.2 | 0.89 | - | 7.2 | 6.7 | 0.93 |

Binary: 1.0 MiB, Blood 1.1 MiB.

Original: fzf.

## hhash

![hhash beside bhash. The table below has the numbers.](charts/hhash.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `blake3-256mb` | - | 2,215.6 | 1,363.6 | 0.62 | - | 5.7 | 4.8 | 0.85 |
| `sha256-256mb` | 968.6 | 528.5 | 531.2 | 1.01 | 1.6 | 258.5 | 258.0 | 1.00 |
| `check-2000-small-files` | 487.5 | 413.3 | 409.7 | 0.99 | 2.0 | 3.7 | 3.0 | 0.80 |

Binary: 0.7 MiB, Blood 0.9 MiB.

Original: sha256sum of macOS.

## hloc

![hloc beside blood-loc. The table below has the numbers.](charts/hloc.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `tree-12000-files` | 11,449.7 | 3,666.6 | 3,681.8 | 1.00 | 10.0 | 4.8 | 3.4 | 0.70 |
| `files-json` | - | 3,686.5 | 3,701.7 | 1.00 | - | 9.6 | 7.0 | 0.72 |

Binary: 1.0 MiB, Blood 1.2 MiB.

Original: tokei 12.1.2.

## hsd

![hsd beside blood-sd. The table below has the numbers.](charts/hsd.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `no-match` | - | 56.4 | 38.4 | 0.68 | - | 2.9 | 2.5 | 0.86 |
| `literal-in-place` | - | 111.8 | 77.9 | 0.70 | - | 3.2 | 2.8 | 0.87 |
| `captures-in-place` | - | 91.7 | 95.6 | 1.04 | - | 3.2 | 2.8 | 0.86 |
| `preview` | - | 60.2 | 58.1 | 0.97 | - | 31.0 | 30.6 | 0.99 |
| `captures-in-place-general` | - | 10,377.5 | 8,960.6 | 0.86 | - | 3.8 | 3.7 | 0.97 |
| `preview-json` | - | 1,256.2 | 1,125.3 | 0.90 | - | 116.0 | 114.6 | 0.99 |
| `preview-many-files-rss` | - | 7,316.7 | 6,581.5 | 0.90 | - | 369.3 | 368.9 | 1.00 |
| `preview-many-files-captures-rss` | - | 6,759.5 | 6,137.9 | 0.91 | - | 142.4 | 143.4 | 1.01 |

Binary: 1.5 MiB, Blood 1.5 MiB.

## hmd

![hmd beside bmd. The table below has the numbers.](charts/hmd.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `mixed-gfm-html` | - | 566.3 | 521.0 | 0.92 | - | 3.0 | 2.7 | 0.90 |
| `mixed-ansi` | - | 769.1 | 784.5 | 1.02 | - | 2.8 | 2.8 | 0.98 |
| `prose-html` | - | 65.7 | 64.3 | 0.98 | - | 2.7 | 2.3 | 0.87 |
| `late-definition-html` | - | 657.9 | 606.4 | 0.92 | - | 3.7 | 3.3 | 0.91 |
| `distinct-headings-html-rss` | - | 2,220.9 | 2,153.5 | 0.97 | - | 21.7 | 19.4 | 0.89 |

Binary: 1.1 MiB, Blood 1.1 MiB.

## hsed

![hsed beside bsed. The table below has the numbers.](charts/hsed.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-global` | 6,796.7 | 103.7 | 62.4 | 0.60 | 1.4 | 4.2 | 3.8 | 0.91 |
| `regex-captures` | 15,423.0 | 213.4 | 209.0 | 0.98 | 1.4 | 4.3 | 4.2 | 0.97 |
| `filter` | 4,713.9 | 372.1 | 385.0 | 1.03 | 1.3 | 3.3 | 3.2 | 0.95 |
| `general-path` | 4,408.6 | 550.0 | 490.6 | 0.89 | 1.4 | 3.8 | 3.4 | 0.89 |
| `regex-captures-general` | 16,092.3 | 9,539.1 | 8,649.1 | 0.91 | 1.4 | 4.5 | 4.3 | 0.95 |

Binary: 1.2 MiB, Blood 1.3 MiB.

Original: sed of macOS.

## hsqlite

![hsqlite beside bsqlite. The table below has the numbers.](charts/hsqlite.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-by-scan` | 1,320.7 | 399.1 | 366.7 | 0.92 | 11.4 | 16.9 | 15.5 | 0.91 |
| `dump-300000-rows` | 2,419.6 | 792.7 | 743.7 | 0.94 | 11.4 | 16.8 | 15.3 | 0.91 |
| `indexed-lookups` | 267.6 | 311.4 | 298.7 | 0.96 | 11.3 | 16.2 | 14.7 | 0.90 |
| `insert-select-memory` | 480.2 | 1,038.9 | 1,002.8 | 0.97 | 4.5 | 34.8 | 30.9 | 0.89 |
| `join-rowid` | 449.0 | 452.9 | 402.9 | 0.89 | 11.3 | 16.2 | 14.6 | 0.90 |
| `window-row-number` | 2,919.6 | 2,183.4 | 1,858.4 | 0.85 | 11.4 | 199.0 | 186.2 | 0.94 |
| `union-except` | 392.2 | 2,339.9 | 1,652.6 | 0.71 | 12.0 | 105.3 | 93.9 | 0.89 |
| `long-text-functions` | 1,967.7 | 5,982.5 | 2,420.2 | 0.40 | 11.5 | 16.2 | 14.8 | 0.91 |
| `fts5-build-and-match` | 239.1 | 475.1 | 401.5 | 0.85 | 5.2 | 15.6 | 13.2 | 0.85 |
| `wal-update-all` | 1,015.7 | 7,632.7 | 6,648.8 | 0.87 | 21.0 | 28.8 | 27.5 | 0.95 |
| `repeated-join` | 6,998.9 | 6,266.4 | 5,375.0 | 0.86 | 7.6 | 36.7 | 27.4 | 0.75 |

Binary: 4.5 MiB, Blood 4.4 MiB.

Original: sqlite3 of macOS.

## hwc

![hwc beside bwc. The table below has the numbers.](charts/hwc.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `default-ascii-90mb` | 3,465.2 | 148.1 | 108.1 | 0.73 | 2.3 | 7.0 | 6.2 | 0.88 |
| `lines-ascii-90mb` | 863.2 | 49.1 | 48.6 | 0.99 | 2.3 | 7.0 | 6.2 | 0.89 |
| `chars-mixed` | 6,749.8 | 115.5 | 116.7 | 1.01 | 2.3 | 7.0 | 6.2 | 0.89 |
| `words-and-max-line-mixed` | - | 758.3 | 769.9 | 1.02 | - | 7.0 | 6.2 | 0.89 |

Binary: 0.7 MiB, Blood 0.9 MiB.

Original: wc of macOS.

## hbench

![hbench beside bbench. The table below has the numbers.](charts/hbench.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `analyze-16000-samples` | - | 2,510.9 | 1,681.8 | 0.67 | - | 16.6 | 16.3 | 0.98 |
| `launch-200-times` | - | 255.4 | 251.0 | 0.98 | - | 3.6 | 3.2 | 0.88 |

Binary: 1.5 MiB, Blood 1.8 MiB.
