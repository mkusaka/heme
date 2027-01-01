#!/usr/bin/env python3
"""Read-only independent proof verifier for the pinned portable tiny R4 fixture.

External expected receipt hashes are trust inputs. No compiler, app, provider,
closure, host or FFI is executed here. A phase receipt is emitted only after
provenance validation of that actual phase and all required independent proof
data. Baseline inherits the exact canonical body proofs of a separately
independently accepted actual R3b provider report; it cannot create them from
transport shape or an unexecuted fixture. Historical data replay is deliberately
not an actual portable-run receipt and has a different output schema.
"""
from __future__ import annotations
from pathlib import Path
from types import SimpleNamespace
import argparse,hashlib,json,math,os,re,stat,subprocess,sys
sys.dont_write_bytecode=True
HERE=Path(__file__).resolve().parent
PIN='c3b7430d145ebedb7248e0b92a86780d14c8c211'
PATCH='75abd518bb1f54d343ee9c707a00a54f62b82a324dbc7c239346310ca5c668b2'
MANIFEST='c5cda0333054112ee11f4b35fdaccb683c9c69ec2f7738133ccd2d67425e314e'
RUNNER='10597538a6f4a623c8c5fad881372f3050d12aa0360b340a89e841715c1a25b1'
FIXTURE={'package.blood':'35ee785f95ad9e54f357079080c7207d0a24862049a7b0084c9a14220f112041',
         'provide.blood':'7164d0d56d8106dd1505b5a43f961eb5a66379516889d91c9f285c0363686066'}
DEPS={'verifier/baseline_core.py':'f772bcb35680393f7d33ea0bd680c8e4547e1d85e47d4803f60b7c936cfaaa16',
      'verifier/actual_receipts.py':'b412e972334ca695f558688751f2e9e1d8a050799c3cbd4f75b4eadf3821b94d',
      'verifier/exact_facts_offsets.py':'37f54a1e9f8b10e2b7bd0dd06c3652997ed0117dd54dbfd16bef5443048fc149',
      'verifier/origin_gate.py':'f3679914194fbb66bf4b6c39c8355076002bc1f9bcd6b132670f2c65ffb96aba',
      'special-origins/verifier/proof_pack.py':'ed09d896539f0d40673d123853f8d00b4c54b4eec9853518f39f87cfafecf508',
      'special-origins/verifier/r3b_wire.py':'77c70496e116d3ca84cad98356b15746d0f80eb920a15d50486ac797a0b66b74'}
TOOLS=('988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10',
       '0a3c55936ac43954fbe4914e6e73b577ca9e35e75d89ef13d3e28c187f41ca1a',
       '3523f50f635d2a1ea47518a392451f2854b92823ceaf1345fb806099dd1a3b8a')
BUILD_RECORDS={'load.command','load.exit','load.guard','load.log','check.command','check.exit','check.guard','check.log',
               'build.command','build.exit','build.guard','build.log','build-sha256.txt','tools.sha256','source-boundary.txt'}
CMD_KEYS={'schema','phase','argv','cwd','env','workspace_root','workspace_sha256','source_files','external_pkg_cache_before',
          'reader_sha256','adapter_patch_sha256','source_manifest_sha256','build_records','compiler_sha','reader_path','request_sha256',
          'fresh_db_absent','git_head','as_bytes','start_mem_floor_bytes','start_disk_floor_bytes','stop_mem_bytes','stop_disk_bytes',
          'wall_limit_s','start_mem_bytes','start_disk_bytes','bindings','host_executed','native_linked'}
RUN_KEYS={'schema','phase','command_sha256','actual_compiler_started','exit_code','guard','wall_s','raw_sha256','raw_bytes',
          'stderr_sha256','progress_sha256','source_unchanged','source_files_after','external_pkg_cache_unchanged',
          'external_pkg_cache_after','tool_pins_unchanged','reader_sha256','adapter_patch_sha256','source_manifest_sha256',
          'request_sha256','workspace_sha256','transport_accepted','transport_refusals','independent_semantic_gate_supplied',
          'prior_independent_gate_supplied','host_executed','native_linked','app_conversion_claim'}
def require(x,msg):
    if not x:raise ValueError(msg)
def plain_pin(path,d):
    require(path.is_absolute()and path.resolve(strict=True)==path and stat.S_ISREG(path.lstat().st_mode),'nonregular verifier dependency')
    with path.open('rb')as f:h=hashlib.file_digest(f,'sha256').hexdigest()
    require(h==d,'exact verifier dependency differs: '+path.name)
