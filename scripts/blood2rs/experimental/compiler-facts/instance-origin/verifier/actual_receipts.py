#!/usr/bin/env python3
"""Explicitly supplied exact source/build inputs; no compiler invocation."""
from __future__ import annotations
import argparse,hashlib,json,math,os,re,stat,sys
from pathlib import Path
import baseline_core as b
import origin_gate as v
from origin_gate import *
need=b.need
GIT=Path("/usr/bin/git")
GIT_SHA="356db14e102d68a1a37d8a1ac577dfd678d45d46e92f468bef8b7154e7bfdc60"

def files(root):
    need=b.need;need(root.is_absolute() and root.resolve(strict=True)==root and root.is_dir(),'noncanonical fixture/source root')
    rows={}
    for directory,dirs,names in os.walk(root,followlinks=False):
        base=Path(directory)
        for d in list(dirs):
            need(not (base/d).is_symlink(),'linked source directory')
            if base==root and d=='.git':dirs.remove(d)
        for n in names:
            p=base/n;rows[p.relative_to(root).as_posix()]=b.sha_file(p)
    need(rows,'empty fixture/source inventory');return rows


def compiler_manifest(root,manifest,manifest_sha,patch,patchsha):
    need=b.need;m=b.decode(b.pinned(manifest,manifest_sha))
    need(m['compiler_sha']==b.COMPILER and m['patch_sha256']==patchsha and b.sha_file(patch)==patchsha,'reviewed compiler pin mismatch')
    need(type(m['files']) is dict and 3214<=len(m['files'])<=3300 and all(b.hash64(h) for h in m['files'].values()),'reviewed source manifest invalid')
    need(b.eq(files(root),m['files']),'exact candidate compiler source bytes changed')
    return m


def restricted(root):
    return {'PATH':'/usr/bin:/bin','LC_ALL':'C','HOME':str(root/'home'),'TMPDIR':str(root/'tmp'),'BLOOD_CACHE_DIR':str(root/'cache'),'BLOOD_PKG_CACHE':str(root/'pkg'),
            'BLOOD_OFFLINE':'1','BLOOD_STD_STORE':'0','BLOOD_TOOLCHAIN':'local','BLOOD_TOOLCHAIN_AUTO':'0','BLOOD_JOBS':'1','BLOOD_THREADS':'1','BLOOD_QUERY_CACHE_MB':'256',
            'GIT_CONFIG_NOSYSTEM':'1','GIT_CONFIG_GLOBAL':'/dev/null','GIT_NO_LAZY_FETCH':'1','GIT_ALLOW_PROTOCOL':'file','GIT_TERMINAL_PROMPT':'0'}


