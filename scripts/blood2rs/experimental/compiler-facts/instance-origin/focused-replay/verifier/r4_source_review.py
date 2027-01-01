"""Exact R4 wire/admission and focused host-close ledger source review.
No source generation or compiler execution. These byte-pinned guards supplement
the independent data gate; an arbitrary version is never accepted by this module.
"""
import baseline_core as b
import actual_receipts as actual
need=b.need
REVIEWED_MANIFEST='c5cda0333054112ee11f4b35fdaccb683c9c69ec2f7738133ccd2d67425e314e'
REVIEWED_PATCH='75abd518bb1f54d343ee9c707a00a54f62b82a324dbc7c239346310ca5c668b2'
REVIEWED_EVIDENCE='8a1385a88acc1c2cf27e07243d53e1665fde506e174c4a4a49b0a588b713c09a'
REVIEWED_ADMISSION='0ccbccf8d130fcb729c4a159d587ebcbf6c946e225c13651c5bd439df1bbfa02'
def reviewed_source(a):
    need(a.manifest_sha==REVIEWED_MANIFEST and a.patch_sha==REVIEWED_PATCH,'actual candidate is not this exact independent wire source review')
    m=actual.compiler_manifest(a.compiler_source,a.manifest,a.manifest_sha,a.patch,a.patch_sha)
    ev=b.decode(b.pinned(a.source_evidence,REVIEWED_EVIDENCE));need(ev['schema']=='focused-r4b-wire-source-review-v1'and ev['compiler_sha']==b.COMPILER and ev['candidate_manifest_sha256']==a.manifest_sha and len(ev['reviewed_files'])==28,'exact independently reviewed wire source receipt differs')
    for f,h in ev['reviewed_files'].items():
        need(m['files'][f]==h,'actual compiler manifest wire source differs')
        b.pinned(a.compiler_source/b.u(f),h);b.pinned(a.build_dir/'src'/b.u(f),h)
    need(len(m['files'])==3224,'actual focused candidate source count differs')
    ar=b.decode(b.pinned(a.admission_review,REVIEWED_ADMISSION))
    need(ar['schema']=='focused-r4b-admission-r4-independent-source-review-v1'and ar['candidate_manifest_sha256']==a.manifest_sha and ar['candidate_patch_sha256']==a.patch_sha and ar['source_evidence_sha256']==REVIEWED_EVIDENCE and ar['exact_source_count']==len(m['files']) and ar['exact_same_admission_canonical_DefName_registry_and_catalog_join'] is True and ar['exact_live_evaluated_Form_content_hash_guard'] is True and ar['old_actual_index_and_products_refusals_retained'] is True,'exact independent admission identity correction source review differs')
    bridge=ar['source_pinned_admission_rules']|{f:h['new']for f,h in ar['exact_changed_files'].items()}
    for f,h in bridge.items():
        need(m['files'][f]==h,'actual admission source bridge pin changed')
        b.pinned(a.compiler_source/b.u(f),h);b.pinned(a.build_dir/'src'/b.u(f),h)
    # Explicit reviewed guards, in addition to the exact source-byte pin.
    s=b.pinned(a.compiler_source/'compiler/drive/instance_replay.blood',ev['reviewed_files']['compiler/drive/instance_replay.blood']).decode()
    checks=['blood_core.packed(link)!=raw_link','parents[at] is .None','instance_replay_read(mut read.cs,row.key.instance(),.CheckedUnit)',
            'exporter_base_checked_boundary','link.units[at].memo!=c.id','matched!=specialized','!read.cs.complete_selection()',
            'whole_link is .Some','base!=expected.base_checked_sha256','replay.same_capture&&(!checked_equal||!body_equal||!projection_equal)',
            'blood_core.packed(actual_roots)!=blood_core.packed(replay.roots)','exporter_projection_identity_same',
            'exporter_capture_defs:[],exporter_capture_products:[]']
    need(all(x in s for x in checks),'reviewed exact focused source guards changed')
    return {'compiler_pin':b.COMPILER,'source_manifest_sha256':a.manifest_sha,'adapter_patch_sha256':a.patch_sha,'exact_source_count':len(m['files']),'reviewed_wire_source_files':ev['reviewed_files'],'wire_source_review_sha256':REVIEWED_EVIDENCE,'admission_identity_source_review_sha256':REVIEWED_ADMISSION,'actual_raw_link_and_focused_guards_source_pinned':True,'compiler_executed_by_gate':False}
