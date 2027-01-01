#!/usr/bin/env python3
"""Portable explicitly pinned actual R1 proof verifier. No compiler invoked.
Supply all old and new artifacts from trusted actual runs; a source-only review
never becomes a proof. No fixed workspace, archive or Library dependencies.
"""
import argparse,sys,math
from pathlib import Path
import baseline_core as b
import origin_gate as v
import actual_receipts as ahelp
from exact_facts_gate import exact_gate_type
import exact_facts_revalidation as exact_parent
need=b.need
OLD_ELF='3f7cf2b1a0c8630fd3c5eb25add9007863cd2643d5c2a5524fccb666f4967a86'
OLD_PATCH='a8933808797b019c8b988001a6d598cb07211971eafce7746b135bbdb40fcb8c'
FULL_WORKSPACE='913dcb55782987d8e1cbff91fbcaffc08ad74278b19132eeb3770b427a60128e'
TINY_WORKSPACE='9d11948b2fe5bda2fcacd13586df561d8c1dddb563105a7308006a40c5945df1'
def old_full_inputs(a,old):
    # These paths are explicit supplied prior actual artifacts, so old run
    # directories may have been archived/restored anywhere. Invocation paths
    # are checked against the old recorded cwd, not the new filesystem path.
    for k in ('prior_input','prior_input_sha','prior_command','prior_command_sha','prior_setup','prior_setup_sha','prior_result','prior_result_sha','prior_source'):need(getattr(a,k) is not None,'prior actual old run pin missing '+k)
    ip=b.decode(b.pinned(a.prior_input,a.prior_input_sha));cmd=b.decode(b.pinned(a.prior_command,a.prior_command_sha));setup=b.decode(b.pinned(a.prior_setup,a.prior_setup_sha));row=b.decode(b.pinned(a.prior_result,a.prior_result_sha))
    need(ip['compiler_pin']==b.COMPILER and ip['reader_sha256']==OLD_ELF and ip['adapter_sha256']==OLD_PATCH and ip['workspace_sha256']==FULL_WORKSPACE and ip['entry']==old['entry'] and ip['files']==[s['file'] for s in old['source_files']] and ip['target']=='full-entry' and ip['host_executed'] is False and ip['native_linked'] is False,'prior actual old producer/scope differs')
    need(ip['compiler_knobs']=={'BLOOD_JOBS':'4','BLOOD_THREADS':'4'} and ip['query_cache_policy']['explicit_mb'] is None and ip['query_cache_policy']['resolved_mb']==256 and ip['profile_helper_sha256'] is None,'prior old J4 unprofiled conditions differ')
    need(b.eq(setup['source_files'],ip['frozen_source_files']) and b.eq(setup['cache_before'],ip['frozen_cache_files']) and not setup['external_cache_before'] and setup['workspace_sha256']==FULL_WORKSPACE and b.eq(ahelp.files(a.prior_source),ip['frozen_source_files']) and b.workspace_digest(a.prior_source)==FULL_WORKSPACE,'prior actual full source/preimage differs')
    root=Path(cmd['cwd']);need(root.is_absolute() and root.name=='root' and root.parent.name=='cold','prior actual invocation path shape differs');origin=root.parent.parent
    env=ahelp.restricted(origin/'external');env['BLOOD_PKG_CACHE']=str(origin/'external/pkgs');env['BLOOD_JOBS']='4';env['BLOOD_THREADS']='4';env.pop('BLOOD_QUERY_CACHE_MB')
    want=['/usr/bin/prlimit','--as=4831838208','--',ip['reader_path'],str(root),str(root.parent/'db'),'--instances',ip['entry'],*ip['files']]
    need(b.eq(cmd,{'argv':want,'env':env,'target_only_profile_env':{},'cwd':str(root),'timeout_seconds':750,'ram_floor_mib':4096,'disk_floor_mib':5120}),'prior actual old argv/env/caps differ')
    need(type(row['exit_code']) is int and row['exit_code']==0 and row['guard'] is None and row['exit_signal'] is None and row['sigkill_escalated'] is False and row['stdout_sha256']==b.FULL_SHA and row['static_query_executed'] is True and row['host_executed'] is False and row['native_linked'] is False and row['proof']['complete_application_conversion_claim'] is False,'prior actual old run did not complete')
    need(set(row['immutable_inputs'])=={'source_exact','fixture_exact','fixture_cache_exact','provider_inputs_exact','reader_exact','patch_exact','git_exact','profile_helper_exact','guard_tools_exact','old_validators_exact','projection_manifest_exact'} and all(x is True for x in row['immutable_inputs'].values()),'prior actual old immutable input receipt differs')
    return ip