def bootstrap(origin_root):
    # All project module bytes are selected and pinned before executing a
    # module: a same-name file on PYTHONPATH cannot become a proof decoder.
    from types import ModuleType
    require(origin_root.is_absolute()and origin_root.resolve(strict=True)==origin_root,'canonical origin verifier directory')
    local={'focused_wire.py':'df5db6c5d3a56da6ee22cb7a163527ff426d89a800ee22d413008149573cb842',
           'focused_index_gate.py':'50b8f226678d335a5ac3a74ca8772081e9156ab3da369adb010b9d7075150a28',
           'focused_replay_gate_zero.py':'2a777749639efb4dd4c2d11898041f35fa5f43773025682ab4cf63d65f7aed39',
           'r4_source_review.py':'dce55b6aaec81afd726d4490f93c1f50364f526b54fa5274326c1efc18ab5cb9'}
    files={origin_root/n:h for n,h in DEPS.items()}|{HERE/n:h for n,h in local.items()}
    trusted={}
    for path,h in files.items():
        plain_pin(path,h);raw=path.read_bytes()
        require(hashlib.sha256(raw).hexdigest()==h,'pinned decoder bytes changed while reading')
        require(path.stem not in trusted,'ambiguous verified decoder basename');trusted[path.stem]=(path,raw)
    for name in ('baseline_core','origin_gate','actual_receipts','exact_facts_offsets','r3b_wire','proof_pack',
                 'focused_wire','focused_index_gate','focused_replay_gate_zero','r4_source_review'):
        require(name not in sys.modules,'unexpected preimported decoder module')
        path,raw=trusted[name];m=ModuleType(name);m.__file__=str(path);sys.modules[name]=m
        exec(compile(raw,str(path),'exec'),m.__dict__)
    global b,actual,o,i,replay,review
    import baseline_core as b
    import actual_receipts as actual
    import origin_gate as o
    import focused_index_gate as i
    import focused_replay_gate_zero as replay
    import r4_source_review as review
def pin(path,h):
    return b.pinned(path,h)
def js(path,h):return b.decode(pin(path,h))
def fixture(root):
    require(root.is_absolute()and root.resolve(strict=True)==root,'noncanonical fixture root')
    require(actual.files(root)==FIXTURE and b.workspace_digest(root)==b.cj(FIXTURE),'exact two-source fixture changed')
    return FIXTURE.copy()
def git_read(root,git,expected_head,*,no_remote=False):
    require(b.sha_file(git)==actual.GIT_SHA,'reviewed read-only Git changed')
    env={'PATH':'/usr/bin:/bin','LC_ALL':'C','HOME':'/nonexistent','GIT_CONFIG_NOSYSTEM':'1','GIT_CONFIG_GLOBAL':'/dev/null',
         'GIT_OPTIONAL_LOCKS':'0','GIT_NO_REPLACE_OBJECTS':'1','GIT_NO_LAZY_FETCH':'1','GIT_ALLOW_PROTOCOL':'file','GIT_TERMINAL_PROMPT':'0'}
    def r(*args):return subprocess.run([str(git),'-C',str(root),*args],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,check=True).stdout
    require(r('rev-parse','HEAD').decode().strip()==expected_head and not r('status','--porcelain=v1','--untracked-files=all'),'exact Git identity or source cleanliness differs')
    if no_remote:require(not r('remote'),'fixture unexpectedly names a remote')
def source_and_build(a):
    F=a.focused_root;D=a.build_dir
    require(F.is_absolute() and F.resolve(strict=True)==F,'canonical reviewed portable package directory')
    plain_pin(F/'run-focused-provider-portable.py',RUNNER)
    for f,h in FIXTURE.items():plain_pin(F/'fixture'/f,h)
    manifest=F/'r4b-admission-r4-full-source-manifest.json';patch=F/'compiler-v24-instance-r4b-admission-r4.patch'
    aa=SimpleNamespace(compiler_source=D/'src',manifest=manifest,manifest_sha=MANIFEST,patch=patch,patch_sha=PATCH,
                       build_dir=D,elf=D/'blood-facts-origin-proof-o2',elf_sha=a.reader_sha256,
                       source_evidence=HERE/'source-evidence-admission-r4.json',admission_review=HERE/'source-evidence-admission-r4-review.json',
                       build_command_sha=a.build_command_sha256,build_trace_sha=a.build_trace_sha256,build_check_sha=a.build_check_sha256,
                       build_hashes_sha=a.build_hashes_sha256,build_tools_sha=a.build_tools_sha256)
    source=review.reviewed_source(aa);ledger=review.verified_close_ledger_source(aa)
    build=actual.verify_build(aa)
    with aa.elf.open('rb')as f:require(b.sha_file(aa.elf)==aa.elf_sha and os.access(aa.elf,os.X_OK)and f.read(4)==b'\x7fELF','actual native reader ELF missing')
    git_read(a.blood_source,a.git,PIN)
    return source,ledger,build,aa
