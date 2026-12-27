# Results

Written by `summary.py`. See [README.md](README.md) for how to measure.

Measured on macOS-27.0-arm64-arm-64bit-Mach-O, 10 cores, 10 runs for each command, Heme at commit `d418abf`, Blood v0.0.23. The machine was busy (load 195), so there are no times: instructions and memory depend little on other work, times do.

Instructions are in millions, the smallest of all runs. Peak memory is in MiB, the median. `-`: no counterpart, or its output differs.

## hgrep

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-large-file` | 725.8 | 255.0 | 218.0 | 0.85 | 5.8 | 9.4 | 7.7 | 0.83 |
| `regex-large-file` | 1,505.0 | 1,270.4 | 1,103.1 | 0.87 | 6.4 | 7.9 | 6.0 | 0.76 |
| `walk-literal` | 4,658.8 | 4,076.1 | 3,867.8 | 0.95 | 6.9 | 6.9 | 4.5 | 0.66 |
| `walk-ignore-case-sorted` | 5,122.0 | 4,211.7 | 4,037.3 | 0.96 | 6.5 | 7.9 | 5.2 | 0.65 |
| `multiline-literal-prefix` | 852.8 | 237.0 | 218.4 | 0.92 | 101.0 | 100.6 | 99.1 | 0.99 |

Original: rg 13.0.0.

## hfd

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `list-everything` | 3,795.2 | 2,918.5 | 2,272.9 | 0.78 | 12.3 | 5.5 | 3.7 | 0.68 |
| `glob-with-ignore-rules` | 3,791.6 | 2,735.2 | 2,500.6 | 0.91 | 11.7 | 6.1 | 3.7 | 0.60 |
| `regex` | 2,791.6 | 3,073.1 | 2,296.2 | 0.75 | 11.4 | 5.6 | 3.8 | 0.68 |
| `size-filter` | 5,750.1 | 3,912.0 | 2,671.0 | 0.68 | 10.8 | 5.9 | 4.1 | 0.69 |

Original: fd 10.4.2.

## hdu

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `total of a nested tree` | 3,321.6 | 2,493.9 | 2,441.3 | 0.98 | 1.4 | 5.8 | 3.8 | 0.65 |
| `every directory of a nested tree` | 2,688.7 | 1,786.9 | 1,758.5 | 0.98 | 1.5 | 5.9 | 3.9 | 0.66 |
| `all paths, largest first` | - | 1,955.6 | 1,982.7 | 1.01 | - | 23.8 | 19.2 | 0.81 |
| `total of one flat directory` | 760.3 | 366.1 | 361.4 | 0.99 | 13.6 | 3.0 | 2.0 | 0.66 |

Original: du of macOS.

## hjq

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `ndjson-select-project` | 16,515.3 | 1,364.9 | 1,195.4 | 0.88 | 3.2 | 3.7 | 2.9 | 0.77 |
| `ndjson-regex-raw` | 27,832.5 | 5,821.2 | 2,532.5 | 0.44 | 3.7 | 4.7 | 3.5 | 0.74 |
| `array-group-aggregate` | 11,109.1 | 4,320.7 | 2,637.2 | 0.61 | 391.9 | 388.5 | 182.4 | 0.47 |
| `array-pretty-print` | 28,778.1 | 1,349.7 | 1,227.9 | 0.91 | 392.4 | 35.1 | 34.8 | 0.99 |

Original: jq 1.8.2.

## hawk

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-sum` | 14,128.5 | 1,028.3 | 900.6 | 0.88 | 1.9 | 4.1 | 3.4 | 0.81 |
| `regex-gsub` | 16,546.6 | 971.6 | 882.3 | 0.91 | 1.5 | 4.2 | 3.6 | 0.84 |
| `literal-filter` | 16,146.6 | 70.8 | 62.9 | 0.89 | 1.4 | 3.7 | 2.9 | 0.77 |
| `interpreter-loop` | 13,635.8 | 6,027.1 | 5,716.8 | 0.95 | 1.8 | 3.6 | 2.9 | 0.82 |
| `print-fields` | 13,876.4 | 143.9 | 149.8 | 1.04 | 1.4 | 3.7 | 3.1 | 0.83 |
| `count-field` | 12,580.4 | 237.1 | 233.9 | 0.99 | 1.4 | 3.5 | 2.8 | 0.80 |
| `gsub-print` | 21,449.9 | 223.5 | 209.1 | 0.94 | 1.5 | 4.2 | 3.4 | 0.80 |
| `sum-loop` | 6,769.6 | 1,107.1 | 1,115.9 | 1.01 | 1.4 | 3.4 | 2.7 | 0.79 |

Original: awk of macOS.

## hcsv

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `filter-plain` | - | 232.8 | 213.9 | 0.92 | - | 3.0 | 2.5 | 0.83 |
| `stats-quoted` | - | 644.4 | 455.9 | 0.71 | - | 2.8 | 2.3 | 0.83 |
| `select-quoted` | - | 700.0 | 494.2 | 0.71 | - | 2.9 | 2.5 | 0.84 |
| `to-json-plain` | - | 449.5 | 390.9 | 0.87 | - | 2.9 | 2.5 | 0.86 |