def review_source(root,manifest,manifest_sha,patch,patch_sha,*,audit,old_compiler_source,validator_dir):
    need(patch_sha==REVIEWED_PATCH and manifest_sha==REVIEWED_MANIFEST,'new compiler revision not reviewed by this gate')
    m=compiler_manifest(root,manifest,manifest_sha,patch,patch_sha)
    a=b.decode(b.pinned(audit,SCHEMA_AUDIT));need(a['accepted'] is True and a['scope'].startswith('actual pinned parser source-only'),'independent prior source parser audit absent')
    src={k:b.pinned(root/k,v).decode() for k,v in REVIEWED_SOURCE.items()}
    old=b.load_old_validator(validator_dir).place_validator.SOURCE_EVIDENCE
    for k,h in old.items():b.pinned(old_compiler_source/k,h)
    unchanged={k:v for k,v in old.items() if k not in (STAGE,REPORT)}
    for k,h in unchanged.items():b.pinned(root/k,h)
    ostage=b.pinned(old_compiler_source/STAGE,old[STAGE]).decode();oreport=b.pinned(old_compiler_source/REPORT,old[REPORT]).decode()
    body=declaration_fields(src[STAGE],'InstanceBody');oldbody=declaration_fields(ostage,'InstanceBody')
    appended=[('exporter_capture','Option<ExporterCaptureObservation>'),('exporter_plain_analysis','Option<ExporterInstanceProof>')]
    need(body==oldbody+appended,'actual old InstanceBody Pack prefix changed')
    need(declaration_fields(src[STAGE],'ExporterInstanceProof')==declaration_fields(ostage,'ExporterInstanceProof'),'old retained proof schema changed')
    need(declaration_fields(src[REPORT],'InstanceProofRow')==declaration_fields(oreport,'InstanceProofRow'),'old JSON proof schema changed')
    obsfields=declaration_fields(src[REPORT],'InstanceObservation');oldobs=declaration_fields(oreport,'InstanceObservation')
    need(obsfields[:len(oldobs)]==oldobs and {k for k,v in obsfields[len(oldobs):]}==ORIGIN_EXTRA,'old observation prefix / new field shape changed')
    need({k for k,v in declaration_fields(src[REPORT],'InstancePlainProofRow')}==PLAIN_FIELDS and {k for k,v in declaration_fields(src[REPORT],'InstanceLinkRow')}==LINK_FIELDS and {k for k,v in declaration_fields(src[REPORT],'InstanceOriginRow')}==ORIGIN_FIELDS and {k for k,v in declaration_fields(src[REPORT],'InstanceCaptureRow')}==CAP_FIELDS,'implemented source wire schema drift')
    need(function_text(src[STAGE],'exporter_instance_verify')==function_text(ostage,'exporter_instance_verify'),'old closed proof verification function changed')
    def old_snapshot(t):
        at=t.index('    let exporter_analysis: Option<ExporterInstanceProof>');end=t.index('    } else { .None }',at)+len('    } else { .None }');return t[at:end]
    need(old_snapshot(src[STAGE])==old_snapshot(ostage),'old closed capture snapshot expression changed')
    boundary=function_text(src[STAGE],'exporter_rev3_checked_boundary')
    for line in ('bind.Pack.pack(body.exporter_capture,mut suffix.items)','bind.Pack.pack(body.exporter_plain_analysis,mut suffix.items)','suffix.len()>=raw.len()','raw[n+i]!=suffix[i]','sha256(raw[0..n])','sha256(suffix.view_of())'):
        need(line in boundary,'old prefix not justified by exact appended suffix boundary '+line)
    prefix=src[STAGE];plain=function_text(prefix,'exporter_plain_verify');obs=function_text(src[REPORT],'instance_observe_body')
    for line in ('body.origin is .Plain','key.specialization is .Some','!p.request_key.is_plain()','c.source_id!=key.id','!p.facts.complete','p.cfg.uses.rows.len()!=p.facts.release.rows.len()','blood.link.inst_hash_canonical(p.request_key)!=expect','captured_plain_value','captured_plain_concrete'):
        need(line in plain,'reviewed separate Plain identity/proof guard missing '+line)
    for line in ('g.header.hash != cfg.header.hash','blood_core.packed(f.sig) != blood_core.packed(facts)','exporter_plain_slots(env, slot_lineages)'):
        need(line in prefix,'reviewed sealed Concrete Access proof guard missing '+line)
    for line in ('cap.access_checked_unit_sha256!=.Some(access_sha.clone())','sealed.lin!=blood.query.as_lineage(p.source_id)','blood_core.packed(g)!=blood_core.packed(p.cfg)','blood_core.packed(f)!=blood_core.packed(p.facts)','instance_plain_slots','"plain_checked"','"instance_solver"','"instance_env_mapped_access_slots"'):
        need(line in obs,'reviewed report Access/capture identity guard missing '+line)
    # Source-backed UnitCall Pack order and scalar encoding. Recompute exact
    # ready row vector SHA independently in Gate.calls_hash.
    need('pub struct UnitCall { pub id: blood.Hash, pub key: DevKey, pub target_mask: u8 = 255 }' in prefix,'UnitCall Pack fields differ')
    need('pub struct DevKey { id: blood_core.DefId, specialization: Option<blood_core.ContentDigest> = .None }' in src['compiler/query/session.blood'],'DevKey Pack fields differ')
    need('pub struct Hash { a: u64, b: u64, c: u64, d: u64 }' in src['compiler/ir/hash.blood'] and 'pub struct DefId { pub hi: u64, pub lo: u64 }' in src['pkg/core/identity.blood'] and 'pub struct ContentDigest { pub a: u64, pub b: u64, pub c: u64, pub d: u64 }' in src['pkg/core/identity.blood'],'UnitCall nested Pack fields differ')
    return {'reviewed_candidate_patch_sha256':patch_sha,'reviewed_source_manifest_sha256':manifest_sha,'exact_source_files':len(m['files']),'source_only_parser_schema_audit_sha256':SCHEMA_AUDIT,'old_instance_body_prefix_fields':len(oldbody),'appended_fields':[k for k,v in appended],'old_closed_verifier_text_unchanged':True,'unchanged_plan_pack_materializer_sources':unchanged,'reviewed_new_source_files':REVIEWED_SOURCE,'actual_legacy_pack_suffix_validation_reviewed':True,'not_a_compiler_runtime_test':True}


