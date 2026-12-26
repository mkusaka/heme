# Status

`-` not started / `~` partial / `x` done. Record the evidence for done (commands and results) in `docs/tools/<binary>.md`.
A finished implementation alone does not make Parity or Conformance `x`.

| Heme | Blood | Analysis | Implementation | Parity | Conformance | Benchmark | Release |
|---|---|---|---|---|---|---|---|
| hgrep | bgrep | x | x | x | x | ~ | - |
| hfd | bfd | x | x | x | x | ~ | - |
| hdu | bdu | x | x | x | x | ~ | - |
| hjq | bjq | x | x | x | x | ~ | - |
| hawk | bawk | x | x | x | x | ~ | - |
| hcsv | bcsv | x | x | x | x | ~ | - |
| hdiff | bdiff | x | x | x | x | ~ | - |
| hsort | bsort | x | x | x | x | ~ | - |
| htoml | btoml | x | x | x | x | ~ | - |
| hpm | bpm | x | x | x | x | ~ | - |
| hbat | bbat | x | x | x | x | ~ | - |
| hfzf | bfzf | x | x | x | x | ~ | - |
| hhash | bhash | x | x | x | x | ~ | - |
| hloc | blood-loc | x | x | x | x | ~ | - |
| hsd | blood-sd | x | x | x | x | ~ | - |
| hmd | bmd | x | x | x | x | ~ | - |
| hsed | bsed | x | x | x | x | ~ | - |
| hsqlite | bsqlite | x | x | x | x | ~ | - |
| hwc | bwc | x | x | x | x | ~ | - |
| hbench | bbench | x | x | x | x | ~ | - |

Every `~` and `-` is explained here:

- Benchmark: every workload is compared with Blood, but so far only on a busy machine. No numbers are publishable yet.
- Release: the workflows exist but have never run, and nothing has been published.

How the code came from Blood:

- Converted mechanically from Blood's source: the regex engine, hgrep except for decompression, and the SQL engine of hsqlite.
- Written by hand after Blood's design: everything else. These tools are being converted as well. The tag `before-conversion` keeps the last hand-written versions, some of which are faster than Blood in places.

Conformance means that every case matches Blood on macOS ARM64, Linux x86-64, and Linux ARM64, apart from the known divergences in `conformance/cases/`. Each tool's page has a port map and a test map, which list what was ported, replaced, or left out and why.