def canonical_run_input(cmd,run,phase,a,d,rawsha,csha,rsha,*,bindings,requestsha=None,witnesssha=None):
    require(set(cmd)==CMD_KEYS and set(run)==RUN_KEYS and type(cmd['schema'])is type(run['schema'])is int and cmd['schema']==run['schema']==1,'unknown complete actual portable receipt schema')
    root=d/'workspace';reader=a.build_dir/'blood-facts-origin-proof-o2'
    require(cmd['phase']==run['phase']==phase and cmd['compiler_sha']==PIN and cmd['reader_path']==str(reader) and
            cmd['reader_sha256']==run['reader_sha256']==a.reader_sha256 and cmd['adapter_patch_sha256']==run['adapter_patch_sha256']==PATCH and
            cmd['source_manifest_sha256']==run['source_manifest_sha256']==MANIFEST,'exact actual producer/phase mismatch')
    require(cmd['cwd']==cmd['workspace_root']==str(root) and cmd['workspace_sha256']==run['workspace_sha256']==b.cj(FIXTURE) and
            cmd['source_files']==run['source_files_after']==FIXTURE and cmd['external_pkg_cache_before']==run['external_pkg_cache_after']=={} and cmd['fresh_db_absent']is True,'exact immutable tiny fresh source/cache/DB preflight differs')
    require(cmd['bindings']==bindings and cmd['request_sha256']==run['request_sha256']==requestsha,'exact prior/request binding differs')
    argv=['/usr/bin/prlimit','--as=1073741824','--',str(reader),str(root),str(d/'db'),'--instances' if phase=='baseline' else '--instance-'+phase,'app.main']
    argv+=['provide.blood']if phase=='baseline' else [str(d/'request.json')]
    if phase=='replay':argv.append(str(d/'replay-witness.json'));require(witnesssha==bindings['replay_input_sha256'],'actual replay witness binding differs')
    env={'PATH':'/usr/bin:/bin','LC_ALL':'C','HOME':str(d/'home'),'XDG_CACHE_HOME':str(d/'cache'),'TMPDIR':str(d/'tmp'),
         'BLOOD_ROOT':str(a.blood_source),'BLOOD_OFFLINE':'1','BLOOD_STD_STORE':'0','BLOOD_TOOLCHAIN':'local','BLOOD_TOOLCHAIN_AUTO':'0',
         'BLOOD_JOBS':'1','BLOOD_THREADS':'1','BLOOD_QUERY_CACHE_MB':'128','BLOOD_CACHE_DIR':str(d/'cache'),
         'BLOOD_PKG_CACHE':str(d/'pkgs'),'BLOOD_OBJ_CACHE':str(d/'objs'),'GIT_CONFIG_NOSYSTEM':'1','GIT_CONFIG_GLOBAL':'/dev/null',
         'GIT_NO_REPLACE_OBJECTS':'1','GIT_OPTIONAL_LOCKS':'0','GIT_TERMINAL_PROMPT':'0','GIT_ALLOW_PROTOCOL':'file'}
    require(cmd['argv']==argv and cmd['env']==env,'actual isolated static command or exact environment differs')
    for k,v in {'as_bytes':1073741824,'start_mem_floor_bytes':int(6.5*2**30),'start_disk_floor_bytes':6*2**30,
                'stop_mem_bytes':int(5.5*2**30),'stop_disk_bytes':5*2**30,'wall_limit_s':90}.items():
        require(type(cmd[k])is int and cmd[k]==v,'actual predeclared resource guard differs: '+k)
    require(b.uint(cmd['start_mem_bytes'])and cmd['start_mem_bytes']>=cmd['start_mem_floor_bytes']and
            b.uint(cmd['start_disk_bytes'])and cmd['start_disk_bytes']>=cmd['start_disk_floor_bytes'],'actual resource preflight missing')
    require(run['actual_compiler_started']is True and type(run['exit_code'])is int and run['exit_code']==0 and run['guard']is None and
            type(run['wall_s'])in (int,float) and math.isfinite(run['wall_s'])and 0<run['wall_s']<=90 and
            run['command_sha256']==csha and run['raw_sha256']==rawsha and b.uint(run['raw_bytes'],i.MAX_STREAM+1)and run['raw_bytes']>0,'actual clean compiler exit/guard/raw receipt missing')
    require(run['transport_accepted']is True and run['transport_refusals']==[] and run['independent_semantic_gate_supplied']is False and
            run['prior_independent_gate_supplied']is(phase!='baseline') and
            run['source_unchanged']is run['external_pkg_cache_unchanged']is run['tool_pins_unchanged']is True and
            cmd['host_executed']is cmd['native_linked']is run['host_executed']is run['native_linked']is run['app_conversion_claim']is False,'actual phase not static clean transport or external proof confused with runner')
    require(set(cmd['build_records'])==BUILD_RECORDS and all(b.hash64(x)for x in cmd['build_records'].values()),'actual complete build records missing')