def fixture_actual(a):
    d=a.run_dir;need(d.is_absolute() and d.resolve(strict=True)==d and d.is_dir(),'noncanonical actual tiny output');need(a.fixture_source is not None and a.git_init_sha is not None,'explicit actual tiny source/Git pins required')
    ip=b.decode(b.pinned(d/'input.json',a.input_sha));cmd=b.decode(b.pinned(d/'command.json',a.command_sha));rr=b.decode(b.pinned(d/'result.json',a.result_sha));init=b.decode(b.pinned(d/'git-init.json',a.git_init_sha));root=d/'root';source=a.fixture_source
    need(ip['schema']=='tiny-origin-compiler-run-v1' and ip['source_root']==str(source) and ip['private_root']==str(root) and ip['compiler_pin']==b.COMPILER and ip['producer']=='candidate','tiny actual fixture metadata differs')
    need(ip['compiler_source']==str(a.compiler_source) and ip['compiler_manifest']==str(a.manifest) and ip['compiler_manifest_sha256']==a.manifest_sha and ip['patch']==str(a.patch) and ip['patch_sha256']==a.patch_sha and ip['exporter']==str(a.elf) and ip['exporter_sha256']==a.elf_sha,'tiny actual producer inputs differ')
    need(ip['fresh_db'] is True and ip['fresh_external_cache'] is True and ip['host_executed'] is False and ip['native_linked'] is False and b.eq(ip['source_files'],ahelp.files(source)) and b.eq(ip['source_files'],ahelp.files(root)) and b.workspace_digest(root)==ip['workspace_sha256'],'tiny actual source/preimage differs')
    if a.scope=='fixture':need(ip['workspace_sha256']==TINY_WORKSPACE and ip['entry']=='app.main' and ip['selected_argv']==['mixed.blood'],'exact old tiny source/entry drift')
    want=['/usr/bin/prlimit','--as=1717567488','--',str(a.elf),str(root),str(d/'db'),'--instances',ip['entry'],*ip['selected_argv']]
    need(b.eq(cmd,{'argv':want,'cwd':str(root),'env':ahelp.restricted(d),'timeout_seconds':180,'as_cap_bytes':1717567488,'memory_floor_mib':3840,'disk_floor_mib':4608}),'actual tiny command/env/caps differ')
    need(b.eq(init,{'argv':[str(ahelp.GIT),'init','--quiet','--template=',str(root)],'exit_code':0,'stdout_sha256':b.sha(b''),'stderr_sha256':b.sha(b'')}),'tiny actual Git receipt differs')
    need(type(rr['exit_code']) is int and rr['exit_code']==0 and rr['guard'] is None and rr['source_and_producer_unchanged'] is True and rr['compiler_invoked'] is True and rr['host_executed'] is False and rr['native_linked'] is False and rr['stdout_sha256']==a.raw_sha and b.sha_file(d/'stderr.log')==rr['stderr_sha256'],'tiny actual run refused')
    report=b.decode(b.pinned(d/'stdout.json',a.raw_sha));need(report['entry']==ip['entry'] and [r['file'] for r in report['source_files']]==ip['selected_argv'],'actual tiny raw scope differs')
    return root,report,{'input_sha256':a.input_sha,'command_sha256':a.command_sha,'result_sha256':a.result_sha,'stdout_sha256':a.raw_sha,'git_init_sha256':a.git_init_sha,'workspace_sha256':ip['workspace_sha256'],'compiler_invoked_by_gate':False,'actual_clean_static_compiler_exit':True,'elapsed_seconds_observed_only':rr['elapsed_seconds_observed']}

