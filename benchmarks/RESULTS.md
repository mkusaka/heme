# Results

Written by `summary.py`. See [README.md](README.md) for how to measure.

Measured on macOS-27.0-arm64-arm-64bit-Mach-O, 10 cores, 10 runs for each command, Heme at commit `80b98fe`, Blood v0.0.23. The machine was busy (load 112), so there are no times: instructions and memory depend little on other work, times do.

Instructions are in millions, the smallest of all runs. Peak memory is in MiB, the median. `-`: no counterpart, or its output differs.

## hgrep

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-large-file` | 730.4 | 261.7 | 220.7 | 0.84 | 5.8 | 9.4 | 7.9 | 0.84 |
| `regex-large-file` | 1,514.0 | 1,276.1 | 1,106.1 | 0.87 | 6.5 | 7.9 | 6.0 | 0.76 |
| `walk-literal` | 4,636.6 | 4,084.6 | 3,909.2 | 0.96 | 7.0 | 7.0 | 4.3 | 0.62 |
| `walk-ignore-case-sorted` | 5,350.1 | 4,187.3 | 4,031.6 | 0.96 | 6.5 | 7.7 | 5.0 | 0.65 |
| `multiline-literal-prefix` | 860.2 | 236.9 | 218.3 | 0.92 | 101.0 | 100.6 | 99.1 | 0.99 |

Original: rg 13.0.0.

## hfd

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `list-everything` | 2,897.9 | 2,457.6 | 2,372.7 | 0.97 | 12.6 | 5.5 | 4.2 | 0.76 |
| `glob-with-ignore-rules` | 3,294.8 | 2,083.8 | 2,003.1 | 0.96 | 12.2 | 6.2 | 4.5 | 0.72 |
| `regex` | 2,773.5 | 2,466.2 | 2,381.7 | 0.97 | 11.1 | 5.5 | 4.3 | 0.77 |
| `size-filter` | 5,747.8 | 3,933.6 | 3,811.5 | 0.97 | 10.6 | 6.0 | 4.7 | 0.78 |

Original: fd 10.4.2.

## hdu

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `total of a nested tree` | 2,616.2 | 1,772.2 | 1,731.9 | 0.98 | 1.4 | 5.7 | 4.5 | 0.78 |
| `every directory of a nested tree` | 2,643.8 | 1,767.9 | 1,733.6 | 0.98 | 1.4 | 5.9 | 4.6 | 0.78 |
| `all paths, largest first` | - | 1,933.7 | 1,933.2 | 1.00 | - | 23.0 | 21.5 | 0.93 |
| `total of one flat directory` | 758.1 | 365.7 | 360.2 | 0.98 | 13.6 | 3.0 | 2.5 | 0.81 |

Original: du of macOS.

## hjq

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `ndjson-select-project` | 16,538.2 | 1,366.0 | 1,273.3 | 0.93 | 3.2 | 3.7 | 3.0 | 0.81 |
| `ndjson-regex-raw` | 27,900.1 | 5,836.3 | 5,633.6 | 0.97 | 3.8 | 4.7 | 3.8 | 0.80 |
| `array-group-aggregate` | 11,173.5 | 4,427.3 | 4,114.9 | 0.93 | 391.7 | 388.1 | 383.5 | 0.99 |
| `array-pretty-print` | 28,999.2 | 1,354.5 | 1,185.0 | 0.87 | 375.1 | 35.1 | 34.7 | 0.99 |

Original: jq 1.8.2.

## hawk

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-sum` | 14,140.4 | 1,031.4 | 904.1 | 0.88 | 1.9 | 4.1 | 3.3 | 0.81 |
| `regex-gsub` | 16,562.2 | 972.6 | 884.6 | 0.91 | 1.5 | 4.2 | 3.6 | 0.84 |
| `literal-filter` | 16,173.3 | 71.1 | 63.2 | 0.89 | 1.4 | 3.7 | 2.9 | 0.77 |
| `interpreter-loop` | 13,645.0 | 6,029.2 | 5,720.1 | 0.95 | 1.8 | 3.6 | 2.9 | 0.82 |
| `print-fields` | 13,883.8 | 144.1 | 149.9 | 1.04 | 1.4 | 3.7 | 3.1 | 0.82 |
| `count-field` | 12,594.0 | 237.5 | 234.1 | 0.99 | 1.4 | 3.5 | 2.8 | 0.80 |
| `gsub-print` | 21,474.4 | 224.2 | 209.4 | 0.93 | 1.5 | 4.2 | 3.3 | 0.79 |
| `sum-loop` | 6,769.7 | 1,107.2 | 1,116.0 | 1.01 | 1.4 | 3.4 | 2.7 | 0.79 |

Original: awk of macOS.

