# Experimental ValueBody checked-analysis capture (v2.3 verified)

**Verified official native self-build and actual Matcher/Spring raw comparison gates.**
Typed-only rows never count as ownership proof. This is a separate experimental
reader, not a replacement of the prior v2.2 delivery or a full-app conversion.

## Problem and source evidence

The selected original Matcher fixture's actual v2.2 report has
`switchblade.match_class_is_contiguous` as one typed declaration, 14 raw
typed expression records (including two scope_end rows), and zero
`checked_bodies`. The full Switchblade v0.1.25 source uses the private function
in `src/search/results_rank.blood:272`; absence from the selected closure does
not make it dead in the application.

The v2.2 reader already asks Check and Access for all declarations in each
selected source path via `lint_k2_products` and checks QuerySession cleanliness.
The likely missing path is `body_finish` when `plan_env.shells` is nonempty.
The pinned compiler has already run its ownership solver at that point.
It seals that result's ControlFlowLoan summary, but the packed ValueBody
contains the original instance-input CFG, **not** the actual checked CFG and
Facts. The existing exporter only projects Solved.Concrete.analysis.
The upstream `body_finish emits ValueBody when plan_env has erased shells`
test confirms the branch contract. The old native stdout could not establish the actual target's AccessUnit
discriminant; the new native reader later confirmed Value (see results below).

A plain Instance root is not an alternative source of the missing facts:
inst_access with ValueBody uses Fields and inst_solve, but the packed
InstanceBody contains Unit/refs/origin/nominals, not a full checked source
CFG with its Facts.

## Additive adapter change

This patch preserves the actual already-computed solver result in
ValueBody.analysis at its producer. It does not run a second solver, infer
ownership, replace its existing instance cfg, or alter the ControlFlowLoan
summary. `inst_access` ignores only this added isolated exporter field; the
explicit test constructor and byte-packing test cover the new layout.

The semantic reader projects the exact same-body checked CFG, slots and
complete Facts through the existing semantic_graph and facts_body functions.
Only when the actual AccessUnit is Value, lineage matches and Facts.complete
is true does it add the caller to the additive `value_checked_bodies` table.
The old legacy call and body tables remain unchanged. Typed-only, incomplete
or unavailable evidence stays so. The strict wrapper requires one
corresponding checked body, and one typed and one checked declaration,
per receipt. It rejects absent provenance rather than synthesizing it.
The output is additive schema 2/revision 1; consumers must use the distinct
adapter/reader digest and check the additional receipt if claiming ValueBody
analysis.

**Packing is incompatible with earlier private readers.** The new native CLI
refuses a pre-existing query DB path for facts batches/single-file reads.
The wrapper requires a new output directory and cache and uses separate
temporary DB; never share a runtime query DB/cache with v2.2 or stock Blood.
Build-side object reuse by the official bootstrap compiler is a distinct
cache, permitted only in a disposable source/cache copy.

## Reproduction after native self-build approval

Upstream pin Blood c3b7430d145ebedb7248e0b92a86780d14c8c211 (v0.0.28).
Full patch applies directly to the clean pinned source, incremental patch to
the exact v2.2 patched source. Use the existing isolated official
`build-reader-v2.sh BLOOD_ROOT NEW_WORK compiler-v2.3-value.patch`.
Never overwrite the old binaries or old validated evidence.

For the exact old staged Matcher workspace (SHA256
7dfc4faa52834eee2ddf01a08a91e616512e73a5895e80b3d1752b1043c56b17),
run:

```sh
python3 -B run-v2.3-value-batch.py --checkout MATCHER_PINNED_ROOT \\
  --reader NEW_READER --patch compiler-v2.3-value.patch --out NEW_OUT \\
  --file src/search/matcher.blood --file src/search/matcher_tests.blood \\
  --file src/search/search.blood
python3 -B verify-value-v2.3.py --old OLD_V22_BATCH_OUT --candidate NEW_OUT \\
  --source MATCHER_PINNED_ROOT --reader NEW_READER --patch compiler-v2.3-value.patch
```

The gate requires every old raw row unchanged, precise new rows only in
previously missing complete ValueBody checked bodies, and corresponding
new checked declarations/expressions. Full syntax JSON must remain equal.
Target helper must appear in the actual ValueBody receipt and have
actual checked expression rows. All output hashes and normalized reports
are verified. New native CLI should additionally be tested with the old
existing query DB path and must return 2/no stdout without opening it;
use an isolated disposable existing empty directory as the safer
regression fixture instead of operating the verified old DB.

The included unit tests replay the old actual Matcher raw JSONL and refuse
missing or contradictory receipts. They do not fabricate any new compiler
facts or assert that this draft captures the target. Run the patched
compiler's existing ValueBody packing test and the full actual gate after
official self-build. No whole-application conversion claim follows.


