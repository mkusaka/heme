# Results

Written by `summary.py`. See [README.md](README.md) for how to measure.

Measured on macOS-27.0-arm64-arm-64bit-Mach-O, 10 cores, 10 runs for each command, Heme at commit `c1a858d`, Blood v0.0.23. The machine was busy (load 174), so it gives no times: instructions and memory depend little on other work, times do.

Instructions are in millions, the smallest of all runs. Peak memory is in MiB, the median. `-`: no counterpart, or its output differs.

## hgrep

![hgrep beside bgrep. The table below has the numbers.](charts/hgrep.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-large-file` | 726.7 | 255.2 | 181.9 | 0.71 | 5.8 | 9.4 | 7.9 | 0.84 |
| `regex-large-file` | 1,505.3 | 1,272.2 | 1,100.4 | 0.86 | 6.5 | 7.9 | 6.3 | 0.80 |
| `walk-literal` | 4,651.7 | 4,079.2 | 3,819.4 | 0.94 | 7.0 | 7.1 | 4.6 | 0.65 |
| `walk-ignore-case-sorted` | 6,874.9 | 4,186.8 | 4,008.6 | 0.96 | 6.5 | 8.0 | 5.4 | 0.67 |
| `multiline-literal-prefix` | 845.7 | 236.7 | 217.3 | 0.92 | 100.9 | 100.6 | 99.4 | 0.99 |

Binary: 3.0 MiB, Blood 3.4 MiB.

Original: rg 13.0.0.

## hfd

![hfd beside bfd. The table below has the numbers.](charts/hfd.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `list-everything` | 2,935.4 | 2,469.4 | 2,384.3 | 0.97 | 12.6 | 5.5 | 4.2 | 0.77 |
| `glob-with-ignore-rules` | 3,352.7 | 2,088.9 | 2,015.5 | 0.96 | 11.6 | 6.1 | 4.5 | 0.73 |
| `regex` | 2,790.5 | 2,438.8 | 2,381.9 | 0.98 | 11.3 | 5.5 | 4.3 | 0.77 |
| `size-filter` | 5,766.6 | 3,928.4 | 3,822.3 | 0.97 | 10.7 | 6.0 | 4.7 | 0.78 |

Binary: 1.7 MiB, Blood 2.0 MiB.

Original: fd 10.4.2.

## hdu

![hdu beside bdu. The table below has the numbers.](charts/hdu.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `total of a nested tree` | 2,622.1 | 1,770.1 | 1,732.3 | 0.98 | 1.4 | 5.8 | 4.3 | 0.75 |
| `every directory of a nested tree` | 2,878.1 | 1,781.7 | 1,743.0 | 0.98 | 1.4 | 5.9 | 4.6 | 0.77 |
| `all paths, largest first` | - | 1,982.4 | 1,931.2 | 0.97 | - | 22.9 | 21.3 | 0.93 |
| `total of one flat directory` | 756.6 | 366.6 | 361.6 | 0.99 | 13.7 | 3.0 | 2.5 | 0.81 |

Binary: 1.5 MiB, Blood 1.7 MiB.

Original: du of macOS.

## hjq

![hjq beside bjq. The table below has the numbers.](charts/hjq.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `ndjson-select-project` | 16,513.9 | 1,365.7 | 1,272.3 | 0.93 | 3.1 | 3.7 | 3.0 | 0.80 |
| `ndjson-regex-raw` | 27,840.3 | 5,822.7 | 5,620.9 | 0.97 | 3.8 | 4.7 | 3.8 | 0.80 |
| `array-group-aggregate` | 11,135.9 | 4,319.5 | 4,001.8 | 0.93 | 392.1 | 388.3 | 382.6 | 0.99 |
| `array-pretty-print` | 28,781.1 | 1,349.8 | 1,184.2 | 0.88 | 392.7 | 35.1 | 34.7 | 0.99 |

Binary: 2.8 MiB, Blood 3.1 MiB.

Original: jq 1.8.2.

## hawk

![hawk beside bawk. The table below has the numbers.](charts/hawk.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-sum` | 14,127.3 | 1,028.3 | 900.5 | 0.88 | 1.9 | 4.1 | 3.3 | 0.81 |
| `regex-gsub` | 16,543.6 | 971.6 | 882.1 | 0.91 | 1.5 | 4.2 | 3.6 | 0.85 |
| `literal-filter` | 16,145.0 | 70.7 | 62.9 | 0.89 | 1.4 | 3.7 | 2.9 | 0.77 |
| `interpreter-loop` | 13,636.8 | 6,027.0 | 5,717.4 | 0.95 | 1.8 | 3.6 | 2.9 | 0.82 |
| `print-fields` | 13,875.6 | 143.9 | 149.7 | 1.04 | 1.4 | 3.7 | 3.1 | 0.82 |
| `count-field` | 12,579.6 | 237.0 | 233.8 | 0.99 | 1.4 | 3.5 | 2.8 | 0.80 |
| `gsub-print` | 21,446.9 | 223.4 | 209.2 | 0.94 | 1.5 | 4.2 | 3.4 | 0.79 |
| `sum-loop` | 6,770.4 | 1,107.2 | 1,115.9 | 1.01 | 1.4 | 3.4 | 2.7 | 0.79 |

Binary: 1.9 MiB, Blood 2.4 MiB.

Original: awk of macOS.

## hcsv

![hcsv beside bcsv. The table below has the numbers.](charts/hcsv.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `filter-plain` | - | 232.8 | 213.8 | 0.92 | - | 3.0 | 2.5 | 0.84 |
| `stats-quoted` | - | 644.7 | 456.1 | 0.71 | - | 2.8 | 2.4 | 0.83 |
| `select-quoted` | - | 699.9 | 494.5 | 0.71 | - | 2.9 | 2.4 | 0.83 |
| `to-json-plain` | - | 449.4 | 390.9 | 0.87 | - | 2.9 | 2.5 | 0.86 |

Binary: 1.3 MiB, Blood 1.6 MiB.

## hdiff

![hdiff beside bdiff. The table below has the numbers.](charts/hdiff.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `unified-scattered-edits` | 1,313.0 | 55.0 | 52.2 | 0.95 | 89.5 | 27.7 | 27.4 | 0.99 |
| `ignore-white-space` | 4,129.4 | 188.2 | 176.1 | 0.94 | 89.6 | 49.6 | 49.3 | 0.99 |
| `repetitive-rewrite` | - | 7,199.2 | 7,199.7 | 1.00 | - | 5.9 | 5.2 | 0.87 |
| `side-by-side` | - | 213.8 | 168.0 | 0.79 | - | 30.9 | 30.5 | 0.99 |

Binary: 0.8 MiB, Blood 1.1 MiB.

Original: diff of macOS.

## hsort

![hsort beside bsort. The table below has the numbers.](charts/hsort.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `log-lines` | 1,434.1 | 232.1 | 212.4 | 0.92 | 56.1 | 46.7 | 45.5 | 0.97 |
| `numeric-one-thread` | 10,854.6 | 463.8 | 448.3 | 0.97 | 183.8 | 50.9 | 50.5 | 0.99 |
| `two-csv-keys` | 11,036.7 | 474.4 | 448.3 | 0.95 | 151.1 | 63.7 | 62.9 | 0.99 |
| `spill-with-8m-buffer` | 2,806.7 | 743.5 | 591.7 | 0.80 | 16.1 | 7.6 | 6.9 | 0.91 |

Binary: 0.6 MiB, Blood 0.8 MiB.

Original: sort of macOS.

## htoml

![htoml beside btoml. The table below has the numbers.](charts/htoml.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `json` | - | 176.0 | 161.5 | 0.92 | - | 28.3 | 27.9 | 0.99 |
| `check` | - | 225.0 | 198.9 | 0.88 | - | 17.5 | 16.6 | 0.95 |
| `fmt` | - | 249.1 | 213.9 | 0.86 | - | 21.1 | 20.1 | 0.95 |
| `set` | - | 855.7 | 695.8 | 0.81 | - | 120.7 | 90.4 | 0.75 |
| `check-60-files-memory` | - | 2,181.1 | 1,800.5 | 0.83 | - | 21.9 | 21.3 | 0.97 |
| `fmt-check-60-files-memory` | - | 5,393.1 | 4,397.7 | 0.82 | - | 32.6 | 31.4 | 0.96 |

Binary: 1.2 MiB, Blood 1.2 MiB.

## hpm

![hpm beside bpm. The table below has the numbers.](charts/hpm.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `json snapshot` | - | 145.8 | 140.4 | 0.96 | - | 4.9 | 4.6 | 0.94 |
| `filtered plain snapshot` | - | 134.0 | 132.0 | 0.99 | - | 4.3 | 3.9 | 0.90 |

Binary: 1.2 MiB, Blood 1.3 MiB.

## hbat

![hbat beside bbat. The table below has the numbers.](charts/hbat.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `highlight-rust` | - | 939.2 | 887.8 | 0.95 | - | 16.8 | 16.3 | 0.97 |
| `decorated-json` | - | 507.2 | 510.4 | 1.01 | - | 15.7 | 15.1 | 0.97 |
| `small-file` | - | 17.7 | 16.1 | 0.91 | - | 2.9 | 2.4 | 0.84 |
| `plain-pipe` | 5,198.8 | 17.6 | 16.0 | 0.91 | 8.2 | 2.8 | 2.2 | 0.78 |

Binary: 1.1 MiB, Blood 1.3 MiB.

Original: bat 0.22.1.

## hfzf

![hfzf beside bfzf. The table below has the numbers.](charts/hfzf.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `fuzzy` | 2,353.7 | 175.2 | 150.8 | 0.86 | 12.2 | 27.4 | 26.9 | 0.98 |
| `fuzzy-top-100-score` | - | 224.1 | 190.2 | 0.85 | - | 26.9 | 26.2 | 0.98 |
| `terms` | 5,271.0 | 151.0 | 138.8 | 0.92 | 12.3 | 27.1 | 26.3 | 0.97 |
| `no-sort` | - | 159.3 | 130.7 | 0.82 | - | 25.8 | 25.4 | 0.99 |

Binary: 0.9 MiB, Blood 1.1 MiB.

Original: fzf.

## hhash

![hhash beside bhash. The table below has the numbers.](charts/hhash.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `blake3-256mb` | - | 1,459.2 | 1,364.2 | 0.93 | - | 6.3 | 6.0 | 0.96 |
| `sha256-256mb` | 969.3 | 529.0 | 531.2 | 1.00 | 1.6 | 258.4 | 258.0 | 1.00 |
| `check-2000-small-files` | 556.6 | 468.8 | 454.6 | 0.97 | 2.0 | 3.6 | 2.9 | 0.81 |

Binary: 0.7 MiB, Blood 0.9 MiB.

Original: sha256sum of macOS.

## hloc

![hloc beside blood-loc. The table below has the numbers.](charts/hloc.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `tree-12000-files` | 11,888.8 | 4,058.7 | 3,934.6 | 0.97 | 10.1 | 4.7 | 3.3 | 0.70 |
| `files-json` | - | 4,132.0 | 4,055.7 | 0.98 | - | 9.0 | 6.9 | 0.76 |

Binary: 0.9 MiB, Blood 1.2 MiB.

Original: tokei 12.1.2.

## hsd

![hsd beside blood-sd. The table below has the numbers.](charts/hsd.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `no-match` | - | 56.9 | 38.4 | 0.67 | - | 2.8 | 2.5 | 0.88 |
| `literal-in-place` | - | 119.6 | 81.5 | 0.68 | - | 3.2 | 2.8 | 0.87 |
| `captures-in-place` | - | 104.5 | 98.9 | 0.95 | - | 3.2 | 2.8 | 0.88 |
| `preview` | - | 62.2 | 58.1 | 0.93 | - | 31.1 | 30.6 | 0.98 |
| `captures-in-place-general` | - | 15,019.7 | 13,567.9 | 0.90 | - | 3.8 | 3.7 | 0.97 |
| `preview-json` | - | 1,269.5 | 1,124.6 | 0.89 | - | 116.2 | 114.6 | 0.99 |
| `preview-many-files-rss` | - | 7,798.6 | 6,537.1 | 0.84 | - | 370.5 | 371.0 | 1.00 |
| `preview-many-files-captures-rss` | - | 8,612.1 | 7,866.1 | 0.91 | - | 143.8 | 144.4 | 1.00 |

Binary: 1.4 MiB, Blood 1.4 MiB.

## hmd

![hmd beside bmd. The table below has the numbers.](charts/hmd.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `mixed-gfm-html` | - | 602.2 | 519.7 | 0.86 | - | 2.9 | 2.7 | 0.93 |
| `mixed-ansi` | - | 785.2 | 748.7 | 0.95 | - | 2.7 | 2.7 | 0.99 |
| `prose-html` | - | 74.4 | 65.8 | 0.89 | - | 2.6 | 2.3 | 0.91 |
| `late-definition-html` | - | 701.6 | 606.0 | 0.86 | - | 3.5 | 3.3 | 0.92 |
| `distinct-headings-html-rss` | - | 1,756.0 | 1,540.4 | 0.88 | - | 15.7 | 14.5 | 0.92 |

Binary: 1.0 MiB, Blood 1.0 MiB.

## hsed

![hsed beside bsed. The table below has the numbers.](charts/hsed.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `literal-global` | 6,797.2 | 105.5 | 62.4 | 0.59 | 1.4 | 4.2 | 3.8 | 0.92 |
| `regex-captures` | 15,424.2 | 232.7 | 209.1 | 0.90 | 1.4 | 4.5 | 4.1 | 0.92 |
| `filter` | 4,713.6 | 510.5 | 483.0 | 0.95 | 1.3 | 3.4 | 3.2 | 0.95 |
| `general-path` | 4,408.8 | 673.3 | 612.9 | 0.91 | 1.4 | 3.9 | 3.5 | 0.89 |
| `regex-captures-general` | 16,093.6 | 16,436.5 | 14,907.0 | 0.91 | 1.5 | 4.6 | 4.3 | 0.93 |

Binary: 1.2 MiB, Blood 1.2 MiB.

Original: sed of macOS.

## hsqlite

![hsqlite beside bsqlite. The table below has the numbers.](charts/hsqlite.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `group-by-scan` | 1,324.7 | 411.7 | 374.6 | 0.91 | 11.5 | 17.1 | 15.5 | 0.91 |
| `dump-300000-rows` | 2,420.1 | 887.7 | 715.9 | 0.81 | 11.5 | 17.0 | 15.4 | 0.90 |
| `indexed-lookups` | 268.8 | 352.1 | 298.9 | 0.85 | 11.5 | 16.4 | 14.7 | 0.90 |
| `insert-select-memory` | 480.5 | 1,337.8 | 1,015.8 | 0.76 | 4.6 | 36.1 | 37.7 | 1.04 |
| `join-rowid` | 450.9 | 468.4 | 402.8 | 0.86 | 11.3 | 16.3 | 14.6 | 0.90 |
| `window-row-number` | 2,925.9 | 2,411.5 | 1,859.7 | 0.77 | 11.5 | 199.9 | 193.0 | 0.97 |
| `union-except` | 393.2 | 2,720.4 | 1,658.9 | 0.61 | 12.1 | 106.2 | 123.1 | 1.16 |
| `long-text-functions` | 1,970.2 | 6,565.7 | 2,716.7 | 0.41 | 11.7 | 16.4 | 14.9 | 0.91 |
| `fts5-build-and-match` | 239.5 | 3,956.1 | 2,680.4 | 0.68 | 5.2 | 14.3 | 11.5 | 0.80 |
| `wal-update-all` | 843.4 | 9,154.5 | 6,629.9 | 0.72 | 21.1 | 29.5 | 27.6 | 0.94 |
| `repeated-join` | 6,999.4 | 7,041.9 | 5,361.5 | 0.76 | 7.7 | 36.9 | 28.6 | 0.78 |

Binary: 4.2 MiB, Blood 4.4 MiB.

Original: sqlite3 of macOS.

## hwc

![hwc beside bwc. The table below has the numbers.](charts/hwc.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `default-ascii-90mb` | 3,465.8 | 147.5 | 106.9 | 0.72 | 2.3 | 4.7 | 4.1 | 0.86 |
| `lines-ascii-90mb` | 863.8 | 48.6 | 48.2 | 0.99 | 2.3 | 4.7 | 4.1 | 0.87 |
| `chars-mixed` | 6,749.5 | 114.8 | 115.2 | 1.00 | 2.3 | 4.8 | 4.1 | 0.87 |
| `words-and-max-line-mixed` | - | 767.0 | 769.1 | 1.00 | - | 4.8 | 4.2 | 0.87 |

Binary: 0.6 MiB, Blood 0.9 MiB.

Original: wc of macOS.

## hbench

![hbench beside bbench. The table below has the numbers.](charts/hbench.svg)

| Workload | Instructions: original | Blood | Heme | Heme / Blood | Peak memory: original | Blood | Heme | Heme / Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `analyze-16000-samples` | - | 2,511.0 | 1,680.9 | 0.67 | - | 19.8 | 22.2 | 1.12 |
| `launch-200-times` | - | 292.3 | 272.3 | 0.93 | - | 3.5 | 3.2 | 0.92 |

Binary: 1.4 MiB, Blood 1.6 MiB.
