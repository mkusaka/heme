# Results

Written by `summary.py`. See [README.md](README.md) for how to measure.

Measured on macOS-27.0-arm64-arm-64bit-Mach-O, 10 cores, 10 runs for each command, Heme at commit `0cf7676`, Blood v0.0.23. The machine was busy (load 344), so there are no times: instructions and memory depend little on other work, times do.

Instructions are in millions, the smallest of all runs. Peak memory is in MiB, the median. `-`: no counterpart, or its output differs.

## hgrep

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-large-file` | 727.3 | 256.5 | 217.9 | 0.85 | 5.8 | 9.3 | 7.7 | 0.83 |
| `regex-large-file` | 1,508.3 | 1,272.0 | 1,103.7 | 0.87 | 6.5 | 7.9 | 6.0 | 0.76 |
| `walk-literal` | 4,819.9 | 4,602.0 | 4,050.4 | 0.88 | 6.9 | 6.9 | 4.3 | 0.62 |
| `walk-ignore-case-sorted` | 6,915.9 | 5,122.4 | 4,122.6 | 0.80 | 6.5 | 8.0 | 5.3 | 0.67 |
| `multiline-literal-prefix` | 854.0 | 237.5 | 218.5 | 0.92 | 101.0 | 100.6 | 99.2 | 0.99 |

Original: rg 13.0.0.

## hfd

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `list-everything` | 2,933.9 | 2,452.3 | 2,303.0 | 0.94 | 12.4 | 5.5 | 3.7 | 0.67 |
| `glob-with-ignore-rules` | 3,319.9 | 2,102.0 | 1,951.0 | 0.93 | 11.6 | 6.2 | 3.7 | 0.59 |
| `regex` | 2,795.6 | 2,451.0 | 2,287.3 | 0.93 | 11.5 | 5.6 | 3.8 | 0.68 |
| `size-filter` | 6,463.7 | 3,976.2 | 2,742.3 | 0.69 | 10.6 | 6.0 | 4.2 | 0.70 |

Original: fd 10.4.2.

## hdu

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `total of a nested tree` | 3,215.9 | 1,773.0 | 1,738.4 | 0.98 | 1.4 | 5.7 | 3.8 | 0.67 |
| `every directory of a nested tree` | 3,171.4 | 1,837.2 | 1,786.6 | 0.97 | 1.5 | 5.9 | 3.9 | 0.66 |
| `all paths, largest first` | - | 2,100.1 | 2,113.3 | 1.01 | - | 23.0 | 19.6 | 0.85 |
| `total of one flat directory` | 758.8 | 366.0 | 361.2 | 0.99 | 13.6 | 3.1 | 2.0 | 0.66 |

Original: du of macOS.

## hjq

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `ndjson-select-project` | 16,524.7 | 1,366.0 | 1,196.5 | 0.88 | 3.1 | 3.7 | 2.9 | 0.77 |
| `ndjson-regex-raw` | 27,829.4 | 5,822.0 | 2,533.8 | 0.44 | 3.7 | 4.7 | 3.5 | 0.75 |
| `array-group-aggregate` | 11,120.9 | 4,345.7 | 2,642.8 | 0.61 | 392.8 | 388.3 | 183.2 | 0.47 |
| `array-pretty-print` | 28,826.4 | 1,357.7 | 1,232.8 | 0.91 | 392.5 | 35.0 | 34.6 | 0.99 |

Original: jq 1.8.2.

## hawk

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-sum` | 14,130.2 | 1,029.0 | 869.1 | 0.84 | 2.0 | 4.2 | 2.9 | 0.70 |
| `regex-gsub` | 16,556.2 | 972.1 | 839.1 | 0.86 | 1.5 | 4.2 | 3.2 | 0.74 |
| `literal-filter` | 16,159.7 | 70.9 | 66.4 | 0.94 | 1.4 | 3.7 | 2.4 | 0.65 |
| `interpreter-loop` | 13,640.0 | 6,027.8 | 2,398.4 | 0.40 | 1.9 | 3.6 | 2.3 | 0.65 |
| `print-fields` | 13,884.7 | 144.4 | 158.9 | 1.10 | 1.4 | 3.7 | 2.7 | 0.72 |
| `count-field` | 12,582.6 | 237.1 | 138.4 | 0.58 | 1.4 | 3.5 | 2.4 | 0.67 |
| `gsub-print` | 21,454.5 | 223.8 | 171.5 | 0.77 | 1.5 | 4.2 | 2.8 | 0.66 |
| `sum-loop` | 6,772.1 | 1,107.4 | 726.7 | 0.66 | 1.4 | 3.4 | 2.2 | 0.65 |

Original: awk of macOS.

## hcsv

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `filter-plain` | - | 233.6 | 209.7 | 0.90 | - | 3.0 | 2.5 | 0.81 |
| `stats-quoted` | - | 645.2 | 473.3 | 0.73 | - | 2.8 | 2.3 | 0.81 |
| `select-quoted` | - | 701.2 | 473.0 | 0.67 | - | 2.9 | 2.5 | 0.85 |
| `to-json-plain` | - | 450.3 | 443.3 | 0.98 | - | 2.9 | 2.3 | 0.82 |

