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

- Benchmark: instructions and memory of every workload are in the [README](../README.md#performance). Times are missing: they need an idle machine.
- 275 upstream tests of the standard library are missing for code that `heme-rt` holds; see [its test map](tools/heme-rt.md#test-map).
- Release: the workflows exist but have never run, and nothing has been published.

How the code came from Blood:

- Translated by `blood2rs`, without changes by hand: the regex engine `heme-regex` and hsed. They run on `heme-rt`, which holds the parts of Blood's standard library that they use, most of it translated as well.
- Converted mechanically from Blood's source and then corrected by hand: hgrep except for decompression, the SQL engine of hsqlite, and `heme-regex-v1`, the first port of the regex engine, which the other tools use until they are translated.
- Written by hand after Blood's design: everything else. These tools are being converted as well. The tag `before-conversion` keeps the last hand-written versions, some of which are faster than Blood in places.

Conformance means that every case matches Blood on macOS ARM64, Linux x86-64, and Linux ARM64, apart from the known divergences in `conformance/cases/`. Each tool's page has a port map and a test map, which list what was ported, replaced, or left out and why.
