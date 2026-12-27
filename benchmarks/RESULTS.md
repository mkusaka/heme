# Results

Written by `summary.py`. See [README.md](README.md) for how to measure.

Measured on macOS-27.0-arm64-arm-64bit-Mach-O, 10 cores, 10 runs for each command, Heme at commit `193f75b`, Blood v0.0.23. The machine was busy (load 241), so there are no times: instructions and memory depend little on other work, times do.

Instructions are in millions, the smallest of all runs. Peak memory is in MiB, the median. `-`: no counterpart, or its output differs.

## hgrep

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-large-file` | 726.3 | 255.0 | 218.2 | 0.86 | 5.8 | 9.4 | 7.7 | 0.82 |
| `regex-large-file` | 1,506.1 | 1,270.9 | 1,102.7 | 0.87 | 6.4 | 7.9 | 6.0 | 0.76 |
| `walk-literal` | 4,633.1 | 4,043.4 | 3,789.0 | 0.94 | 6.9 | 7.0 | 4.5 | 0.65 |
| `walk-ignore-case-sorted` | 5,106.7 | 4,171.1 | 4,010.6 | 0.96 | 6.5 | 8.0 | 5.3 | 0.67 |
| `multiline-literal-prefix` | 845.9 | 236.8 | 218.3 | 0.92 | 101.0 | 100.6 | 99.2 | 0.99 |

Original: rg 13.0.0.

## hfd

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `list-everything` | 2,943.7 | 2,445.0 | 2,343.0 | 0.96 | 12.5 | 5.5 | 3.6 | 0.67 |
| `glob-with-ignore-rules` | 3,316.5 | 2,089.9 | 1,928.4 | 0.92 | 11.8 | 6.1 | 3.7 | 0.61 |
| `regex` | 2,769.2 | 2,455.7 | 2,297.5 | 0.94 | 11.6 | 5.5 | 3.8 | 0.68 |
| `size-filter` | 5,732.0 | 3,957.8 | 2,693.2 | 0.68 | 10.9 | 5.9 | 4.2 | 0.71 |

Original: fd 10.4.2.

## hdu

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `total of a nested tree` | 2,611.9 | 1,762.6 | 1,719.2 | 0.98 | 1.4 | 5.7 | 3.8 | 0.67 |
| `every directory of a nested tree` | 2,682.8 | 1,773.6 | 1,733.4 | 0.98 | 1.4 | 5.9 | 3.9 | 0.67 |
| `all paths, largest first` | - | 1,940.3 | 1,890.2 | 0.97 | - | 22.9 | 19.7 | 0.86 |
| `total of one flat directory` | 756.9 | 365.9 | 361.3 | 0.99 | 13.6 | 3.1 | 2.0 | 0.66 |

Original: du of macOS.

## hjq

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `ndjson-select-project` | 16,507.3 | 1,364.4 | 1,195.6 | 0.88 | 3.1 | 3.7 | 2.9 | 0.77 |
| `ndjson-regex-raw` | 27,829.7 | 5,821.1 | 2,532.8 | 0.44 | 3.7 | 4.7 | 3.5 | 0.75 |
| `array-group-aggregate` | 11,107.7 | 4,321.0 | 2,634.6 | 0.61 | 392.4 | 388.5 | 183.2 | 0.47 |
| `array-pretty-print` | 28,776.0 | 1,349.5 | 1,228.1 | 0.91 | 392.9 | 35.1 | 34.6 | 0.99 |

Original: jq 1.8.2.

## hawk

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-sum` | 14,124.8 | 1,028.0 | 868.2 | 0.84 | 1.9 | 4.1 | 2.9 | 0.71 |
| `regex-gsub` | 16,540.4 | 971.4 | 838.7 | 0.86 | 1.5 | 4.2 | 3.1 | 0.74 |
| `literal-filter` | 16,146.9 | 70.8 | 65.9 | 0.93 | 1.4 | 3.7 | 2.4 | 0.65 |
| `interpreter-loop` | 13,637.6 | 6,026.7 | 2,396.9 | 0.40 | 1.8 | 3.6 | 2.3 | 0.65 |
| `print-fields` | 13,874.6 | 143.8 | 158.7 | 1.10 | 1.4 | 3.7 | 2.7 | 0.72 |
| `count-field` | 12,578.6 | 237.0 | 138.4 | 0.58 | 1.4 | 3.5 | 2.4 | 0.67 |
| `gsub-print` | 21,447.6 | 223.5 | 171.0 | 0.77 | 1.5 | 4.2 | 2.8 | 0.66 |
| `sum-loop` | 6,770.7 | 1,107.2 | 725.8 | 0.66 | 1.4 | 3.4 | 2.2 | 0.65 |

Original: awk of macOS.