def main():
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--scope',choices=['source-only','full','fixture','mixed'],required=True)
    for n in ('compiler-source','old-compiler-source','validator-dir','manifest','patch','audit','out'):ap.add_argument('--'+n,type=Path,required=True)
    for n in ('manifest-sha','patch-sha'):ap.add_argument('--'+n,required=True)
    for n in ('prior-first-gate','build-dir','elf','run-dir','projection','prior-report','prior-source','prior-input','prior-command','prior-setup','prior-result','fixture-source','syntax-manifest'):ap.add_argument('--'+n,type=Path)
    for n in ('prior-first-gate-sha','elf-sha','build-command-sha','build-trace-sha','build-check-sha','build-hashes-sha','build-tools-sha','input-sha','command-sha','result-sha','raw-sha','git-init-sha','setup-sha','projection-sha','prior-report-sha','prior-input-sha','prior-command-sha','prior-setup-sha','prior-result-sha','syntax-manifest-sha'):ap.add_argument('--'+n)
    a=ap.parse_args();guard=b.guard(a.out.parent);source=ahelp.review_source(a.compiler_source,a.manifest,a.manifest_sha,a.patch,a.patch_sha,audit=a.audit,old_compiler_source=a.old_compiler_source,validator_dir=a.validator_dir)
    if a.scope=='source-only':print('source-only review',b.write(a.out,{'schema':'origin-proof-source-review-v1','source':source,'actual_compiler_run':False,'semantic_proof_accepted':False}));return
    for n in ('build_dir','elf','run_dir','elf_sha','build_command_sha','build_trace_sha','build_check_sha','build_hashes_sha','build_tools_sha','input_sha','command_sha','result_sha','raw_sha'):need(getattr(a,n) is not None,'actual build/run pin required '+n)
    build=ahelp.verify_build(a);old=None;syntax=None
    if a.scope in ('full','fixture'):
        expected=b.FULL_SHA if a.scope=='full' else b.TINY_SHA;need(a.prior_report is not None and a.prior_report_sha==expected and a.prior_source is not None,'exact explicitly supplied prior actual raw and source required')
        old=b.decode(b.pinned(a.prior_report,a.prior_report_sha));need(set(old)==b.REPORT_FIELDS,'prior old wire schema differs');b.old_check(old,b.selected_sources(old,a.prior_source));det=b.load_old_validator(a.validator_dir).verify(old,a.prior_source,a.old_compiler_source)
        need((det['checked_instances'],det['unavailable_instances'],det['captured_source_defs'])==((35,43,234) if a.scope=='full' else (1,1,8)),'prior actual accepted proof counts differ')
    if a.scope=='full':
        need(a.syntax_manifest is not None and a.syntax_manifest_sha is not None,'exact actual historical Surface reports required');syntax=b.decode(b.pinned(a.syntax_manifest,a.syntax_manifest_sha));root,report,actual=ahelp.full_actual(a,old_full_inputs(a,old))
    else:root,report,actual=fixture_actual(a)
    Exact=exact_gate_type(v.Gate,a.compiler_source)
    gate=Exact(a.validator_dir,a.old_compiler_source,syntax_manifest=syntax).verify(report,root,old=old,compiler_source_verified=True)
    need(b.sha_file(a.elf)==a.elf_sha and b.sha_file(a.patch)==a.patch_sha and b.sha_file(a.manifest)==a.manifest_sha,'candidate producer changed during proof')
    need(b.sha_file(a.run_dir/('cold/stdout.json' if a.scope=='full' else 'stdout.json'))==a.raw_sha,'actual raw changed during proof')
    out={'schema':'origin-proof-independent-actual-v1','scope':a.scope,'source':source,'build':build,'actual':actual,'data_gate':gate,'resource_before':guard,'resource_after':b.guard(a.out.parent),'host_executed':False,'native_linked':False,'complete_application_conversion_claim':False}
    if a.prior_first_gate is not None or a.prior_first_gate_sha is not None:
        need(a.scope=='full' and a.prior_first_gate is not None and a.prior_first_gate_sha is not None,'explicit prior first full receipt pins required')
        first=b.decode(b.pinned(a.prior_first_gate,a.prior_first_gate_sha))
        changes=[]
        for x,y in zip(first['data_gate']['rows'],gate['rows']):
            if x['independent_plain_proof'] is None and y['independent_plain_proof'] is not None:
                changes.append({'caller':y['caller'],'id_hi':y['id_hi'],'id_lo':y['id_lo'],'unit_id':y['unit_id'],'prior_independent_refusal':x['independent_plain_refusal'],'exact_field_receipt':y['independent_plain_proof']['graph']['exact_facts_pack_fields']})
        import exact_facts_offsets as offsets
        out['revalidation']={'schema':'exact-Facts-ownership-offset-revalidation-v1','prior_independent_gate_sha256':a.prior_first_gate_sha,'prior_counts':{'checked_instance':first['data_gate']['checked_instance_independent_count'],'checked_plain':first['data_gate']['checked_plain_independent_count']},'prior_refusal_preserved':True,'old_instance_gate_unchanged':True,'facts_source_evidence':Exact.exact_facts_source_evidence,'decoder_sha256':b.sha_file(Path(offsets.__file__)),'newly_accepted_rows':changes,'no_parent_or_proof_relabel':True,'compiler_invoked':False}
        exact_parent.validate(first,out,report,original_sha=a.prior_first_gate_sha,raw_sha=a.raw_sha,compiler_source=a.compiler_source)
    print('independent actual proof',b.write(a.out,out))
if __name__=='__main__':
    try:main()
    except (b.Refusal,ValueError,TypeError,KeyError,IndexError,AssertionError,OSError) as exc:print('REFUSED:',exc,file=sys.stderr);raise SystemExit(2)