## hcsv

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `filter-plain` | - | 233.5 | 215.0 | 0.92 | - | 3.0 | 2.5 | 0.83 |
| `stats-quoted` | - | 646.6 | 458.3 | 0.71 | - | 2.8 | 2.3 | 0.83 |
| `select-quoted` | - | 701.9 | 496.1 | 0.71 | - | 2.9 | 2.5 | 0.84 |
| `to-json-plain` | - | 449.9 | 391.4 | 0.87 | - | 2.9 | 2.5 | 0.85 |

## hdiff

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `unified-scattered-edits` | 1,321.1 | 55.1 | 52.9 | 0.96 | 89.5 | 27.7 | 27.4 | 0.99 |
| `ignore-white-space` | 4,143.7 | 190.6 | 179.0 | 0.94 | 89.6 | 49.6 | 49.3 | 0.99 |
| `repetitive-rewrite` | - | 7,199.9 | 7,202.8 | 1.00 | - | 5.9 | 5.5 | 0.93 |
| `side-by-side` | - | 214.5 | 168.6 | 0.79 | - | 30.8 | 30.5 | 0.99 |

Original: diff of macOS.

## hsort

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `log-lines` | 1,450.1 | 231.8 | 213.7 | 0.92 | 57.3 | 45.7 | 44.9 | 0.98 |
| `numeric-one-thread` | 10,886.1 | 464.0 | 449.0 | 0.97 | 183.8 | 50.9 | 50.5 | 0.99 |
| `two-csv-keys` | 11,084.0 | 477.4 | 452.1 | 0.95 | 151.2 | 64.2 | 62.5 | 0.97 |
| `spill-with-8m-buffer` | 2,795.6 | 735.5 | 584.9 | 0.80 | 15.5 | 7.4 | 6.7 | 0.91 |

Original: sort of macOS.

## htoml

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `json` | - | 176.1 | 161.5 | 0.92 | - | 28.3 | 27.9 | 0.99 |
| `check` | - | 225.2 | 199.0 | 0.88 | - | 17.5 | 16.5 | 0.95 |
| `fmt` | - | 249.2 | 213.9 | 0.86 | - | 21.8 | 20.0 | 0.92 |
| `set` | - | 856.5 | 696.6 | 0.81 | - | 120.6 | 90.5 | 0.75 |
| `check-60-files-memory` | - | 2,181.8 | 1,799.7 | 0.82 | - | 22.4 | 21.3 | 0.95 |
| `fmt-check-60-files-memory` | - | 5,399.0 | 4,403.8 | 0.82 | - | 32.0 | 33.2 | 1.04 |

## hpm

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `json snapshot` | - | 153.7 | 147.1 | 0.96 | - | 5.0 | 4.8 | 0.96 |
| `filtered plain snapshot` | - | 138.6 | 136.5 | 0.98 | - | 4.5 | 4.0 | 0.89 |

## hbat

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `highlight-rust` | - | 939.1 | 888.0 | 0.95 | - | 16.8 | 16.3 | 0.97 |
| `decorated-json` | - | 507.6 | 510.8 | 1.01 | - | 15.7 | 15.2 | 0.97 |
| `small-file` | - | 17.7 | 16.1 | 0.91 | - | 2.9 | 2.4 | 0.84 |
| `plain-pipe` | 5,238.9 | 17.6 | 16.0 | 0.91 | 8.2 | 2.8 | 2.2 | 0.80 |

Original: bat 0.22.1.

## hfzf

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `fuzzy` | 2,376.4 | 176.9 | 152.9 | 0.86 | 12.0 | 27.4 | 26.7 | 0.98 |
| `fuzzy-top-100-score` | - | 225.3 | 192.1 | 0.85 | - | 26.9 | 26.1 | 0.97 |
| `terms` | 5,237.5 | 151.2 | 138.9 | 0.92 | 12.6 | 27.2 | 26.3 | 0.97 |
| `no-sort` | - | 161.5 | 132.1 | 0.82 | - | 25.8 | 25.4 | 0.99 |

Original: fzf.

## hhash

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `blake3-256mb` | - | 1,460.9 | 1,365.3 | 0.93 | - | 7.3 | 6.5 | 0.89 |
| `sha256-256mb` | 970.8 | 529.4 | 531.6 | 1.00 | 1.6 | 258.4 | 257.9 | 1.00 |
| `check-2000-small-files` | 585.8 | 468.3 | 447.5 | 0.96 | 2.0 | 3.6 | 2.9 | 0.81 |

Original: sha256sum of macOS.

## hloc

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `tree-12000-files` | 11,744.3 | 4,034.2 | 3,949.9 | 0.98 | 10.0 | 4.7 | 3.2 | 0.69 |
| `files-json` | - | 4,197.5 | 4,083.4 | 0.97 | - | 9.2 | 7.0 | 0.76 |

Original: tokei 12.1.2.