## Independent Spring/Motion regression gate

Use the same new reader on the exact previously verified five-file workspace
(3ed4e3912b2d8524093dae68b8f081746bf8707fa68db06f05c1fe45b82f903e).
Compare all old raw payload rows, allow only actual additional complete
ValueBody checked analysis, and require unchanged syntax using
`verify-value-v2.3.py --suite spring`. The old baseline manifests, complete JSONL streams (6 Matcher and 10 Spring
records), and workspace digests were validated before the new runs. Both
actual new runs and comparisons subsequently passed (results below).
The supplied local warm build script is specific to the shared disposable
worktree and must not run until resource and cache ownership are approved.

## Actual Access-unit diagnostics

The final prebuild revision additionally emits mandatory
`access_body_kinds`, an additive diagnostic table for each typed Check
body's actual Access query read. Rows bind file/caller/body to the raw
query-session-local definition ID (hi,lo), actual decoded AccessUnit kind,
identity-match flag, and full Facts.complete flag if available. An
unavailable read/decode is explicitly marked with null flags; it does not
prove a checked body. The strict wrapper requires the set of complete,
matched Value observations to equal the explicit ValueBody receipt set,
with one underlying definition per reported caller. Contradictory
observations for the same ID are rejected. This diagnostic table makes
the actual target branch observable even if the capture hypothesis fails.
The original old-to-new comparison permits only the two intentional new
root keys, checked rows explained by receipts, and no other raw change.

## Actual official compilation diagnostic and retry

The first warm self-build (17:55:51–17:56:36 UTC) was rejected by the
pinned compiler: the Value branch's pattern bound the already-proved
Facts through a view, and placing that view in a new Option would let
it escape the lender. The compiler suggested owning a clone. The
attempt2 source uses `.Some(facts.clone())` only for the exact Value
solver Facts being handed to the existing projector; no new facts are
computed. The actual original diagnostic is retained in
build-v2.3-value.attempt1.log. New full patch SHA256
ef00861d9ff04fbd8d1a5fa7756e533d910eeffb7882779f3766e93142288d4d.
Actual old compiler parser and both pinned apply-checks succeeded.
The second native build subsequently completed successfully, as verified
below. The original failure remains in the evidence.

## Actual Matcher result

Repaired v2.3 reader built natively from the official pinned compiler in
6m47s (17:57:47–18:04:34 UTC); executable SHA256
5f0cc937b4ee7c153498bec0b8671cbb5b9c5018b204c47df4828ff137fbd2da.
The official target.py --export-only --batch-reader flow exported the exact
previously verified three-file Matcher staged workspace in one invocation
(74.913s, exit0). matcher.blood/matcher_tests.blood are unchanged full
upstream files; search.blood is the automatically selected, same-length,
coordinate-preserving dependency slice from the unchanged upstream file.

The actual compiler AccessUnit for match_class_is_contiguous was Value
(query-local definition ID hi=7, lo=22, identity_match=true,
facts_complete=true). All prior 14 typed raw records remain; one checked
body, ten checked expression records, one checked declaration are added.
All prior raw semantic rows across all three files and complete syntax
JSON are preserved; only these new actual records and the two explicitly
additive provenance/diagnostic keys differ. Comparison gate exit0, SHA256
69a9b392fe5a96f295e1e3f7268bd4ee1f1480c312ad5458e8a4501895ecc2f0.
The actual native pre-existing empty DB refusal returns 2 with no stdout
and leaves the directory empty. The existing compiler test's expected
packing bytes were updated in source; that targeted upstream test itself
has not been separately run. This producer evidence is separate from the generated Rust acceptance tests.
The independent five-file Spring regression is documented below. No full
application conversion claim is made.


## Actual Spring/Motion non-regression

The official target.py batch export of all five unchanged upstream
Spring/Motion source files used the same staged workspace digest as v2.2
and completed in one invocation (120.492s, exit0). Every prior raw semantic
table row and complete raw syntax JSON is unchanged, including 11,065
expression records, 227 direct calls, 551 reference records and 39 branch
condition receipts. All seven prior tables have zero additions/removals.
The only new top-level fields are ValueBody receipts (empty) and Access
diagnostics (81 real observations: 74 concrete, 7 impl-ops).
Comparison gate exit0, SHA256
40fcf13818477334fa3b76760b4213e725e67e3caf826d606ab6b3470e03c97e.

The two complete actual comparison gates prove the targeted previously
missing ValueBody analysis was recovered without changing any existing
semantic reports in these eight selected source files. They do not prove
coverage of unknown ownership branches or all Switchblade files.
