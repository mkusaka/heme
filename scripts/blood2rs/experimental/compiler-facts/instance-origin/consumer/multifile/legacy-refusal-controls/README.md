# Historical native Blood2rs proof refusal tests

Recovered reproduction materials for the pre-performance v5-r2, v6 and
v7-r5b experiments. **Historical execution and new preparation are separate.**
The old results and exact bytes were recovered from the original retained
test data. New Python tests reconstruct mutation bytes; they are not a new
execution of the native Blood2rs converter. The normal CI configuration and
native Stage are not changed by this handoff.

## Start here: the original 16 v5-r2 cases

- [v5 recipe and exact old false-acceptance control](v5/README.md)
- [Shared pristine facts and Surface fixtures](fixtures/README.md)
- [Original source and CLI context preparation](common/README.md)

From this directory:

```sh
python3 -B v5/generate_v5_controls.py verify-data
python3 -B -m unittest discover -s v5 -p 'test_*.py'
```

Both commands must reconstruct the same 16 historical mutation SHA-256s.
The previously rejected v5 build accepted `wrong_access_complete`
(`facts_complete=false`) with exit 0 and generated Rust. The corrected v5-r2
build refused the identical bad facts with normal exit 1 and no Rust.
That pair is required for a meaningful native regression: accepting every
input or rejecting every input are both failures. Never loosen source,
compiler identity or report provenance to make a test pass.

The later v6 ten-case and v7-r5b eight-case suites use a full 15-file original
CLI context and/or independently authored fixture. Their later additions
will be separate from the original 16; do not confuse any with the newer
15-case streaming-import performance suite.

## Provenance and notices

Fixed source: Switchblade v0.1.25 commit
`2398cb866bc79787ecbebb255540b96c3591e1c4` and Blood 0.0.28 commit
`c3b7430d145ebedb7248e0b92a86780d14c8c211`.
Both pinned upstream LICENSE files are MIT (Copyright 2026 Anomaly); see
the unchanged [Switchblade license](../SWITCHBLADE-LICENSE) and the
[pinned Blood license](https://github.com/anomalyco/blood/blob/c3b7430d145ebedb7248e0b92a86780d14c8c211/LICENSE).
The compact shared fixtures are original compiler observations on those
public sources; the mutations are explicitly artificial proof data. Do not
use them as independent compiler evidence or run generated Rust as part of
the refusal check. No ELF, raw tool logs, credentials or private historical
absolute paths are included here.