def actual_run(a,d,phase,csha,rsha,rawsha,*,bindings,requestsha=None,witnesssha=None):
    require(d.is_absolute()and d.resolve(strict=True)==d and d.is_dir(),'canonical actual portable phase path required')
    cmd=js(d/'command.json',csha);run=js(d/'run.json',rsha)
    canonical_run_input(cmd,run,phase,a,d,rawsha,csha,rsha,bindings=bindings,requestsha=requestsha,witnesssha=witnesssha)
    raw=d/'raw.jsonl';b.regular(raw);require(b.sha_file(raw)==rawsha and raw.stat().st_size==run['raw_bytes'],'actual raw stream hash/size differs')
    b.pinned(d/'stderr.log',run['stderr_sha256']);progress=b.pinned(d/'progress.jsonl',run['progress_sha256'])
    seen=-1.0;count=0
    for line in progress.splitlines():
        p=b.decode(line);require(set(p)=={'elapsed_s','mem_available_bytes','disk_free_bytes'} and
            type(p['elapsed_s'])in (int,float)and math.isfinite(p['elapsed_s'])and 0<=p['elapsed_s']<=run['wall_s'] and seen<=p['elapsed_s'] and
            b.uint(p['mem_available_bytes'])and p['mem_available_bytes']>=cmd['stop_mem_bytes'] and
            b.uint(p['disk_free_bytes'])and p['disk_free_bytes']>=cmd['stop_disk_bytes'],'actual progress contradicts guard')
        seen=p['elapsed_s'];count+=1
    require(count>0,'actual monitored compiler progress missing')
    root=d/'workspace';fixture(root);git_read(root,a.git,cmd['git_head'],no_remote=True)
    require((d/'pkgs').resolve(strict=True)==d/'pkgs'and (d/'pkgs').is_dir()and not list((d/'pkgs').iterdir()),'actual fixture package cache changed')
    for f,h in cmd['build_records'].items():pin(a.build_dir/f,h)
    require(cmd['build_records']['build.command']==a.build_command_sha256 and cmd['build_records']['check.log']==a.build_check_sha256 and
            cmd['build_records']['build-sha256.txt']==a.build_hashes_sha256 and cmd['build_records']['tools.sha256']==a.build_tools_sha256,'actual run/build record identity differs')
    if requestsha is not None:pin(d/'request.json',requestsha)
    if witnesssha is not None:pin(d/'replay-witness.json',witnesssha)
    return cmd,run,raw,{'phase':phase,'actual_command_sha256':csha,'actual_run_sha256':rsha,'actual_raw_sha256':rawsha,
                       'actual_raw_bytes':run['raw_bytes'],'actual_progress_samples':count,'actual_wall_seconds':run['wall_s'],
                       'exact_offline_fresh_DB_preflight':True,'actual_source_and_cache_immutable':True,'actual_tool_pins_verified':True,
                       'reader_sha256':a.reader_sha256,'runner_sha256':RUNNER,'runner_transport_is_not_independent_semantic_proof':True}
def prior_semantic(a,gate):
    root=a.semantic_prior_root;fixture(root)
    old=js(a.semantic_prior_report,a.semantic_prior_report_sha256)
    pr=js(a.semantic_prior_gate,a.semantic_prior_gate_sha256)
    read=lambda f:pin(root/b.u(f),FIXTURE[f])
    data=i.prior_report(a.semantic_prior_report,a.semantic_prior_report_sha256,pr,root,FIXTURE,read)
    require(len(data['links'])==len(data['proofs'])==2 and all(x['accepted']is True for x in data['proofs'].values()),'no independently accepted exact prior provider two-proof cone')
    require({r['status']for r in old['instances']}=={'checked_plain','checked_layer_op'},'prior actual root/provider classes differ')
    return old,pr,data