## hsd

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `no-match` | - | 57.1 | 38.4 | 0.67 | - | 2.8 | 2.5 | 0.88 |
| `literal-in-place` | - | 111.8 | 73.2 | 0.65 | - | 3.2 | 2.8 | 0.87 |
| `captures-in-place` | - | 95.7 | 91.1 | 0.95 | - | 3.2 | 2.8 | 0.88 |
| `preview` | - | 62.4 | 58.8 | 0.94 | - | 31.1 | 30.7 | 0.98 |
| `captures-in-place-general` | - | 15,021.8 | 13,575.9 | 0.90 | - | 3.8 | 3.7 | 0.96 |
| `preview-json` | - | 1,277.1 | 1,149.0 | 0.90 | - | 116.2 | 140.3 | 1.21 |
| `preview-many-files-rss` | - | 7,929.5 | 6,641.3 | 0.84 | - | 360.6 | 360.0 | 1.00 |
| `preview-many-files-captures-rss` | - | 8,652.9 | 7,889.8 | 0.91 | - | 137.3 | 144.5 | 1.05 |

## hmd

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `mixed-gfm-html` | - | 602.2 | 519.8 | 0.86 | - | 2.9 | 2.6 | 0.92 |
| `mixed-ansi` | - | 785.7 | 752.9 | 0.96 | - | 2.7 | 2.7 | 0.99 |
| `prose-html` | - | 74.4 | 65.9 | 0.89 | - | 2.6 | 2.3 | 0.91 |
| `late-definition-html` | - | 701.8 | 606.2 | 0.86 | - | 3.7 | 3.3 | 0.90 |
| `distinct-headings-html-rss` | - | 1,756.3 | 1,542.3 | 0.88 | - | 14.9 | 15.3 | 1.03 |

## hsed

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-global` | 6,805.6 | 106.3 | 62.6 | 0.59 | 1.4 | 4.2 | 3.8 | 0.92 |
| `regex-captures` | 15,435.1 | 232.9 | 209.2 | 0.90 | 1.4 | 4.5 | 4.1 | 0.92 |
| `filter` | 4,719.4 | 510.8 | 483.3 | 0.95 | 1.3 | 3.4 | 3.2 | 0.95 |
| `general-path` | 4,413.8 | 674.3 | 614.0 | 0.91 | 1.4 | 3.9 | 3.4 | 0.89 |
| `regex-captures-general` | 16,095.5 | 16,442.4 | 14,904.7 | 0.91 | 1.5 | 4.3 | 4.2 | 0.98 |

Original: sed of macOS.

## hsqlite

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-by-scan` | 1,338.6 | 412.3 | 374.9 | 0.91 | 11.4 | 17.1 | 15.3 | 0.90 |
| `dump-300000-rows` | 2,427.0 | 933.1 | 737.8 | 0.79 | 11.4 | 17.1 | 15.4 | 0.90 |
| `indexed-lookups` | 271.7 | 354.3 | 299.3 | 0.84 | 11.5 | 16.4 | 14.6 | 0.89 |
| `insert-select-memory` | 480.5 | 1,346.0 | 1,020.8 | 0.76 | 4.6 | 35.1 | 38.8 | 1.11 |
| `join-rowid` | 453.8 | 470.2 | 402.2 | 0.86 | 11.4 | 16.3 | 14.6 | 0.90 |
| `window-row-number` | 2,938.5 | 2,410.7 | 1,865.3 | 0.77 | 11.6 | 200.3 | 192.2 | 0.96 |
| `union-except` | 393.8 | 2,737.9 | 1,681.8 | 0.61 | 12.1 | 105.6 | 122.2 | 1.16 |
| `long-text-functions` | 1,976.8 | 6,585.2 | 2,724.4 | 0.41 | 11.5 | 16.4 | 14.8 | 0.90 |
| `fts5-build-and-match` | 239.6 | 3,960.7 | 2,684.8 | 0.68 | 5.2 | 14.2 | 11.4 | 0.80 |
| `wal-update-all` | 849.9 | 9,195.9 | 6,656.4 | 0.72 | 21.0 | 29.1 | 26.8 | 0.92 |
| `repeated-join` | 7,018.4 | 7,069.0 | 5,380.5 | 0.76 | 7.7 | 39.6 | 28.1 | 0.71 |

Original: sqlite3 of macOS.

## hwc

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `default-ascii-90mb` | 3,466.8 | 147.6 | 107.0 | 0.72 | 2.3 | 4.7 | 4.1 | 0.87 |
| `lines-ascii-90mb` | 864.2 | 48.6 | 47.7 | 0.98 | 2.3 | 4.7 | 4.1 | 0.87 |
| `chars-mixed` | 6,755.3 | 115.0 | 115.7 | 1.01 | 2.3 | 4.7 | 4.1 | 0.87 |
| `words-and-max-line-mixed` | - | 767.5 | 769.2 | 1.00 | - | 4.8 | 4.2 | 0.87 |

Original: wc of macOS.

## hbench

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `analyze-16000-samples` | - | 2,512.0 | 1,682.1 | 0.67 | - | 18.7 | 22.5 | 1.20 |
| `launch-200-times` | - | 294.3 | 274.3 | 0.93 | - | 3.5 | 3.2 | 0.91 |
