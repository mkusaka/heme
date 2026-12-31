# Compiler semantic sidecar v2.1 (schema 2, revision 1)

This is the next opt-in pinned compiler reader. Existing v2 and its original
entrypoints remain separate. Build with the exact full compiler-v2.1.patch
against Blood c3b7430d145ebedb7248e0b92a86780d14c8c211, using the existing
build-reader-v2.sh in a **new** work directory. Use run-v2.1.py for its reports;
the wrapper requires schema_revision=1 and a real conditions list.

The native build completed successfully on 2026-12-31 16:28:57 UTC.
The check on the exact Spring test/production sources and the independent
source parser comparison passed. Details and hashes: reader-results-v2.1.txt.

## New semantic evidence: branch checking, not invented values

The previous v2 had actual checked graph and materialized expression-value
records but left 30 source condition locations without a materialized value
record. The compiler's actual refutable and short-circuit branch checker
can check a condition without constructing a value for the entire condition.
This patch records that successful checker result separately as
conditions[], using the **same** result choice as its own bool materialization
path (ref_condition_dead_first in compiler/check/pattern/refutable.blood).

Each row carries actual source file, caller, graph body, source expr_id,
UTF-8 byte start/end and body identity; phase="typed"; kind is and/or/is/
negated_is; continues_on_true records the checker's branch direction.
materialized is always false. No new graph op or fabricated Val ID
is introduced. The actual first operand value/body/type can be available;
it is explicitly not a value ID for the condition itself. result_ty
comes from the shared compiler bool materialization rule or the actual
dead first operand type; type_origin distinguishes these. status is
branch_checked or type_unavailable. Do not treat branch_checked as a
materialized expression_value, proof of reachability, or a safe Rust move.

Existing expressions[] and graph operation identities are unchanged,
including their no_graph_op/non_value statuses. A consumer may use
a branch record only when exact source bytes, workspace and compiler/
reader/patch identity match and the actual source expression/branch rule
is supported. It must refuse ambiguity and unavailable records.
Do not fill missing fields with an assumed bool from surrounding source.

## Native source projection

The actual pinned compiler Surface projection additionally exports:
- TailLoop -> loop with ordered inits [{name, optional type ID, value ID}]
  and body expression ID.
- Recur -> continue with ordered argument expression IDs.
- Assert -> assert with condition expression ID.
- Compiler canonical declared binding, source doc lines, and comprehension
  structure from actual parsed items; overflow_mode describes the written
  annotation/default in the syntax projection, not a solved operation's
  overflow behavior. The typed graph's traps is the authoritative op fact.

The same native Surface wire keeps version 1 with additive optional
fields. IDs and byte spans match the prior parser report. Do not invent
unsupported syntax. Test declaration lowering and whole application
conversion are separate tasks; absence of unsupported expression kinds
in two pure files is not proof of full application coverage.

## Reproduce

Prerequisites: exact pinned Blood and Switchblade v0.1.25 source (commit
2398cb866bc79787ecbebb255540b96c3591e1c4), official Blood 0.0.28 toolchain,
and a compatible native compiler/linker. No checkout is modified.
Use distinct output/cache directories for v2 and v2.1.

    ./build-reader-v2.sh BLOOD_SRC NEW_V21_BUILD ./compiler-v2.1.patch
    ./reproduce-v2.1.sh BLOOD_SRC SWITCHBLADE_SRC \
        NEW_V21_BUILD/blood-facts-v2 NEW_V21_EVIDENCE V2_BASELINE_EVIDENCE

The builder is generic; the basename in the new isolated build does not
determine schema identity. The wrapper checks the actual revision and
patch/executable hashes. V2_BASELINE_EVIDENCE must contain the verified
v2 spring-tests and spring-prod facts.json+syntax.json subdirectories
(e.g., the old reproduce-v2.sh evidence directory).

The condition gate requires all exact 30 original source condition
locations and all 66 previously unprojected expression IDs, verifies
every prior graph/ownership/reference row remains identical with
counter-based canonical comparison, and rejects old reports as a
candidate. All raw stdout/stderr/exit codes are retained. To validate
reuse across all five independent source reports, use verify-five-v2.1.py
with the prior real full-five target export manifest and the exact
staged workspace; it writes a native manifest and portable reports.json only when all six
previous semantic fields remain identical and all provenance hashes
are verified. Sources are staged by pinned git show; no handwritten
changes to Switchblade are used.

Underlying compiler MIT license: existing LICENSE-BLOOD.txt.

The actual five-source run additionally passed on motion.blood, motion_tokens.blood and motion_tests.blood: old six semantic fields unchanged and 39 total new branch receipts; 99 previously unsupported expression IDs are now projected. The trusted import contract is schema 1 with exact compiler, workspace, patch and exporter SHA256 and sorted relative file/fact/syntax names plus exact stored report SHA256. Never accept a bundle from a different source stage or compiler image.