def tiny_exact(report,root,old,oldroot,prior,gate):
    require(set(report)==b.REPORT_FIELDS|{'link_products'}and report['schema']==1 and report['compiler_sha']==PIN and
            report['proof_scope']=='closed_instance_query' and report['entry']=='app.main' and report['target']=='x86_64-unknown-linux-gnu','unreviewed actual baseline report scope')
    need_fields=set(report)-{'link_products'}
    require(need_fields==set(old)-{'link_products'}and all(b.eq(report[k],old[k])for k in need_fields),'actual baseline source/body/identity canonical parity differs')
    require(report['source_files']==[{'file':'provide.blood','sha256':FIXTURE['provide.blood'],'bytes':172}],'actual tiny baseline exact original source selection differs')
    src=b.selected_sources(report,root);defs=b.source_defs(report)
    inv,links=gate.inventory(report,root)
    require(len(links)==len(report['instances'])==2 and inv['all_ready_calls_packed_sha_recomputed'] is True,'actual baseline complete Link/Calls inventory differs')
    result=[]
    for at,(z,p)in enumerate(zip(report['link_products'],prior['links'])):
        require(z['row_index']==p['row_index']==at and i.normalized_link(z,root,FIXTURE)==i.normalized_link(p,oldroot,FIXTURE)and
                z['calls_status']=='ready'and i.canon_call_rows(z['calls'])==z['calls_sha256'] and z['selected_source_def'] is True,'actual baseline full ordered Link changed')
    roots=[z for z in report['instances']if z['caller']=='app.main' and z['specialization'] is None]
    providers=[z for z in report['instances']if z['caller']=='app.One'and z['specialization']is not None]
    require(len(roots)==len(providers)==1,'actual root/provider exact identity differs')
    r,p=roots[0],providers[0];rk,pk=b.product(r),b.product(p)
    require(r['status']=='checked_plain'and p['status']=='checked_layer_op'and
            rk[:2]==(report['entry_hi'],report['entry_lo'])and set(links)=={rk,pk}and not links[pk]['calls']and
            len(links[rk]['calls'])==1 and b.product(links[rk]['calls'][0])==pk and links[rk]['calls'][0]['target_mask']==255,'actual root direct two-product closure differs')
    for z in report['instances']:
        k=b.check_identity(z,defs,src);q=prior['proofs'].get(k)
        require(q is not None and q['accepted']is True and q['canonical_row_sha256']==b.cj(z),'actual selected canonical prior proof differs')
        suffix=i.raw_suffix(z,gate);require(suffix is not None and suffix['exact_selected_suffix_reconstructed']is True,'actual prior retained selected suffix reconstruction failed')
        result.append({'product':list(k),'caller':z['caller'],'status':z['status'],'canonical_row_sha256':b.cj(z),
                       'checked_unit_sha256':z['checked_unit_sha256'],'independent_prior_accepted':True,'suffix':suffix})
    return {'all_actual_link_rows_verified':True,'all_calls_pack_sha_recomputed':True,'all_selected_storage_body_proofs_verified':True,
            'selected_proofs_inherited_only_by_exact_actual_R3b_canonical_parity':True,'actual_root_direct_call_cone_products':2,
            'actual_link_rows':2,'prior_exact_selected_proofs':result,'new_body_semantics_derived_from_transport':False,
            'all_base_checked_body_and_projection_digests_independently_reconstructed':False}
def checked_portable_baseline(g,raw,report,run,reader):
    require(g['schema']=='blood2rs-focused-provider-baseline-proof-v1'and g['accepted']is True and g['actual_compiler_exit']==0 and g['guard']is None and
            g['host_executed']is g['native_linked']is False and g['products']==2 and g['reader_sha256']==reader and
            g['adapter_patch_sha256']==PATCH and g['source_manifest_sha256']==MANIFEST and g['workspace_sha256']==b.cj(FIXTURE)and
            g['command_sha256']==run['actual_command_sha256'] and g['run_receipt_sha256']==run['actual_run_sha256'] and g['raw_sha256']==raw and
            g['actual_source_and_tool_pins_verified']is True,'missing exact independently accepted portable baseline receipt')
    for k in ('all_actual_link_rows_verified','all_calls_pack_sha_recomputed','all_selected_storage_body_proofs_verified',
              'selected_proofs_inherited_only_by_exact_actual_R3b_canonical_parity'):
        require(g[k]is True,'required independent baseline proof missing '+k)
    p={tuple(z['product']):z for z in g['prior_exact_selected_proofs']};rows={b.product(z):z for z in report['instances']}
    require(len(p)==len(rows)==len(g['prior_exact_selected_proofs'])==2 and set(p)==set(rows),'actual prior portable exact selected receipt count')
    for k,z in rows.items():
        q=p[k];require(q['independent_prior_accepted']is True and q['caller']==z['caller']and q['status']==z['status']and
                      q['canonical_row_sha256']==b.cj(z)and q['checked_unit_sha256']==z['checked_unit_sha256']and
                      q['suffix']['exact_selected_suffix_reconstructed']is True,'actual prior portable selected proof receipt differs')
    return {'entry':{'caller':report['entry'],'id_hi':report['entry_hi'],'id_lo':report['entry_lo']},'target':report['target'],'links':report['link_products'],
            'proofs':{k:{'canonical_row_sha256':v['canonical_row_sha256'],'accepted':True,'producer_status':v['status'],
                         'caller':v['caller'],'file':rows[k]['file'],'checked_unit_sha256':v['checked_unit_sha256']}for k,v in p.items()}}
def exact_request(a,phase,d,prior_gate,requestsha):
    path=d/'request.json';raw=pin(path,requestsha);q=b.decode(raw)
    require(raw==replay.canonical_wire(q),'noncanonical exact actual request bytes')
    sm=fixture(d/'workspace');read=lambda f:pin(d/'workspace'/b.u(f),sm[f])
    fs,ks=i.validate_request(q,d/'workspace',b.cj(sm),read,prior_gate)
    require(set(fs)=={'provide.blood'}and len(ks)==2 and q['entry']['caller']=='app.main'and q['target']=='x86_64-unknown-linux-gnu','outside exact portable tiny request scope')
    return q,fs,ks,read