## hdiff

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `unified-scattered-edits` | 1,313.9 | 55.1 | 61.0 | 1.11 | 89.5 | 27.7 | 27.4 | 0.99 |
| `ignore-white-space` | 4,130.0 | 188.2 | 186.0 | 0.99 | 89.6 | 49.6 | 49.1 | 0.99 |
| `repetitive-rewrite` | - | 7,199.0 | 7,231.4 | 1.00 | - | 5.9 | 5.5 | 0.92 |
| `side-by-side` | - | 213.7 | 155.2 | 0.73 | - | 30.8 | 30.3 | 0.98 |

Original: diff of macOS.

## hsort

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `log-lines` | 1,435.0 | 231.8 | 212.6 | 0.92 | 57.5 | 46.2 | 46.3 | 1.00 |
| `numeric-one-thread` | 10,856.5 | 464.1 | 448.6 | 0.97 | 183.9 | 50.9 | 50.5 | 0.99 |
| `two-csv-keys` | 11,037.6 | 474.4 | 449.1 | 0.95 | 151.2 | 63.6 | 64.0 | 1.01 |
| `spill-with-8m-buffer` | 2,810.9 | 741.4 | 589.3 | 0.79 | 15.8 | 7.6 | 6.9 | 0.91 |

Original: sort of macOS.

## htoml

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `json` | - | 176.5 | 213.3 | 1.21 | - | 28.3 | 27.7 | 0.98 |
| `check` | - | 225.9 | 253.4 | 1.12 | - | 17.8 | 15.4 | 0.86 |
| `fmt` | - | 250.3 | 242.5 | 0.97 | - | 23.0 | 20.5 | 0.89 |
| `set` | - | 858.0 | 849.4 | 0.99 | - | 122.2 | 87.6 | 0.72 |
| `check-60-files-memory` | - | 2,193.1 | 2,075.2 | 0.95 | - | 22.3 | 20.5 | 0.92 |
| `fmt-check-60-files-memory` | - | 5,405.6 | 4,887.8 | 0.90 | - | 32.8 | 32.5 | 0.99 |

## hpm

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `json snapshot` | - | 167.7 | 141.8 | 0.85 | - | 5.2 | 5.3 | 1.01 |
| `filtered plain snapshot` | - | 149.6 | 124.9 | 0.83 | - | 4.5 | 4.5 | 1.00 |

## hbat

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `highlight-rust` | - | 939.1 | 887.8 | 0.95 | - | 16.8 | 16.3 | 0.97 |
| `decorated-json` | - | 507.3 | 510.4 | 1.01 | - | 15.7 | 15.2 | 0.97 |
| `small-file` | - | 17.6 | 16.1 | 0.91 | - | 2.9 | 2.4 | 0.84 |
| `plain-pipe` | 5,197.6 | 17.6 | 16.0 | 0.91 | 8.2 | 2.8 | 2.2 | 0.80 |

Original: bat 0.22.1.

## hfzf

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `fuzzy` | 2,424.4 | 177.7 | 162.9 | 0.92 | 15.4 | 27.5 | 26.8 | 0.97 |
| `fuzzy-top-100-score` | - | 225.5 | 209.4 | 0.93 | - | 26.6 | 25.9 | 0.97 |
| `terms` | 5,251.1 | 152.0 | 151.2 | 0.99 | 12.2 | 27.1 | 25.9 | 0.95 |
| `no-sort` | - | 162.8 | 141.3 | 0.87 | - | 25.8 | 25.3 | 0.98 |

Original: fzf.

## hhash

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `blake3-256mb` | - | 1,460.3 | 1,370.9 | 0.94 | - | 7.7 | 5.1 | 0.67 |
| `sha256-256mb` | 969.3 | 529.5 | 487.9 | 0.92 | 1.6 | 258.4 | 2.2 | 0.0083 |
| `check-2000-small-files` | 591.5 | 464.5 | 451.8 | 0.97 | 2.0 | 3.6 | 5.4 | 1.50 |

Original: sha256sum of macOS.

## hloc

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `tree-12000-files` | 11,803.9 | 4,180.8 | 4,076.2 | 0.97 | 9.8 | 4.7 | 3.1 | 0.67 |
| `files-json` | - | 4,142.1 | 3,973.7 | 0.96 | - | 9.3 | 6.9 | 0.74 |

Original: tokei 12.1.2.

