# Next separate lexical provider test gate: pure nesting

Status: source-only prepared. There is no actual compiler report, emitted
Rust or paired result for this fixture yet. Keep the measured v4 and v5
source/executable/proof boundaries immutable.

## Authored fixture

The three original files under `nested-pure-fixture-prepared/original/`
declare two independent zero-argument scalar services (Count and Stable),
three stateless written layers, one nested lexical selection, and one
authored test. Exact source-manifest SHA-256:
`269b017d6dfc8cd356a9c769ff6e579f7a41b631a763c7e74dbd32d3b205f267`.
The original expected assertion value is 172717u64. This is a source
hypothesis, not a measured runtime result.

The expected source observations are six call occurrences:

1. Count.One before the inner scope.
2. Stable.Mark before the inner scope.
3. Count.Two inside the inner scope.
4. Stable.Mark inside the inner scope.
5. Count.One after the inner scope.
6. Stable.Mark after the inner scope.

The fixture spelling and arithmetic belong only to tests. A generic
translator may not select providers by these names or infer lexical
precedence from text. Original Switchblade AppLive/AppDemo/Devices
nested scopes are motivation, not part of this fixture, and their host,
state, cleanup and failure semantics remain unverified.

## Future measured sequence

1. In a separate fresh provider-only stage, obtain actual normal R3b facts,
   actual v26 Surface, and actual R3b closed `app.main` reports. Retain
   exact source bytes, raw/command/tool hashes and all failures.
2. The source-only `validate_nested_pure_provider_actual.py` helper
   (SHA-256 `8c0eea3ed8bb225015910ec7222b98c53c9351deb4c581d8f6f06e4af4cdfb23`)
   has candidate source-specific checks for the six actual call spans,
   exact typed/checked evidence path and DefId/signature binding,
   actual lexical scope ancestry, actual closed caller same-graph
   service slots, all three actual written layer bodies and literal
   witnesses, and actual Calls Pack identities. It has not been run
   against future data. Refuse and inspect any mismatch; never synthesize
   missing provider evidence.
3. Preserve the actual v5 refusal for multiple lexical scopes or
   providers. V5's local shape deliberately admits only one source
   layer/service/provider and one direct call, even though it safely
   distinguishes its two-product cone from a larger full Link inventory.
4. A candidate next consumer is separately gated on actual complete
   observations, not presumed valid from this fixture:
   - exact Surface nested item/body ranges and actual checked per-call
     compiler evidence resolved to the **specific** layer identity;
   - same-graph closed operations/slots and exact actual direct targets;
   - unique active full Link keys, ready Calls Pack hashes and actual
     selected-root closure (candidate root + three provider products,
     only if the actual target graph establishes that set);
   - complete stateless written layer proof, exact route/source body,
     zero declared needs/fails/ambient caps, no host/interrupt/effect or
     unsupported ownership, no derived/default/forward/inherited route;
   - one distinct receiver per actual service/provider selection; retain
     outer receiver instance when entering and leaving inner selection.
     The unrelated receiver stays the same identity. Do not add copy,
     move, borrowing, cleanup, or state behavior by speculation.
   - source scalar arithmetic uses existing checked Rust lowering only
     if actual type/operation and trap semantics agree. No hardcoded
     expected scalar in the root emitter.
5. After actual independent static gate acceptance, a fresh source
   candidate may generate lexical receiver/trait code. Old v5 remains a
   verified narrow reference. Test negatives: changed provider DefId/
   signature/call span, wrong active scope, forward/default/missing
   layer route, dropped/extra reachable product, changed receiver
   identity after scope exit, unresolved effects/ownership.
6. For authored paired verification, create an exact additive app+std
   stage with the unchanged three authored files and the same pinned681
   standard sources. Extract new actual data; no stale provider-only
   DefIds used. Preserve any full-inventory differences. Exact
   selection-only Blood list (no --engine), actual static test gate
   including implicit assertion runner service, separate native uncached
   Blood `Pure` or `TargetPure` execution, emitted authored Rust
   test list/run, both actual single tests, exact source and emitted
   bytes pre/post. No handwritten test substitution or host application.

This next milestone is useful for nested shadow/restore behavior, not
a general capability system proof. If the future root genuinely reaches
more products (operators, runtime helpers, effectful providers), report
the exact cone and keep refusal; don't silently omit or promote them.
