# Blood v0.0.25 to v0.0.28: local performance comparison

In the initial comparison, Heme's overall instruction count was nearly unchanged: 87 of 90 comparable workloads stayed within 5%. Rendering many distinct Markdown headings regressed in both implementations. Blood's FTS5 build became much faster while Heme's initially did not. [Porting the missing batch path](#fts5-after-porting-the-batch-path) closed that gap. The original comparison below is preserved, not recomputed with one newer result.

## Standard workloads (before the FTS5 port)

Geometric means of per-workload ratios, equally weighted. Negative changes mean less time, memory or work. The last two columns compare Heme with Blood at the same pin. Times are indicative only: the machine was busy.

| Metric | Heme change | Blood change | Heme/Blood before | Heme/Blood after |
|---|---:|---:|---:|---:|
| Instructions | +0.3% | −2.4% | 0.904 | 0.929 |
| Peak RSS | +0.7% | +1.7% | 0.895 | 0.887 |
| CPU time | +0.9% | −2.4% | 0.908 | 0.939 |
| Wall time | −0.6% | −4.2% | 0.911 | 0.946 |

## Follow-up measurements (before the FTS5 port)

Medians of 12 fresh runs per binary, before → after. The last three queries are additional probes, not part of the means above.

| Workload | Heme ms | Blood ms | Heme peak MiB | Blood peak MiB |
|---|---:|---:|---:|---:|
| hmd distinct-headings-html-rss | 92.19 → 146.52 | 99.97 → 142.43 | 14.47 → 19.67 | 14.77 → 21.68 |
| hwc words-and-max-line-mixed | 18.81 → 11.79 | 18.99 → 11.92 | 4.22 → 6.25 | 4.75 → 7.00 |
| hfzf no-sort | 19.77 → 19.02 | 19.92 → 18.80 | 25.47 → 6.84 | 25.78 → 7.34 |
| hsort spill-with-8m-buffer | 73.73 → 67.83 | 80.99 → 69.33 | 6.08 → 9.65 | 6.61 → 9.83 |
| hhash blake3-256mb | 26.16 → 25.08 | 27.16 → 34.42 | 5.06 → 5.02 | 5.85 → 5.95 |
| hsqlite long-text-functions | 181.22 → 151.27 | 490.53 → 506.77 | 14.81 → 14.72 | 16.19 → 16.25 |
| hsqlite fts5-build-and-match | 171.09 → 172.25 | 243.93 → 30.75 | 11.20 → 11.46 | 14.27 → 15.38 |
| hsqlite repeated-join | 548.72 → 561.32 | 754.92 → 667.23 | 27.45 → 27.44 | 36.59 → 36.69 |
| hsqlite indexed MAX | 8.19 → 2.98 | 8.03 → 3.25 | 14.47 → 3.78 | 15.75 → 5.11 |
| hsqlite indexed IN | 22.69 → 5.25 | 24.73 → 5.26 | 14.57 → 8.98 | 15.84 → 10.47 |
| hsqlite rowid OR | 23.04 → 3.06 | 26.76 → 3.09 | 14.47 → 3.67 | 15.71 → 5.05 |

The Markdown workload used 39.3% more instructions in Heme and 28.4% more in Blood. The [switch to ordered maps](tools/hmd.md#bloods-design) is a candidate explanation, not an isolated cause. For `hwc`, instructions changed by only +0.2% in Heme despite the shorter elapsed time and higher memory use. For BLAKE3, Blood's instructions increased by 51.9% while Heme's were flat.

## What changed in the implementations

Changes in the 12-run medians from v0.0.25 to the initial v0.0.28 port. Negative means less. These are measured workload effects, not isolated estimates of compiler performance.

| Workload | Heme wall | Blood wall | Heme instructions | Blood instructions |
|---|---:|---:|---:|---:|
| SQLite indexed MAX | −63.7% | −59.5% | −81.5% | −81.4% |
| SQLite indexed IN | −76.9% | −78.7% | −92.2% | −92.6% |
| SQLite rowid OR | −86.7% | −88.4% | −96.2% | −96.7% |
| wc words and longest line | −37.3% | −37.2% | +0.2% | +0.1% |
| sort spill with 8 MiB | −8.0% | −14.4% | −10.1% | −13.6% |
| fzf no-sort | −3.8% | −5.6% | −5.0% | −5.0% |
| Markdown distinct headings | +58.9% | +42.5% | +39.3% | +28.4% |

- **Less work:** `MAX` can seek the end of the index, and the tested `IN` and `OR` predicates use bounded probes rather than scanning the table. The large instruction reductions in both implementations support an algorithmic explanation for these queries, not a general SQLite speedup.
- **More concurrency:** `wc` raised the worker cap from four to eight and moved to dynamically assigned tiles. It finished earlier with approximately the same instruction count and about 2 MiB more peak RSS. The measurements do not separate worker count from scheduling.
- **Memory trade-offs:** `sort` changed the run budget and per-line accounting for spills. Both implementations executed fewer instructions but used more peak memory in this case. `fzf --no-sort` can stream reusable chunks instead of retaining the input; peak RSS fell 73.1% in Heme and 71.5% in Blood.

## FTS5 after porting the batch path

The standard `fts5-build-and-match` workload inserts 10,000 rows with `INSERT SELECT`, then runs two searches. Heme initially batched `INSERT VALUES` only. The [engine change](tools/hsqlite-engine.md#blood-v0028-update-partial) extends batching to eligible `INSERT SELECT` statements and normal-content deletes. It accumulates postings and averages across rows and spills between documents at the 1 MiB threshold. The workload exercises the insert path, not delete throughput.

A separate same-session comparison used the saved pre-change Heme binary, rebuilt Heme and pinned Blood. Each returned `1400` and `100` with exit code 0. Medians of 30 runs each, ten rotating rounds of three timed runs and one warmup per command per round:

| Binary | Wall ms | CPU ms | Million instructions | Peak MiB |
|---|---:|---:|---:|---:|
| Heme before batching `INSERT SELECT` | 173.14 | 167.39 | 2,732.73 | 11.27 |
| Heme after | 30.20 | 24.45 | 401.62 | 13.25 |
| Blood v0.0.28 | 34.28 | 28.80 | 475.25 | 15.59 |

Heme took 5.7 times less wall time and retired 85.3% fewer instructions at a cost of about 2 MiB of peak RSS. The prior gap was not evidence of a language performance difference. The host remained busy (one-minute load 9.2 before, 8.0 after); do not infer a general ranking from the small remaining time difference.

## Method

Apple M1 Max, macOS ARM64, rustc 1.100.1, hyperfine 2.0.0. Compared `02939d2` with the uncommitted v0.0.28 port, both built with `cargo build --release --locked`. Blood binaries used their respective pinned sources and toolchains (`427981f4` and `c3b7430d`). This was not a clean-tree publication run.

Used the setup and arguments in `benchmarks/workloads` and the measurement functions in `benchmarks/run.py`. Each of the four binaries ran once for output and exit-code comparison, then once in each of four rounds with rotating order. The capture was the warmup. All 20 tools and 93 workloads ran. Excluded both live process snapshots and `hbench launch-200-times` from the means because their outputs are dynamic. The other 90 matched across all four binaries, using the specified normalization or exact comparison. Follow-ups are separate from the initial four rounds.

Additional probes on the standard `hsqlite` fixture (`a.db`, 300,000 rows in `t`, index on `k`):

```sql
SELECT max(k) FROM t;
SELECT sum(score) FROM t WHERE k IN (3,77,119);
SELECT name FROM t WHERE id=3 OR id=77 OR id=119 ORDER BY id;
```
