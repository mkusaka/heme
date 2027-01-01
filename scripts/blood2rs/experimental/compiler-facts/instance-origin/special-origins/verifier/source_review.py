"""Exact R1 -> R3b source review and wire-shape pins; no compiler execution."""
from pathlib import Path
import re
import baseline_core as b
import origin_gate as old
import actual_receipts as tiny
need=b.need
PATCH='9a2570bde73ab293277830556fc6fc72128b5374aff181e5de52da0ec1968d07'
MANIFEST='097edc46660b807b398cd1240d38b972e11c57d1216cdcf2dca83f95a52e0cb8'
STAGE='compiler/query/stage_inst.blood';REPORT='compiler/drive/instance_report.blood'
CHANGED={STAGE:'69148760d54ef54c12dc33a1c466af977db0b0f8c7e664802c863b8528a2f943',REPORT:'f668864ad899f0c41e14b4e40fab13a6d99e897019567a44cd05446d7c10b12a','compiler/query/stage_inst_tests.blood':'9464d9031807100087252a3ec08ab0a0288182e9b9c6e4be73106a997a07350a','compiler/query/close.blood':'ac85669e32584082952d2e5601d2801620d04bf68323e16e2bc409de4a10cb13'}
APPENDED=[('exporter_layer_gate','Option<str>'),('exporter_layer_route','Option<ExporterWrittenLayerRoute>'),('exporter_layer_analysis','Option<ExporterInstanceProof>'),('exporter_special_gate','Option<str>'),('exporter_special_route','Option<ExporterSpecialRoute>'),('exporter_special_proof','Option<ExporterSpecialProof>')]
WIRE_DEPS=(
 'compiler/cfg/cfg.blood','compiler/ir/facts.blood','compiler/ir/cfg_ids.blood','compiler/ir/hash.blood','compiler/ir/id.blood','compiler/ir/sig.blood','compiler/ir/ty.blood','compiler/ir/unit.blood','compiler/def.blood','compiler/bir/types.blood','compiler/ir/db.blood','compiler/ir/trust.blood','compiler/ingest/lineage.blood','compiler/ingest/identity.blood','compiler/ingest/slot_form.blood','compiler/ingest/slot_codec.blood','compiler/query/stage/body/wire.blood','compiler/query/session.blood','compiler/query/inst_shared.blood','compiler/query/close/test_schema.blood','compiler/query/schema.blood','compiler/query/ingest.blood','compiler/store_v2/model.blood','compiler/store_v2/wal.blood','compiler/codec/codec.blood','compiler/codec/group.blood','pkg/core/identity.blood','pkg/core/store.blood','std/bind/scalars.blood','std/bind/pack.blood','std/bind/pack_derive.blood','std/meta.blood','compiler/own/plan.blood','compiler/own/types/materialize.blood','compiler/drive/place_projection.blood')