## hdiff

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `unified-scattered-edits` | 1,319.8 | 55.6 | 61.5 | 1.10 | 89.5 | 27.7 | 27.4 | 0.99 |
| `ignore-white-space` | 4,140.9 | 191.7 | 190.2 | 0.99 | 89.6 | 49.6 | 49.2 | 0.99 |
| `repetitive-rewrite` | - | 7,200.7 | 7,231.8 | 1.00 | - | 5.9 | 5.5 | 0.93 |
| `side-by-side` | - | 215.4 | 156.5 | 0.73 | - | 30.8 | 30.3 | 0.98 |

Original: diff of macOS.

## hsort

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `log-lines` | 1,444.7 | 234.0 | 246.8 | 1.05 | 57.2 | 45.7 | 48.0 | 1.05 |
| `numeric-one-thread` | 10,871.1 | 470.9 | 506.2 | 1.07 | 183.8 | 50.9 | 50.5 | 0.99 |
| `two-csv-keys` | 11,059.2 | 477.7 | 489.6 | 1.02 | 150.1 | 64.3 | 62.4 | 0.97 |
| `spill-with-8m-buffer` | 2,800.4 | 743.9 | 647.5 | 0.87 | 16.2 | 7.8 | 8.4 | 1.08 |

Original: sort of macOS.

## htoml

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `json` | - | 176.9 | 213.3 | 1.21 | - | 28.3 | 27.8 | 0.98 |
| `check` | - | 226.2 | 253.7 | 1.12 | - | 17.5 | 15.4 | 0.88 |
| `fmt` | - | 251.2 | 242.4 | 0.96 | - | 23.7 | 20.5 | 0.87 |
| `set` | - | 866.5 | 850.4 | 0.98 | - | 122.1 | 87.7 | 0.72 |
| `check-60-files-memory` | - | 2,186.0 | 2,083.6 | 0.95 | - | 21.1 | 20.0 | 0.95 |
| `fmt-check-60-files-memory` | - | 5,414.1 | 4,891.3 | 0.90 | - | 31.5 | 34.0 | 1.08 |

## hpm

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `json snapshot` | - | 183.6 | 147.8 | 0.81 | - | 5.7 | 5.6 | 0.99 |
| `filtered plain snapshot` | - | 163.3 | 128.3 | 0.79 | - | 4.8 | 4.8 | 1.00 |

## hbat

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `highlight-rust` | - | 939.7 | 813.6 | 0.87 | - | 16.8 | 16.1 | 0.96 |
| `decorated-json` | - | 507.2 | 483.9 | 0.95 | - | 15.7 | 14.9 | 0.95 |
| `small-file` | - | 17.7 | 17.1 | 0.97 | - | 2.9 | 2.2 | 0.75 |
| `plain-pipe` | 5,203.1 | 18.1 | 17.1 | 0.94 | 8.2 | 2.8 | 2.0 | 0.72 |

Original: bat 0.22.1.

## hfzf

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `fuzzy` | 2,466.3 | 177.4 | 163.1 | 0.92 | 15.3 | 27.4 | 26.8 | 0.98 |
| `fuzzy-top-100-score` | - | 226.1 | 210.7 | 0.93 | - | 26.9 | 25.8 | 0.96 |
| `terms` | 5,304.9 | 154.1 | 150.7 | 0.98 | 13.9 | 27.1 | 25.9 | 0.95 |
| `no-sort` | - | 163.5 | 140.4 | 0.86 | - | 25.8 | 25.3 | 0.98 |

Original: fzf.

## hhash

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `blake3-256mb` | - | 1,462.9 | 1,379.2 | 0.94 | - | 8.0 | 5.1 | 0.64 |
| `sha256-256mb` | 976.2 | 529.7 | 490.0 | 0.93 | 1.6 | 258.4 | 2.2 | 0.0083 |
| `check-2000-small-files` | 545.6 | 467.1 | 458.6 | 0.98 | 2.0 | 3.6 | 5.4 | 1.48 |

Original: sha256sum of macOS.

## hloc

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `tree-12000-files` | 11,910.5 | 4,144.6 | 4,027.7 | 0.97 | 10.0 | 4.6 | 3.1 | 0.68 |
| `files-json` | - | 4,283.2 | 4,221.3 | 0.99 | - | 8.9 | 6.8 | 0.76 |

Original: tokei 12.1.2.