def verify_build(a):
    root=a.build_dir;need(root.is_absolute() and root.resolve(strict=True)==root and root.is_dir(),'noncanonical actual build root')
    need(a.elf==root/'blood-facts-origin-proof-o2' and b.sha_file(a.elf)==a.elf_sha and os.access(a.elf,os.X_OK),'actual candidate ELF differs')
    need(b.sha_file(root/'source-manifest.json')==a.manifest_sha and b.sha_file(root/'candidate-full.patch')==a.patch_sha,'build source manifest/patch differs')
    compiler_manifest(root/'src',root/'source-manifest.json',a.manifest_sha,root/'candidate-full.patch',a.patch_sha)
    for phase in ('load','check','build'):
        b.regular(root/(phase+'.exit'));b.regular(root/(phase+'.guard'))
        need((root/(phase+'.exit')).read_bytes()==b'0\n' and (root/(phase+'.guard')).read_bytes()==b'\n','actual compiler build phase not clean '+phase)
    command=b.pinned(root/'build.command',a.build_command_sha).decode();trace=b.pinned(root/'build.stderr',a.build_trace_sha).decode();check=b.decode(b.pinned(root/'check.log',a.build_check_sha));summary=b.pinned(root/'build-sha256.txt',a.build_hashes_sha).decode()
    tools=b.pinned(root/'tools.sha256',a.build_tools_sha).decode();tool_paths=[]
    for line in tools.splitlines():
        h,name=line.split('  ',1);need(b.sha_file(Path(name))==h,'actual candidate build tool changed');tool_paths.append((name,h))
    need([x[1] for x in tool_paths]==['988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10','0a3c55936ac43954fbe4914e6e73b577ca9e35e75d89ef13d3e28c187f41ca1a','3523f50f635d2a1ea47518a392451f2854b92823ceaf1345fb806099dd1a3b8a'],'actual pinned stock compiler build tool differs')
    import shlex
    argv=shlex.split(command);need(argv[0]==tool_paths[0][0] and argv[1:]==['build','--dev','--opt','2','--lto','off','--pgo','off','--offline','--db',str(root/'db'),'blood.drive.facts_main','-o',str(a.elf)],'actual candidate build argv differs')
    need(check['ok'] is True and check['stage']=='check' and check['diagnostics']==[],'actual candidate typed/Access check failed')
    tiles=[tuple(int(n) for n in row) for row in re.findall(r'libllvm trace: (\d+) tiles[^\n]*-O0 (\d+), -O1 (\d+), -O2 (\d+), -O3 (\d+), -Ocold (\d+)',trace)];need(tiles and sum(x[3] for x in tiles)>0,'actual candidate O2 compiler trace absent')
    need(summary.splitlines()==[a.elf_sha+'  '+str(a.elf),a.patch_sha+'  '+str(root/'candidate-full.patch')],'actual final build hash receipt differs')
    return {'candidate_exporter_sha256':a.elf_sha,'build_command_sha256':a.build_command_sha,'build_trace_sha256':a.build_trace_sha,'build_check_sha256':a.build_check_sha,'build_hashes_sha256':a.build_hashes_sha,'actual_build_exit_zero':True,'actual_check_diagnostics_zero':True,'actual_llvm_tiles':sum(x[0] for x in tiles),'actual_O2_tiles':sum(x[3] for x in tiles),'actual_build_toolchain_hashes_verified':True}


def file_diff(after,before):return {'added':sorted(set(after)-set(before)),'missing':sorted(set(before)-set(after)),'changed':sorted(k for k in set(after)&set(before) if after[k]!=before[k])}