R3B_EXTRA={'r1_checked_unit_sha256','r1_checked_unit_bytes','r1_checked_unit_appended_bytes','r1_checked_unit_appended_sha256','layer_reason','layer_proof','special_reason','derived_proof','lifted_proof'}
def fields(src,name):return old.declaration_fields(src,name)
def review(a):
    need(a.patch_sha==PATCH and a.manifest_sha==MANIFEST,'unreviewed R3b full patch/source manifest')
    oldm=tiny.compiler_manifest(a.r1_source,a.r1_manifest,old.REVIEWED_MANIFEST,a.r1_patch,old.REVIEWED_PATCH)
    newm=tiny.compiler_manifest(a.compiler_source,a.manifest,a.manifest_sha,a.patch,a.patch_sha)
    need(len(oldm['files'])==len(newm['files'])==3223 and set(oldm['files'])==set(newm['files']),'R3b source inventory differs')
    diff={k:newm['files'][k] for k in newm['files'] if oldm['files'][k]!=newm['files'][k]}
    need(b.eq(diff,CHANGED),'R3b changes outside reviewed four files')
    dep={k:newm['files'][k] for k in WIRE_DEPS};need(all(dep[k]==oldm['files'][k] for k in dep),'wire dependency changed')
    for k,h in dep.items():b.pinned(a.compiler_source/k,h)
    r1s=b.pinned(a.r1_source/STAGE,old.REVIEWED_SOURCE[STAGE]).decode();r1r=b.pinned(a.r1_source/REPORT,old.REVIEWED_SOURCE[REPORT]).decode()
    stage=b.pinned(a.compiler_source/STAGE,CHANGED[STAGE]).decode();report=b.pinned(a.compiler_source/REPORT,CHANGED[REPORT]).decode()
    need(fields(stage,'InstanceBody')==fields(r1s,'InstanceBody')+APPENDED,'R3b InstanceBody old12 field Pack prefix differs')
    for name in ('ExporterInstanceProof','ExporterCaptureObservation'):need(fields(stage,name)==fields(r1s,name),'old retained Pack schema changed '+name)
    for name in ('InstanceProofRow','InstancePlainProofRow','InstanceOriginRow','InstanceCaptureRow','InstanceLinkRow','InstanceReport','InstanceKeyRow','InstanceEnvRow','InstanceArgRow','InstanceOpRow','InstanceCallEdge'):
        need(fields(report,name)==fields(r1r,name),'old projected schema changed '+name)
    before=fields(r1r,'InstanceObservation');after=fields(report,'InstanceObservation')
    need(after[:len(before)]==before and {k for k,v in after[len(before):]}==R3B_EXTRA,'R3b observation field prefix differs')
    for fn in ('exporter_instance_verify','exporter_plain_verify','exporter_snapshot'):
        need(old.function_text(stage,fn)==old.function_text(r1s,fn),'old solver snapshot/verifier source changed '+fn)
    # The old ordinary checked serialization branch must not change.
    start='    if plain{\n        obs.plain_proof=.Some(InstancePlainProofRow{'
    need(start in r1r and start in report and r1r[r1r.index(start):r1r.index('\n}\n',r1r.index(start))]==report[report.index(start):report.index('\n}\n',report.index(start))],'old ordinary proof projection changed')
    base=['exporter_capture','exporter_plain_analysis']
    for fn,wanted in [('exporter_rev3_checked_boundary',base+[k for k,v in APPENDED]),('exporter_r1_checked_boundary',[k for k,v in APPENDED])]:
        body=old.function_text(stage,fn);actual=re.findall(r'bind\.Pack\.pack\(body\.([a-z_]+),mut suffix\.items\)',body)
        need(actual==wanted and all(s in body for s in ('suffix.len()>=raw.len()','raw[n+i]!=suffix[i]','sha256(raw[0..n])','sha256(suffix.view_of())')),'actual source-backed Pack suffix boundary differs '+fn)
    close1=b.pinned(a.r1_source/'compiler/query/close.blood',oldm['files']['compiler/query/close.blood']).decode();close3=b.pinned(a.compiler_source/'compiler/query/close.blood',newm['files']['compiler/query/close.blood']).decode()
    need(close1.replace('exporter_plain_analysis: _,','exporter_plain_analysis: _, '+', '.join(k+': _' for k,v in APPENDED)+',')==close3,'close consumer altered beyond appended unused fields')
    checks={
      'exporter_written_layer_route':('layer_access_owner_mismatch','layer_nonwritten_route','layer_partial_dense_ops','sha256(ops[op.to_u64()].view_of())'),
      'exporter_impl_route':('impl_access_owner_mismatch','impl_inherited_default_unprojected','impl_dense_out_of_range','sha256(ops[dense].view_of())'),
      'exporter_lifted_route':('lifted_callback_identity_mismatch','inst_memo_of(raw.view_of())!=md','sha256(raw.view_of())'),
      'exporter_special_verify':('body.exporter_analysis is .Some','body.exporter_plain_analysis is .Some','body.exporter_layer_analysis is .Some','!p.facts.complete','blood_core.packed(canonical)!=blood_core.packed(p.request_key)'),
      'exporter_lifted_parameter_matches':('raw.len()!=r.request_bytes','inst_memo_of(raw)!=memo','blood_core.packed(req.key)!=blood_core.packed(special.analysis.request_key)','sha256(cfg.view_of())'),
    }
    for name,parts in checks.items():
        text=old.function_text(stage,name)
        need(all(s in text for s in parts),'required reviewed source proof guards missing '+name)
    for name,parts in {
      'instance_observe_layer':('layer_proof_verify_failed','access_cfg_sha256','layer_source_member_unavailable','layer_written_op'),
      'instance_observe_derived':('derived_stub_identity_unavailable','derived_generated_primary_invalid','derived_route_replay_mismatch','generated_body_expr_id'),
      'instance_observe_lifted':('lifted_parent_request_mismatch','parent_body.unit.refs.any','parent_closure_cfg_sha256','parent_capture_modes'),
      'instance_special_graph':('generated_ctx.anchor=.None','generated_ctx.smap.locals=[]','phase','p.facts'),
    }.items():
        text=old.function_text(report,name)
        need(all(s in text for s in parts),'required source special projection guards missing '+name)
    schemas={name:fields(report,name) for name in ('InstanceLayerProofRow','InstanceDerivedProofRow','InstanceLiftedProofRow','InstanceSpecialGraph','InstanceEffectSummary','InstanceLayerLiteralReturn')}
    return {'actual_source_only_review':True,'compiler_runtime_executed':False,'semantic_proof_accepted':False,'old_r1_patch_sha256':old.REVIEWED_PATCH,'old_r1_manifest_sha256':old.REVIEWED_MANIFEST,'new_patch_sha256':a.patch_sha,'new_manifest_sha256':a.manifest_sha,'exact_source_files':3223,'changed_from_r1':diff,'wire_source_evidence':dep,'old12_InstanceBody_prefix_exact':True,'old_ordinary_proof_and_verifier_source_exact':True,'appended_order':APPENDED,'projected_special_schemas':schemas,'no_host_execution':True}