def trusted_index_result(a,data,source,build,run):
    require(data['products']==2 and data['specialized']==1 and data['parent_rows']==1 and
            data['actual_prior_link_and_overlap']['independent_known_overlap']==2 and data['selected_exact_suffix_reconstructed']==2,'actual exact portable index did not preserve both independently accepted proofs')
    return {'schema':'blood2rs-focused-index-proof-v1','accepted':True,'actual_compiler_exit':0,'guard':None,'host_executed':False,'native_linked':False,
            'raw_stream_sha256':a.raw_sha256,'workspace_sha256':b.cj(FIXTURE),'reader_sha256':a.reader_sha256,'adapter_patch_sha256':PATCH,
            'source_manifest_sha256':MANIFEST,'run_receipt_sha256':a.run_sha256,'actual_source_and_tool_pins_verified':True,
            'source_review':source,'actual_build':build,'actual_run':run,'prior_independent_baseline_gate_sha256':a.prior_gate_sha256,
            'prior_actual_baseline_raw_sha256':a.prior_raw_sha256,**data}
def binding(a):
    return {'prior_command_sha256':a.prior_command_sha256,'prior_run_sha256':a.prior_run_sha256,
            'prior_raw_sha256':a.prior_raw_sha256,'prior_independent_gate_sha256':a.prior_gate_sha256}
def args_required(a,*keys):
    require(all(getattr(a,k,None)is not None for k in keys),'explicit required input/receipt pins absent')