def full_actual(a,prior):
    d=a.run_dir;need(d.is_absolute() and d.resolve(strict=True)==d and d.is_dir(),'noncanonical actual full run')
    need(a.setup_sha is not None and a.projection is not None and a.projection_sha is not None,'actual full setup/projection pins required')
    ip=b.decode(b.pinned(d/'input.json',a.input_sha));cold=d/'cold';setup=b.decode(b.pinned(cold/'phase-setup.json',a.setup_sha));cmd=b.decode(b.pinned(cold/'command.json',a.command_sha));rr=b.decode(b.pinned(cold/'result.json',a.result_sha));root=cold/'root'
    need(set(ip)==set(prior),'actual full input receipt shape differs from old exact portable run')
    for k in set(prior)-{'reader_path','reader_sha256','adapter_path','adapter_sha256','projection_manifest_sha256','cache_setup_seconds'}:need(b.eq(ip[k],prior[k]),'actual reviewed full scope/cache/knob differs '+k)
    need(ip['reader_path']==str(a.elf) and ip['reader_sha256']==a.elf_sha and ip['adapter_path']==str(a.patch) and ip['adapter_sha256']==a.patch_sha and ip['projection_manifest_sha256']==a.projection_sha,'actual full producer/projection differs')
    b.pinned(a.projection,a.projection_sha)
    need(ip['profile_helper_sha256'] is None and ip['compiler_knobs']=={'BLOOD_JOBS':'4','BLOOD_THREADS':'4'} and ip['query_cache_policy']['explicit_mb'] is None and ip['query_cache_policy']['resolved_mb']==256,'actual full unprofiled/fixed knobs differ')
    need(b.eq(setup['source_files'],ip['frozen_source_files']) and b.eq(setup['cache_before'],ip['frozen_cache_files']) and not setup['external_cache_before'] and setup['workspace_sha256']==ip['workspace_sha256'],'actual full fresh setup differs')
    env=restricted(d/'external');env['BLOOD_CACHE_DIR']=str(d/'external/cache');env['BLOOD_PKG_CACHE']=str(d/'external/pkgs');env['BLOOD_JOBS']='4';env['BLOOD_THREADS']='4';env.pop('BLOOD_QUERY_CACHE_MB');env['PATH']='/usr/bin:/bin'
    argv=['/usr/bin/prlimit','--as=4831838208','--',str(a.elf),str(root),str(cold/'db'),'--instances',ip['entry'],*ip['files']]
    need(b.eq(cmd,{'argv':argv,'env':env,'target_only_profile_env':{},'cwd':str(root),'timeout_seconds':750,'ram_floor_mib':4096,'disk_floor_mib':5120}),'actual full argv/env/caps differ')
    need(b.eq(files(root),ip['frozen_source_files']) and b.workspace_digest(root)==ip['workspace_sha256'],'actual full post source bytes differ')
    need(type(rr['exit_code']) is int and rr['exit_code']==0 and rr['guard'] is None and rr['exit_signal'] is None and rr['sigkill_escalated'] is False and rr['static_query_executed'] is True and rr['host_executed'] is False and rr['native_linked'] is False,'actual full query not clean')
    need(set(rr['immutable_inputs'])=={'source_exact','fixture_exact','fixture_cache_exact','provider_inputs_exact','reader_exact','patch_exact','git_exact','profile_helper_exact','guard_tools_exact','old_validators_exact','projection_manifest_exact'} and all(x is True for x in rr['immutable_inputs'].values()),'actual full immutable input receipt differs')
    for k,h in ip['guard_tool_sha256'].items():need(b.sha_file(Path(k))==h,'actual guard tool changed')
    need(b.sha_file(GIT)==ip['git_sha256'],'actual Git changed')
    cache_now=files(d/'external/pkgs');before=setup['cache_before'];diff=file_diff(cache_now,before)
    need(b.eq(diff,rr['run_cache_diff']) and not diff['missing'] and not diff['changed'],'actual full dependency cache drift')
    # Empty ancillary cache is permitted; do not require it to contain files.
    def optional_files(p):
        if any(x.is_file() for x in p.rglob('*')):return files(p)
        return {}
    need(b.eq(file_diff(optional_files(d/'external/cache'),setup['external_cache_before']),rr['external_cache_diff']),'actual full external cache receipt differs')
    need(rr['stdout_sha256']==a.raw_sha and b.sha_file(cold/'stderr.log')==rr['stderr_sha256'],'actual full raw/stderr digest differs')
    need(rr['proof']['complete_application_conversion_claim'] is False,'old oracle receipt claimed full conversion')
    report=b.decode(b.pinned(cold/'stdout.json',a.raw_sha));return root,report,{'input_sha256':a.input_sha,'command_sha256':a.command_sha,'setup_sha256':a.setup_sha,'result_sha256':a.result_sha,'stdout_sha256':a.raw_sha,'workspace_sha256':ip['workspace_sha256'],'actual_clean_static_compiler_exit':True,'original_old_validator_state_preserved':rr['proof'],'actual_static_wall_seconds':rr['wall_seconds'],'no_comparable_speed_claim_for_larger_report':True,'compiler_invoked_by_gate':False}