## hsd

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `no-match` | - | 57.0 | 54.1 | 0.95 | - | 2.8 | 2.2 | 0.76 |
| `literal-in-place` | - | 122.7 | 96.4 | 0.79 | - | 3.2 | 2.2 | 0.70 |
| `captures-in-place` | - | 108.9 | 100.8 | 0.93 | - | 3.2 | 2.2 | 0.71 |
| `preview` | - | 62.2 | 78.8 | 1.27 | - | 31.1 | 30.3 | 0.97 |
| `captures-in-place-general` | - | 15,029.4 | 13,858.2 | 0.92 | - | 3.8 | 3.1 | 0.81 |
| `preview-json` | - | 1,266.4 | 1,075.1 | 0.85 | - | 116.2 | 85.5 | 0.74 |
| `preview-many-files-rss` | - | 7,812.0 | 6,616.4 | 0.85 | - | 370.5 | 255.4 | 0.69 |
| `preview-many-files-captures-rss` | - | 8,603.9 | 7,687.3 | 0.89 | - | 143.3 | 124.5 | 0.87 |

## hmd

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `mixed-gfm-html` | - | 602.1 | 519.6 | 0.86 | - | 2.9 | 2.6 | 0.92 |
| `mixed-ansi` | - | 785.2 | 748.4 | 0.95 | - | 2.7 | 2.6 | 0.99 |
| `prose-html` | - | 74.3 | 65.9 | 0.89 | - | 2.6 | 2.3 | 0.91 |
| `late-definition-html` | - | 701.4 | 606.3 | 0.86 | - | 3.7 | 3.2 | 0.88 |
| `distinct-headings-html-rss` | - | 1,755.6 | 1,540.0 | 0.88 | - | 15.0 | 14.4 | 0.96 |

## hsed

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-global` | 6,797.9 | 105.6 | 62.4 | 0.59 | 1.4 | 4.2 | 3.8 | 0.92 |
| `regex-captures` | 15,427.1 | 232.7 | 209.1 | 0.90 | 1.4 | 4.5 | 4.1 | 0.92 |
| `filter` | 4,715.0 | 510.6 | 482.7 | 0.95 | 1.3 | 3.4 | 3.3 | 0.95 |
| `general-path` | 4,409.2 | 673.5 | 613.0 | 0.91 | 1.4 | 3.9 | 3.5 | 0.89 |
| `regex-captures-general` | 16,097.0 | 16,441.1 | 14,907.2 | 0.91 | 1.4 | 4.6 | 4.3 | 0.93 |

Original: sed of macOS.

## hsqlite

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-by-scan` | 1,321.7 | 410.2 | 374.3 | 0.91 | 11.5 | 17.1 | 15.2 | 0.89 |
| `dump-300000-rows` | 2,419.8 | 888.2 | 727.9 | 0.82 | 11.5 | 17.1 | 15.2 | 0.89 |
| `indexed-lookups` | 268.3 | 351.5 | 298.0 | 0.85 | 11.5 | 16.4 | 14.5 | 0.89 |
| `insert-select-memory` | 480.7 | 1,337.7 | 1,002.5 | 0.75 | 4.6 | 36.1 | 37.6 | 1.04 |
| `join-rowid` | 449.8 | 467.7 | 401.8 | 0.86 | 11.4 | 16.3 | 14.4 | 0.89 |
| `window-row-number` | 2,924.0 | 2,432.4 | 1,879.8 | 0.77 | 11.4 | 200.3 | 192.3 | 0.96 |
| `union-except` | 392.6 | 2,715.5 | 1,667.5 | 0.61 | 12.1 | 106.2 | 121.9 | 1.15 |
| `long-text-functions` | 1,968.8 | 6,564.1 | 2,989.6 | 0.46 | 11.5 | 16.4 | 14.7 | 0.90 |
| `fts5-build-and-match` | 239.7 | 3,956.0 | 2,668.6 | 0.67 | 5.2 | 14.3 | 11.2 | 0.78 |
| `wal-update-all` | 839.3 | 9,148.4 | 6,614.0 | 0.72 | 21.1 | 29.6 | 27.5 | 0.93 |
| `repeated-join` | 7,001.7 | 7,041.8 | 5,361.3 | 0.76 | 7.7 | 38.3 | 28.2 | 0.74 |

Original: sqlite3 of macOS.

## hwc

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `default-ascii-90mb` | 3,466.2 | 147.6 | 106.3 | 0.72 | 2.3 | 4.7 | 4.0 | 0.84 |
| `lines-ascii-90mb` | 864.3 | 48.7 | 47.8 | 0.98 | 2.3 | 4.8 | 4.0 | 0.84 |
| `chars-mixed` | 6,750.8 | 114.9 | 112.6 | 0.98 | 2.3 | 4.7 | 4.0 | 0.85 |
| `words-and-max-line-mixed` | - | 767.0 | 661.0 | 0.86 | - | 4.8 | 4.0 | 0.84 |

Original: wc of macOS.

## hbench

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `analyze-16000-samples` | - | 2,513.6 | 1,653.7 | 0.66 | - | 19.2 | 13.0 | 0.67 |
| `launch-200-times` | - | 292.4 | 267.4 | 0.91 | - | 3.5 | 2.8 | 0.81 |
