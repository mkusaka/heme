# Status

`-` not started / `~` partial / `x` done. Record the evidence for done (commands and results) in `docs/tools/<binary>.md`.
A finished implementation alone does not make Parity or Conformance `x`.

| Heme | Blood | Analysis | Implementation | Parity | Conformance | Benchmark | Release |
|---|---|---|---|---|---|---|---|
| hgrep | bgrep | x | x | x | ~ | ~ | - |
| hfd | bfd | x | x | x | ~ | ~ | - |
| hdu | bdu | x | x | x | ~ | ~ | - |
| hjq | bjq | x | x | x | ~ | ~ | - |
| hawk | bawk | x | x | x | ~ | ~ | - |
| hcsv | bcsv | x | x | x | ~ | ~ | - |
| hdiff | bdiff | x | x | x | ~ | ~ | - |
| hsort | bsort | x | x | x | ~ | ~ | - |
| htoml | btoml | x | x | x | ~ | ~ | - |
| hpm | bpm | x | x | x | ~ | ~ | - |
| hbat | bbat | x | x | x | ~ | ~ | - |
| hfzf | bfzf | x | x | x | ~ | ~ | - |
| hhash | bhash | x | x | x | ~ | ~ | - |
| hloc | blood-loc | x | x | x | ~ | ~ | - |
| hsd | blood-sd | x | x | x | ~ | ~ | - |
| hmd | bmd | x | x | x | ~ | ~ | - |
| hsed | bsed | x | x | x | ~ | ~ | - |
| hsqlite | bsqlite | x | ~ | ~ | ~ | ~ | - |
| hwc | bwc | x | x | x | ~ | ~ | - |
| hbench | bbench | x | x | x | ~ | ~ | - |

Every `~` and `-` is explained here:

- Conformance: every case matches Blood on macOS ARM64, apart from the known divergences in `conformance/cases/`. Linux has not been run yet.
- Benchmark: workloads exist, but they were only measured on a heavily loaded machine. No numbers are publishable yet.
- Release: the workflows exist but have never run, and nothing has been published.
- hsqlite: the command line is ported, but the SQL engine is the bundled C SQLite rather than a port of Blood's engine. See [hsqlite](tools/hsqlite.md).
