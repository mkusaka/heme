# Experimental pure local-provider v5

Apply only to the exact recovered v26 emitter source represented by base
Heme `459c2bebdb0d40855aaae7d7b68ee36b74dbf796c454ae4256cc81ad6559b9c8`
and checkpoint `fd03956650f8f787d46beefeaf012ca0e6a50b114cb7c34c55c680f3f9cca0f5`.
Verify every preimage, run `git apply --check`, apply the **cumulative**
`local-provide-consumer-v5-cumulative-from-v26.patch`, and verify every
postimage in `local-provide-consumer-v5-postimages-and-actual.json`. The
incremental-from-v4 patch is a separate alternative against its exact v4
preimages, not an additional patch after the cumulative one.

Actual official stock check: 449 definitions, 0 diagnostics. Actual native
build and all 6 targeted replay/negative tests passed uncached. The older
missing-layer proof still refuses. The exact additive source scope (3
authored app files + 681 pinned std + manifest) contains 462 actual global
Link products, with two exact products in the independent root direct-call
cone. The other 460 are not claimed unused.

Frozen v4 refused the additive input. Separate v5 verified complete global
identity/ready Calls/active target binding without changing the exact
two-product root gate, generated the identical 384-byte provider-only Rust
prefix plus one authored test, and passed actual original Blood native 1/1
uncached and actual generated Rust 1/1. The original list operand mistake
(--engine with --list) was retained; the corrected selection-only list
reported exactly one DefId and blank tier; actual execution reported Pure.
The independent static source test audit retained implicit std.test.Asserts
runner authority, so no full runner effects assertion is made.

This remains a narrow explicit stateless parameterless scalar written layer
with no host/effects/cleanup/failure, not full application or generic lexical
provider support. Original source and generated Rust were unedited.