def main(argv=None):
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('phase',choices=('review-only','baseline','index','replay','historical-data'))
    for k in ('origin-root','focused-root','build-dir','blood-source','validator-dir','old-compiler-source','git','out'):
        p.add_argument('--'+k,type=Path,required=True)
    for k in ('reader-sha256','build-command-sha256','build-trace-sha256','build-check-sha256','build-hashes-sha256','build-tools-sha256'):
        p.add_argument('--'+k,required=True)
    for k in ('run-dir','prior-dir','prior-gate','semantic-prior-report','semantic-prior-gate','semantic-prior-root','historical-replay-dir','historical-index-gate','historical-replay-gate'):
        p.add_argument('--'+k,type=Path)
    for k in ('command-sha256','run-sha256','raw-sha256','request-sha256','witness-sha256','prior-command-sha256','prior-run-sha256',
              'prior-raw-sha256','prior-gate-sha256','prior-request-sha256','semantic-prior-report-sha256','semantic-prior-gate-sha256',
              'historical-index-gate-sha256','historical-replay-gate-sha256','historical-replay-raw-sha256','historical-replay-request-sha256','historical-replay-witness-sha256'):
        p.add_argument('--'+k)
    a=p.parse_args(argv);bootstrap(a.origin_root)
    source,ledger,build,_=source_and_build(a);gate=o.Gate(a.validator_dir,a.old_compiler_source)
    for n,h in gate.g.SOURCE_EVIDENCE.items():pin(a.old_compiler_source/b.u(n),h)
    if a.phase=='review-only':
        out={'schema':'focused-portable-source-and-actual-build-review-v1','reviewed_source':source,'ledger':ledger,'verified_actual_build':build,
             'accepted_actual_portable_phase':False,'compiler_invoked':False}
    elif a.phase=='baseline':
        args_required(a,'run_dir','command_sha256','run_sha256','raw_sha256','semantic_prior_report','semantic_prior_root','semantic_prior_gate','semantic_prior_report_sha256','semantic_prior_gate_sha256')
        c,rr,raw,run=actual_run(a,a.run_dir,'baseline',a.command_sha256,a.run_sha256,a.raw_sha256,bindings={})
        old,pr,prior=prior_semantic(a,gate);rep=js(raw,a.raw_sha256)
        data=tiny_exact(rep,a.run_dir/'workspace',old,a.semantic_prior_root,prior,gate)
        out={'schema':'blood2rs-focused-provider-baseline-proof-v1','accepted':True,'actual_compiler_exit':0,'guard':None,'host_executed':False,'native_linked':False,
             'raw_sha256':a.raw_sha256,'workspace_sha256':b.cj(FIXTURE),'command_sha256':a.command_sha256,'run_receipt_sha256':a.run_sha256,
             'reader_sha256':a.reader_sha256,'adapter_patch_sha256':PATCH,'source_manifest_sha256':MANIFEST,'products':2,
             'actual_source_and_tool_pins_verified':True,'source_review':source,'actual_build':build,'actual_run':run,
             'prior_independently_accepted_actual_R3b_report_sha256':a.semantic_prior_report_sha256,
             'prior_independently_accepted_actual_R3b_gate_sha256':a.semantic_prior_gate_sha256,**data}
    elif a.phase=='index':
        args_required(a,'run_dir','command_sha256','run_sha256','raw_sha256','request_sha256','prior_dir','prior_gate',
                      'prior_gate_sha256','prior_command_sha256','prior_run_sha256','prior_raw_sha256')
        _,_,oldraw,oldrun=actual_run(a,a.prior_dir,'baseline',a.prior_command_sha256,a.prior_run_sha256,a.prior_raw_sha256,bindings={})
        old=js(oldraw,a.prior_raw_sha256);pg=js(a.prior_gate,a.prior_gate_sha256)
        prior=checked_portable_baseline(pg,a.prior_raw_sha256,old,oldrun,a.reader_sha256)
        _,_,raw,run=actual_run(a,a.run_dir,'index',a.command_sha256,a.run_sha256,a.raw_sha256,bindings=binding(a),requestsha=a.request_sha256)
        q,fs,ks,rd=exact_request(a,'index',a.run_dir,a.prior_gate_sha256,a.request_sha256)
        require(set(ks)=={i.identity(x)for x in old['instances']},'portable tiny index exact baseline capture changed')
        data=i.stream_index(raw,a.raw_sha256,q,a.request_sha256,fs,ks,prior,a.prior_dir/'workspace',a.run_dir/'workspace',FIXTURE,gate,floor=5*2**30)
        out=trusted_index_result(a,data,source,build,run)
    elif a.phase=='replay':
        args_required(a,'run_dir','command_sha256','run_sha256','raw_sha256','request_sha256','witness_sha256','prior_dir','prior_gate',
                      'prior_gate_sha256','prior_command_sha256','prior_run_sha256','prior_raw_sha256','prior_request_sha256')
        pg=js(a.prior_gate,a.prior_gate_sha256);replay.trusted_index(pg,a.prior_raw_sha256)
        require(pg['reader_sha256']==a.reader_sha256 and pg['adapter_patch_sha256']==PATCH and pg['source_manifest_sha256']==MANIFEST and
                pg['run_receipt_sha256']==a.prior_run_sha256 and pg['actual_run']['actual_command_sha256']==a.prior_command_sha256 and
                pg['products']==2 and pg['actual_prior_link_and_overlap']['independent_known_overlap']==2,'prior portable independent exact index receipt differs')
        pc=js(a.prior_dir/'command.json',a.prior_command_sha256)
        require(set(pc['bindings'])=={'prior_command_sha256','prior_run_sha256','prior_raw_sha256','prior_independent_gate_sha256'}and
                all(b.hash64(x)for x in pc['bindings'].values()) and pc['bindings']['prior_independent_gate_sha256']==pg['prior_independent_baseline_gate_sha256'] and
                pc['bindings']['prior_raw_sha256']==pg['prior_actual_baseline_raw_sha256'],'prior actual index baseline binding differs')
        _,_,oldraw,_=actual_run(a,a.prior_dir,'index',a.prior_command_sha256,a.prior_run_sha256,a.prior_raw_sha256,bindings=pc['bindings'],requestsha=a.prior_request_sha256)
        _,_,raw,run=actual_run(a,a.run_dir,'replay',a.command_sha256,a.run_sha256,a.raw_sha256,bindings=binding(a)|{'replay_input_sha256':a.witness_sha256},requestsha=a.request_sha256,witnesssha=a.witness_sha256)
        q,fs,ks,rd=exact_request(a,'replay',a.run_dir,a.prior_gate_sha256,a.request_sha256)
        old_req=js(a.prior_dir/'request.json',a.prior_request_sha256)
        require(b.eq(q,dict(old_req,baseline_link_receipt_sha256=a.prior_gate_sha256)),'same-capture exact prior indexed request changed')
        expected,ext=replay.extract(oldraw,a.prior_raw_sha256,q,pg,a.prior_gate_sha256,a.prior_dir/'workspace',FIXTURE,rd,floor=5*2**30)
        witness=pin(a.run_dir/'replay-witness.json',a.witness_sha256);require(witness==expected,'actual exact bounded witness independently differs')
        data=replay.data_replay(js(raw,a.raw_sha256),q,a.request_sha256,witness,a.witness_sha256,pg,a.prior_gate_sha256,a.prior_raw_sha256,gate,rd,
                                zero_close_source_verified=ledger['zero_pair_admitted_only_as_observed_host_close_counter'])
        require(data['same_capture']is True and data['actual_focused_products']==data['actual_raw_equal_checked_rows']==data['actual_raw_equal_body_rows']==data['actual_raw_equal_projection_rows']==data['independently_proven_prior_payloads_preserved']==2,'portable tiny same-capture exact raw/prior proof parity failed')
        out={'schema':'blood2rs-focused-replay-proof-v1','accepted':True,'actual_compiler_exit':0,'guard':None,'host_executed':False,'native_linked':False,
             'raw_sha256':a.raw_sha256,'workspace_sha256':b.cj(FIXTURE),'reader_sha256':a.reader_sha256,'adapter_patch_sha256':PATCH,'source_manifest_sha256':MANIFEST,
             'run_receipt_sha256':a.run_sha256,'actual_source_and_tool_pins_verified':True,'source_review':source,'actual_build':build,'actual_run':run,
             'prior_independent_index_gate_sha256':a.prior_gate_sha256,'actual_replay_witness_sha256':a.witness_sha256,'independent_witness_exact':True,
             'bounded_witness_extraction':ext,'actual_close_ledger_source_review':ledger,**data}
    else:
        # Pure replay of already accepted historical raw bytes. The historical
        # runner was not the portable wrapper; no actual-portable receipt is
        # created, no synthetic phase receipts may unlock a future query.
        args_required(a,'run_dir','raw_sha256','request_sha256','semantic_prior_report','semantic_prior_root','semantic_prior_gate','semantic_prior_report_sha256','semantic_prior_gate_sha256',
                      'historical_index_gate','historical_index_gate_sha256','historical_replay_dir','historical_replay_gate','historical_replay_gate_sha256',
                      'historical_replay_raw_sha256','historical_replay_request_sha256','historical_replay_witness_sha256')
        old,pr,prior=prior_semantic(a,gate);ig=js(a.historical_index_gate,a.historical_index_gate_sha256);rg=js(a.historical_replay_gate,a.historical_replay_gate_sha256)
        replay.trusted_index(ig,a.raw_sha256)
        require(ig['reader_sha256']==rg['reader_sha256']==a.reader_sha256 and ig['adapter_patch_sha256']==rg['adapter_patch_sha256']==PATCH and
                ig['source_manifest_sha256']==rg['source_manifest_sha256']==MANIFEST and rg['schema']=='blood2rs-focused-replay-proof-v1' and rg['accepted']is True and
                rg['raw_sha256']==a.historical_replay_raw_sha256 and rg['prior_independent_index_gate_sha256']==a.historical_index_gate_sha256 and
                ig['prior_independent_R3b_gate_sha256']==a.semantic_prior_gate_sha256 and ig['prior_actual_R3b_raw_sha256']==a.semantic_prior_report_sha256,
                'historical actual accepted raw/gate ancestry differs')
        q,fs,ks,rd=exact_request(a,'index',a.run_dir,a.semantic_prior_gate_sha256,a.request_sha256)
        iout=i.stream_index(a.run_dir/'raw.jsonl',a.raw_sha256,q,a.request_sha256,fs,ks,prior,a.semantic_prior_root,a.run_dir/'workspace',FIXTURE,gate,floor=5*2**30)
        require(all(b.eq(v,ig[k])for k,v in iout.items()),'portable data gate differs from prior accepted historical index results')
        rr,fs,ks,rd=exact_request(a,'replay',a.historical_replay_dir,a.historical_index_gate_sha256,a.historical_replay_request_sha256)
        require(b.eq(rr,dict(q,baseline_link_receipt_sha256=a.historical_index_gate_sha256)),'historical exact indexed capture differs')
        witness=pin(a.historical_replay_dir/'replay-witness.json',a.historical_replay_witness_sha256)
        ext,extr=replay.extract(a.run_dir/'raw.jsonl',a.raw_sha256,rr,ig,a.historical_index_gate_sha256,a.run_dir/'workspace',FIXTURE,rd,floor=5*2**30)
        require(witness==ext,'historical witness exact extraction differs')
        dout=replay.data_replay(js(a.historical_replay_dir/'raw.jsonl',a.historical_replay_raw_sha256),rr,a.historical_replay_request_sha256,witness,
                                 a.historical_replay_witness_sha256,ig,a.historical_index_gate_sha256,a.raw_sha256,gate,rd,
                                 zero_close_source_verified=ledger['zero_pair_admitted_only_as_observed_host_close_counter'])
        require(all(b.eq(v,rg[k])for k,v in dout.items()),'portable data gate differs from prior accepted historical replay results')
        out={'schema':'focused-portable-historical-data-reverification-v1','actual_prior_independent_receipts_pinned':True,
             'semantic_prior_raw_sha256':a.semantic_prior_report_sha256,'semantic_prior_gate_sha256':a.semantic_prior_gate_sha256,
             'historical_index_raw_sha256':a.raw_sha256,'historical_index_gate_sha256':a.historical_index_gate_sha256,
             'historical_replay_raw_sha256':a.historical_replay_raw_sha256,'historical_replay_gate_sha256':a.historical_replay_gate_sha256,
             'historical_data_receipts_exact':True,'independently_redecoded_index':iout,'independently_redecoded_replay':dout,
             'bounded_witness_exact':extr,'actual_portable_runner_or_new_compiler_execution_verified':False,'new_trusted_actual_phase_receipt_issued':False,
             'compiler_invoked':False,'host_executed':False,'source_review':source,'ledger':ledger,'verified_actual_build':build}
    print('independent',a.phase,b.write(a.out,out))
if __name__=='__main__':
    try:main()
    except (ValueError,KeyError,TypeError,IndexError,AssertionError,OSError,subprocess.SubprocessError)as e:
        print('REFUSED:',e,file=sys.stderr);raise SystemExit(2)
