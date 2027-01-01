# Experimental lexical local provider v4 source patch

This patch is **separate and opt-in**. It targets the exact recovered v26 native
source checkpoint `fd03956650f8f787d46beefeaf012ca0e6a50b114cb7c34c55c680f3f9cca0f5`
on Heme base `459c2bebdb0d40855aaae7d7b68ee36b74dbf796c454ae4256cc81ad6559b9c8`.
It is not a patch against arbitrary current Heme main. The compiler source pin
is Blood 0.0.28 commit `c3b7430d145ebedb7248e0b92a86780d14c8c211`.

From the root of an exact, disposable v26 source checkout, after verifying
all preimages in `local-provide-consumer-v4-postimages.json`:

```sh
git apply --check local-provide-consumer-typechecked-v4.patch
git apply local-provide-consumer-typechecked-v4.patch
```

Verify every postimage before building. The patch modifies only
`scripts/blood2rs/native/main.blood`, `emit.blood`, and adds
`local_provide.blood`, `local_provide_tests.blood`, `LOCAL_PROVIDE.md`.
All nine top-level Blood source files and the documentation are hash-pinned.
An independent disposable apply reproduced all ten exact postimages; all nine
Blood source files exactly match the actual stock compiler input. A separate
optional document-only appendix records measured native tests, with its own
explicit SHA in the manifest. It does not change the source patch or ELF.

## Measured boundary at this patch checkpoint

Actual official Blood stock semantic check: 446 definitions, exit 0, zero
diagnostics. Actual native executable built. Five targeted uncached
TargetPure replay tests passed 5/5. They embed only compiler receipts obtained
from the tiny synthetic, stateless, scalar provider fixture; no actual
Switchblade source/output or environment paths are embedded.

The opt-in executable reached the final checked-provider-body gate using the
older genuine R1 reports, refused exit 2 and wrote no Rust. This validates
source/normal caller and actual closed caller/Link proof intake without
pretending that a missing provider body is known. Actual new R3b body capture,
genuine emitted Rust, and authored paired tests require additional separate
execution evidence. No whole-application conversion or host capability,
effect, cleanup, bundle expansion, generic dispatch, or behavioral parity is
claimed.

Do not change the exact v4 source if later additive std fixtures expose
unrelated Link products; preserve any real refusal and introduce any
source-backed root-cone gate in a separately verified candidate. Existing
normal and abstract emitter routes do not gain concrete provider authority.

The package's optional `--local-provide-manifest MANIFEST CLOSED CLOSED_SHA NEW.rs ROOT [ROOT ...]`
entry requires actual checked compiler receipts, not guessed provider names
or a source-only report.