## hcsv

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `filter-plain` | - | 232.9 | 209.2 | 0.90 | - | 3.0 | 2.5 | 0.81 |
| `stats-quoted` | - | 644.4 | 472.6 | 0.73 | - | 2.8 | 2.3 | 0.81 |
| `select-quoted` | - | 699.8 | 471.5 | 0.67 | - | 2.9 | 2.5 | 0.85 |
| `to-json-plain` | - | 449.4 | 441.8 | 0.98 | - | 2.9 | 2.3 | 0.82 |

## hdiff

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `unified-scattered-edits` | 1,313.5 | 55.0 | 61.0 | 1.11 | 89.5 | 27.7 | 27.4 | 0.99 |
| `ignore-white-space` | 4,129.2 | 188.1 | 186.1 | 0.99 | 89.6 | 49.6 | 49.2 | 0.99 |
| `repetitive-rewrite` | - | 7,197.7 | 7,229.7 | 1.00 | - | 5.9 | 5.5 | 0.93 |
| `side-by-side` | - | 213.5 | 155.1 | 0.73 | - | 30.8 | 30.3 | 0.98 |

Original: diff of macOS.

## hsort

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `log-lines` | 1,434.2 | 231.3 | 242.6 | 1.05 | 57.2 | 45.7 | 45.2 | 0.99 |
| `numeric-one-thread` | 10,854.9 | 464.0 | 501.2 | 1.08 | 183.8 | 50.9 | 50.6 | 0.99 |
| `two-csv-keys` | 11,032.5 | 474.2 | 486.1 | 1.03 | 151.1 | 63.6 | 63.9 | 1.00 |
| `spill-with-8m-buffer` | 2,808.1 | 743.8 | 652.8 | 0.88 | 15.9 | 7.6 | 8.2 | 1.07 |

Original: sort of macOS.

## htoml

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `json` | - | 176.3 | 212.7 | 1.21 | - | 28.3 | 27.7 | 0.98 |
| `check` | - | 225.4 | 253.1 | 1.12 | - | 17.5 | 15.4 | 0.88 |
| `fmt` | - | 249.2 | 241.4 | 0.97 | - | 23.7 | 20.6 | 0.87 |
| `set` | - | 857.1 | 848.5 | 0.99 | - | 121.9 | 87.6 | 0.72 |
| `check-60-files-memory` | - | 2,181.3 | 2,074.5 | 0.95 | - | 21.9 | 20.2 | 0.92 |
| `fmt-check-60-files-memory` | - | 5,405.2 | 4,881.9 | 0.90 | - | 31.3 | 32.9 | 1.05 |

## hpm

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `json snapshot` | - | 155.3 | 137.9 | 0.89 | - | 5.1 | 5.1 | 0.99 |
| `filtered plain snapshot` | - | 141.2 | 123.2 | 0.87 | - | 4.6 | 4.6 | 1.01 |

## hbat

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `highlight-rust` | - | 938.9 | 812.8 | 0.87 | - | 16.8 | 16.1 | 0.96 |
| `decorated-json` | - | 507.3 | 483.8 | 0.95 | - | 15.7 | 14.9 | 0.95 |
| `small-file` | - | 17.7 | 17.1 | 0.97 | - | 2.9 | 2.2 | 0.75 |
| `plain-pipe` | 5,198.5 | 17.5 | 16.6 | 0.95 | 8.2 | 2.8 | 2.0 | 0.72 |

Original: bat 0.22.1.

## hfzf

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `fuzzy` | 2,355.6 | 175.0 | 160.7 | 0.92 | 11.8 | 27.4 | 26.8 | 0.98 |
| `fuzzy-top-100-score` | - | 223.9 | 207.6 | 0.93 | - | 26.7 | 25.8 | 0.97 |
| `terms` | 5,240.5 | 152.9 | 150.9 | 0.99 | 12.6 | 27.2 | 25.9 | 0.95 |
| `no-sort` | - | 161.9 | 140.3 | 0.87 | - | 25.8 | 25.3 | 0.98 |

Original: fzf.

## hhash

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `blake3-256mb` | - | 1,459.7 | 1,368.2 | 0.94 | - | 6.3 | 5.1 | 0.82 |
| `sha256-256mb` | 969.5 | 529.1 | 487.9 | 0.92 | 1.6 | 258.4 | 2.2 | 0.0083 |
| `check-2000-small-files` | 538.4 | 465.2 | 452.3 | 0.97 | 2.0 | 3.6 | 5.4 | 1.50 |

Original: sha256sum of macOS.

## hloc

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `tree-12000-files` | 11,736.2 | 4,009.4 | 3,870.3 | 0.97 | 9.9 | 4.7 | 3.1 | 0.67 |
| `files-json` | - | 4,034.5 | 3,919.5 | 0.97 | - | 9.2 | 6.9 | 0.75 |

Original: tokei 12.1.2.