def verified_close_ledger_source(a):
    expected={'compiler/drive/instance_replay.blood': 'a473e42955a3d9a8179de14a53075741ca27f6e8b1dba18203de2078df5c3882', 'compiler/drive/session/prepare_readonly.blood': '615e83acf840a5d8713247b1b9532c937652a302f44a03f47b251ad2392c275d', 'compiler/query/session.blood': '886195cfc14b23c64decc8ecba2358c22da6bb6f1ca87a72a77d5f045ab450b8', 'compiler/query/session/close.blood': '5722ac8146f2d16936d87e23ce3103c1054677c458af2cdaff4a3c484ab93948', 'compiler/query/session/delta.blood': '996a85ffc47a525a6bed14e231e8fe0103a91d9686b0d39bfdfd933bac468f98', 'compiler/query/schema.blood': 'b6c94015a722c83c5a351db2f13ecdd4c77e6664856e11d17f2903a6e2543f36'}
    m=b.decode(b.pinned(a.manifest,a.manifest_sha))
    src={}
    for f,h in expected.items():
        need(m['files'][f]==h,'actual ledger evidence is not exact candidate source')
        src[f]=b.pinned(a.compiler_source/b.u(f),h).decode();b.pinned(a.build_dir/'src'/b.u(f),h)
    r=src['compiler/drive/instance_replay.blood'];p=src['compiler/drive/session/prepare_readonly.blood'];s=src['compiler/query/session.blood'];c=src['compiler/query/session/close.blood'];d=src['compiler/query/session/delta.blood'];w=src['compiler/query/schema.blood']
    focused=r[r.index('priv fn instance_focused_report('):]
    need('Host closure walks and their actual observations, including retries.'in w and 'close_passes: u64 = 0' in w and 'close_reads: u64 = 0'in w and 'WorkLedger { k2_pages_read: reads.pages, k2_bytes_read: reads.bytes, k2_delta_nodes_visited: reads.delta_nodes, ..w }'in w,'exact WorkLedger source counter definitions changed')
    need('let result = try conduct_close_full_predecoded_with_digests' in c and 'cache.stats.work.close_passes += 1' in c and 'cache.stats.work.close_reads += recorder.reads.len() + pre.reads' in c and 'cache.stats.work.close_passes += 1' in d,'actual host closure counter increments changed')
    need('pub fn QuerySession.ledger(cs: QuerySession) -> QueryStats' in s and 's.work = live.work.with_reads(cs.reader.owner.reads())' in s and 'if !(cs.reader.scope is .Roots) || cs.reader.wave.gap is .Some || cs.selected.is_empty() { return false }' in s and 'if !s.is_clean() || !pending_empty { fail QueryFault.Unsettled }'in s and 'if cursor_stamp != pin || cache_pin != pin { fail QueryFault.Source(.Superseded) }'in s,'actual live complete-selection fence/ledger source changed')
    need('request.scope=blood.query.QueryScope.Roots(replay.roots.clone())'in p and 'never a new whole-root Link query' in p and 'blood_core.packed(actual_roots)!=blood_core.packed(replay.roots)'in focused and 'if whole_link is .Some{return .None}'in focused and all(f'instance_replay_read(mut read.cs,{x}' in focused for x in ('product,.DevRow','key.instance(),.CheckedUnit','key.instance(),.Calls','key.instance(),.Body')) and focused.count('!read.cs.complete_selection()')==3 and 'close_passes:ledger.work.close_passes,close_reads:ledger.work.close_reads' in focused and 'replay.same_capture&&(!checked_equal||!body_equal||!projection_equal)' in focused and 'read.cs.closed(' not in focused and 'read.cs.selected_link(' not in focused,'actual exact focused selected-ready-facet path changed')
    need('(try cs.output_nocache(product,facet)).ok()??return .None' in r,'actual ready selected facet evidence absent')
    return {'source_pins':expected,'actual_work_ledger_is_host_full_close_observational_counter':True,'actual_focused_exact_root_scope_and_complete_selection_ready_facets_verified':True,'actual_full_link_ready_facet_refused_by_producer':True,'zero_pair_admitted_only_as_observed_host_close_counter':True,'zero_claims_no_historical_work':False,'mixed_zero_positive_pair_refused':True,'no_raw_counter_rewritten':True}