## hsd

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `no-match` | - | 57.0 | 54.1 | 0.95 | - | 2.8 | 2.2 | 0.76 |
| `literal-in-place` | - | 114.2 | 89.0 | 0.78 | - | 3.2 | 2.2 | 0.70 |
| `captures-in-place` | - | 98.4 | 89.4 | 0.91 | - | 3.2 | 2.2 | 0.71 |
| `preview` | - | 63.2 | 81.1 | 1.28 | - | 31.1 | 30.3 | 0.97 |
| `captures-in-place-general` | - | 15,018.3 | 13,854.9 | 0.92 | - | 4.1 | 3.1 | 0.75 |
| `preview-json` | - | 1,273.7 | 1,083.1 | 0.85 | - | 116.2 | 85.5 | 0.74 |
| `preview-many-files-rss` | - | 7,882.0 | 6,634.4 | 0.84 | - | 365.5 | 256.9 | 0.70 |
| `preview-many-files-captures-rss` | - | 8,607.1 | 7,689.0 | 0.89 | - | 143.9 | 124.5 | 0.86 |

## hmd

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `mixed-gfm-html` | - | 602.8 | 547.8 | 0.91 | - | 2.9 | 2.3 | 0.80 |
| `mixed-ansi` | - | 785.9 | 767.5 | 0.98 | - | 2.7 | 2.4 | 0.90 |
| `prose-html` | - | 74.5 | 65.5 | 0.88 | - | 2.6 | 2.1 | 0.83 |
| `late-definition-html` | - | 701.8 | 635.9 | 0.91 | - | 3.7 | 3.0 | 0.82 |
| `distinct-headings-html-rss` | - | 1,757.8 | 1,658.4 | 0.94 | - | 14.9 | 13.8 | 0.92 |

## hsed

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-global` | 6,801.4 | 105.6 | 64.8 | 0.61 | 1.4 | 4.2 | 3.8 | 0.92 |
| `regex-captures` | 15,429.9 | 233.0 | 210.1 | 0.90 | 1.4 | 4.5 | 4.1 | 0.91 |
| `filter` | 4,716.4 | 510.5 | 472.6 | 0.93 | 1.3 | 3.4 | 3.2 | 0.95 |
| `general-path` | 4,412.0 | 673.6 | 620.1 | 0.92 | 1.4 | 3.9 | 3.5 | 0.89 |
| `regex-captures-general` | 16,106.1 | 16,441.8 | 15,095.8 | 0.92 | 1.5 | 4.4 | 4.1 | 0.94 |

Original: sed of macOS.

## hsqlite

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-by-scan` | 1,326.4 | 411.6 | 375.1 | 0.91 | 11.4 | 17.1 | 12.8 | 0.75 |
| `dump-300000-rows` | 2,422.6 | 885.0 | 806.0 | 0.91 | 11.5 | 17.1 | 12.7 | 0.75 |
| `indexed-lookups` | 270.1 | 353.7 | 306.7 | 0.87 | 11.5 | 16.4 | 12.1 | 0.74 |
| `insert-select-memory` | 480.8 | 1,340.4 | 1,185.8 | 0.88 | 4.6 | 36.1 | 37.8 | 1.05 |
| `join-rowid` | 451.3 | 469.9 | 406.8 | 0.87 | 11.3 | 16.3 | 12.0 | 0.74 |
| `window-row-number` | 2,925.9 | 2,427.5 | 1,933.9 | 0.80 | 11.4 | 201.4 | 193.7 | 0.96 |
| `union-except` | 393.9 | 2,730.5 | 1,733.0 | 0.63 | 12.1 | 106.6 | 120.0 | 1.13 |
| `long-text-functions` | 1,971.9 | 6,570.4 | 2,574.9 | 0.39 | 11.6 | 16.4 | 12.0 | 0.73 |
| `fts5-build-and-match` | 234.5 | 3,957.8 | 3,191.2 | 0.81 | 5.2 | 14.4 | 12.1 | 0.84 |
| `wal-update-all` | 845.7 | 9,167.4 | 7,009.7 | 0.76 | 21.0 | 29.4 | 23.1 | 0.78 |
| `repeated-join` | 7,001.7 | 7,048.2 | 5,621.3 | 0.80 | 7.7 | 38.8 | 26.7 | 0.69 |

Original: sqlite3 of macOS.

## hwc

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `default-ascii-90mb` | 3,468.7 | 148.1 | 107.1 | 0.72 | 2.3 | 4.7 | 3.9 | 0.84 |
| `lines-ascii-90mb` | 865.1 | 48.0 | 48.1 | 1.00 | 2.3 | 4.8 | 4.0 | 0.85 |
| `chars-mixed` | 6,756.1 | 115.3 | 113.2 | 0.98 | 2.3 | 4.8 | 4.0 | 0.84 |
| `words-and-max-line-mixed` | - | 768.3 | 661.8 | 0.86 | - | 4.8 | 4.0 | 0.84 |

Original: wc of macOS.

## hbench

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `analyze-16000-samples` | - | 2,516.1 | 1,655.8 | 0.66 | - | 19.7 | 13.3 | 0.67 |
| `launch-200-times` | - | 303.2 | 278.7 | 0.92 | - | 3.5 | 2.8 | 0.80 |