## hsd

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `no-match` | - | 57.0 | 54.1 | 0.95 | - | 2.8 | 2.2 | 0.76 |
| `literal-in-place` | - | 119.1 | 93.7 | 0.79 | - | 3.2 | 2.2 | 0.70 |
| `captures-in-place` | - | 107.0 | 98.9 | 0.92 | - | 3.2 | 2.2 | 0.71 |
| `preview` | - | 62.2 | 78.7 | 1.27 | - | 31.1 | 30.3 | 0.97 |
| `captures-in-place-general` | - | 15,028.5 | 13,859.3 | 0.92 | - | 3.8 | 3.1 | 0.81 |
| `preview-json` | - | 1,266.4 | 1,075.8 | 0.85 | - | 116.2 | 85.5 | 0.74 |
| `preview-many-files-rss` | - | 7,797.7 | 6,624.2 | 0.85 | - | 370.5 | 255.4 | 0.69 |
| `preview-many-files-captures-rss` | - | 8,604.7 | 7,683.4 | 0.89 | - | 144.7 | 124.4 | 0.86 |

## hmd

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `mixed-gfm-html` | - | 602.1 | 547.2 | 0.91 | - | 2.9 | 2.3 | 0.80 |
| `mixed-ansi` | - | 785.1 | 766.0 | 0.98 | - | 2.7 | 2.4 | 0.90 |
| `prose-html` | - | 74.3 | 64.9 | 0.87 | - | 2.6 | 2.1 | 0.83 |
| `late-definition-html` | - | 701.7 | 635.6 | 0.91 | - | 3.7 | 3.0 | 0.83 |
| `distinct-headings-html-rss` | - | 1,755.4 | 1,657.0 | 0.94 | - | 15.1 | 15.5 | 1.02 |

## hsed

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-global` | 6,796.6 | 105.6 | 64.4 | 0.61 | 1.4 | 4.2 | 3.8 | 0.92 |
| `regex-captures` | 15,422.1 | 232.6 | 210.0 | 0.90 | 1.4 | 4.5 | 4.1 | 0.91 |
| `filter` | 4,714.2 | 510.5 | 474.9 | 0.93 | 1.3 | 3.4 | 3.2 | 0.95 |
| `general-path` | 4,408.5 | 673.3 | 620.1 | 0.92 | 1.4 | 3.9 | 3.5 | 0.90 |
| `regex-captures-general` | 16,096.5 | 16,439.0 | 15,097.0 | 0.92 | 1.4 | 4.5 | 4.2 | 0.94 |

Original: sed of macOS.

## hsqlite

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-by-scan` | 1,323.8 | 411.1 | 374.8 | 0.91 | 11.4 | 17.1 | 15.2 | 0.89 |
| `dump-300000-rows` | 2,420.4 | 891.3 | 725.7 | 0.81 | 11.5 | 17.1 | 15.1 | 0.89 |
| `indexed-lookups` | 269.1 | 353.0 | 298.4 | 0.85 | 11.5 | 16.3 | 14.5 | 0.89 |
| `insert-select-memory` | 480.4 | 1,337.7 | 1,004.0 | 0.75 | 4.6 | 36.1 | 38.7 | 1.07 |
| `join-rowid` | 450.6 | 469.2 | 402.1 | 0.86 | 11.4 | 16.3 | 14.4 | 0.89 |
| `window-row-number` | 2,922.8 | 2,406.3 | 1,859.0 | 0.77 | 11.4 | 200.3 | 193.1 | 0.96 |
| `union-except` | 392.9 | 2,716.5 | 1,678.0 | 0.62 | 12.1 | 105.6 | 121.9 | 1.16 |
| `long-text-functions` | 1,969.0 | 6,564.6 | 2,989.1 | 0.46 | 11.6 | 16.4 | 14.7 | 0.90 |
| `fts5-build-and-match` | 239.4 | 3,955.5 | 2,668.2 | 0.67 | 5.2 | 14.3 | 11.2 | 0.78 |
| `wal-update-all` | 851.4 | 9,139.0 | 6,616.4 | 0.72 | 21.1 | 29.5 | 27.5 | 0.93 |
| `repeated-join` | 7,000.5 | 7,037.9 | 5,359.6 | 0.76 | 7.8 | 38.6 | 28.2 | 0.73 |

Original: sqlite3 of macOS.

## hwc

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `default-ascii-90mb` | 3,467.0 | 147.7 | 107.0 | 0.72 | 2.3 | 4.7 | 4.0 | 0.84 |
| `lines-ascii-90mb` | 863.8 | 48.4 | 47.8 | 0.99 | 2.3 | 4.5 | 4.0 | 0.89 |
| `chars-mixed` | 6,751.1 | 114.9 | 112.6 | 0.98 | 2.3 | 4.8 | 4.0 | 0.84 |
| `words-and-max-line-mixed` | - | 767.0 | 660.9 | 0.86 | - | 4.8 | 4.0 | 0.84 |

Original: wc of macOS.

## hbench

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `analyze-16000-samples` | - | 2,513.6 | 1,653.8 | 0.66 | - | 19.7 | 12.9 | 0.66 |
| `launch-200-times` | - | 292.7 | 268.5 | 0.92 | - | 3.5 | 2.8 | 0.81 |
