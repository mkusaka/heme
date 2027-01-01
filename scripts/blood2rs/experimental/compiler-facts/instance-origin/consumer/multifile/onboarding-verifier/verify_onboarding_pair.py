#!/usr/bin/env python3
"""Read-only exact same-input original Blood / generated authored Rust receipt gate.
The static semantic receipt is a separate, independently accepted actual input.
No test/compiler/app execution. No handwritten Rust implementation or new
semantic claims; actual emitted assertion/default bindings are checked directly.
"""
from pathlib import Path
import argparse,collections,json,math,re,sys,os
import baseline_core as b
import prepare_onboarding_fixture as source
need=b.need
SEMANTIC='164e0f38f9b90f168b64cf16d4094498152c5c505faaa91519d6f6968bb584af'
PATCH='9a2570bde73ab293277830556fc6fc72128b5374aff181e5de52da0ec1968d07'
SYNTAX='bc3541f7aabf433be00bdba9afefcc778f67ce99bd2c376ae1fc4eb58b7e770b'
ORIGINAL_RUNNER='c8398637d1f1b390e76c697d7126d3bd4ff101f743103ad66ca2e775bd50d112'
EMITTER='bfba41cbdf30cc18cfeae955e66c464d96deb6dfbaf3dbf14fa41337f460dfd5'
EMITTER_SOURCE='13b7352991aad3f3f7ec9cd3fab01e7c0d956c1e8634c89035a48c12b5d197ae'
TOOLS={'blood':'988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10',
       'clang':'0a3c55936ac43954fbe4914e6e73b577ca9e35e75d89ef13d3e28c187f41ca1a',
       'mold':'1b32f316229b0dc8af1a46c2116370dfada02db6d6cfa34413e9e2200fbaa192',
       'llvm':'3523f50f635d2a1ea47518a392451f2854b92823ceaf1345fb806099dd1a3b8a',
       'rustc':'4b5fa0c9e8728ad557ac46724cfeee63b8e5849dd3c3e93f9f21ff32967730df','git':source.GIT,
       'semantic':SEMANTIC,'syntax':SYNTAX}
GUARDS={'as_mib':1638,'syntax_as_mib':384,'start_mem_bytes':int(6.5*2**30),'stop_mem_bytes':int(5.5*2**30),'start_disk_bytes':6*2**30,'stop_disk_bytes':5*2**30,'wall_s':180}
RUST_PHASES=('audit','generation','rust-compile','rust-list','rust-test')
def js(p,h):return b.decode(b.pinned(p,h))
def string(t):return json.dumps(t,ensure_ascii=False)
def expected_inputs(cases):
    d,p=source.ordered_cases(cases)
    return d,{'switchblade.origin CLI default initializes every field':(None,d)}|{'switchblade.origin CLI onboarding all fields page '+str(x['page']):(x['page'],x['expected_after'])for x in p}
def rs_type(x):
    t=x['type']
    if t=='str':return 'String'
    if t=='std.Vec<str>':return 'Vec<String>'
    if t.startswith('switchblade.'):return t.removeprefix('switchblade.')
    if t=='std.Option<u32>':return 'Option<u32>'
    if t=='std.Option<switchblade.CliProblem>':return 'Option<CliProblem>'
    need(t in ('bool','u64'),'unexpected source type in exact generated fixture')
    return t
def ctor_value(x):
    t=x['type'];k=x['default_kind'];v=x['value']
    if k=='const':need(x['exact_const']=='switchblade.CONFETTI_DEMO_SEED','unexpected checked const default');return 'CONFETTI_DEMO_SEED'
    if t=='bool':return str(v).lower()
    if t=='str':return string(v)+'.to_owned()'
    if t=='u64':return str(v)+'u64'
    if t=='std.Vec<str>':need(v==[],'nonempty Vec default unsupported');return 'Vec::new()'
    if t.startswith('std.Option<'):need(v=='None','unexpected optional default');return 'None'
    need(t.startswith('switchblade.')and k=='make_enum','unsupported nominal initializer')
    return t.removeprefix('switchblade.')+'::'+v
def assertion(f,x):
    t=x['type'];v=x['value']
    if t=='bool':expr='(((opts).'+f+') == ('+str(v).lower()+'))'
    elif t=='str':expr='((&*((opts).'+f+')) == (&*('+string(v)+')))'
    elif t=='u64':expr='(((opts).'+f+') == ('+str(v)+'u64))'
    elif t=='std.Vec<str>':need(v==[],'unsupported Vec expected');expr='(((((opts).'+f+').len() as u64)) == (0u64))'
    else:
        variant='None'if t.startswith('std.Option<')else t.removeprefix('switchblade.')+'::'+v
        need((t.startswith('std.Option<')and v=='None')or (t.startswith('switchblade.')and x['default_kind']=='make_enum'),'unsupported assertion nominal')
        expr='matches!((opts).'+f+', '+variant+')'
    return 'assert!('+expr+', "Blood assertion")'
def generated_exact(text,cases,static):
    defaults,wants=expected_inputs(cases);fields=list(defaults)
    need(text.startswith('// Blood-native blood2rs output; compiler-checked source, supported subset.\n#![forbid(unsafe_code)]\n')and 'b2r_cli_onboarding_receipt_anchor_'not in text,'unexpected generated source prologue or receipt anchors')
    pat=re.compile(r'#\[test\]\n#\[doc = ("(?:[^"\\]|\\.)*")\]\nfn (b2r_test_\d+)\(\) \{\n\{ let mut opts: CliOptions = CliOptions \{([^\n]*)\}; \{\n(.*?)\n\} \}\n\}',re.S)
    matches=list(pat.finditer(text));need(len(matches)==text.count('#[test]')==5 and text.count('"Blood assertion"')==265 and len({x.group(2)for x in matches})==5,'unexpected authored generated tests/assertions')
    result={}
    for m in matches:
        name=b.decode(m.group(1).encode());ident=m.group(2);need(name in wants and name not in result,'unexpected/duplicate actual generated test name')
        page,values=wants[name];initial=m.group(3)
        need(initial==', '.join(f+': '+ctor_value(defaults[f])for f in fields),'actual generated checked default constructor fields changed '+name)
        lines=m.group(4).splitlines()
        if page is not None:
            need(lines.pop(0)=='cli_open_onboarding(&mut (opts), '+str(page)+'u64);','actual generated root mut call differs '+name)
        need(len(lines)==53,'actual generated per-title assertion count differs')
        sr=static['actual_authored_tests'][name];wantrows=sr['actual_exact_field_assertions']
        need(len(wantrows)==53 and len(sr['actual_all_53_default_op_args'])==53 and [z['field']for z in sr['actual_all_53_default_op_args']]==fields,'actual static constructor/default proof field count differs')
        lh=[]
        for j,(f,line,r)in enumerate(zip(fields,lines,wantrows)):
            expected=assertion(f,values[f]);need(line==expected+(';'if j<52 else ''),'actual generated proof assertion field/value differs '+name+' '+f)
            row=r['expected_source_case'];need(row['expected_field']==f and row['expected']==values[f]and row['test']==name.removeprefix('switchblade.') and row['kind']=='assertion','actual compiler checked source case differs')
            lh.append(b.sha(line.encode()))
        need((sr['actual_mutable_root_call']is not None)==(page is not None),'actual checked root mut call scope differs')
        result[name]={'generated_Rust_test_name':ident,'per_field_assertions':53,'same_exact_expected_values_from_checked_source':True,
                      'generated_constructor_fields':53,'actual_Rust_assertion_text_hashes':lh}
    need(set(result)==set(wants),'actual generated authored title set differs')
    # Original struct field schema and actual independent emitted root only;
    # compare rather than produce replacement Rust code.
    sm=re.search(r'pub struct CliOptions \{(.*?)\}\n',text,re.S);need(sm is not None,'actual generated CliOptions struct missing')
    raw='\n'.join(s for s in sm.group(1).splitlines() if not s.strip().startswith('///'))
    actual=[(n,t.strip())for n,t in re.findall(r'pub\s+(\w+):\s*([^,\n]+)',raw)]
    need(actual==[(f,rs_type(defaults[f]))for f in fields],'actual generated 53-field nominal schema differs')
    c=re.search(r'pub\(crate\) const CONFETTI_DEMO_SEED: u64 = (0x[0-9a-fA-F_]+)u64;',text)
    need(c is not None and int(c.group(1).replace('_',''),16)==defaults['proof_confetti_seed']['value'],'actual generated constant target bits differ')
    m=re.search(r'pub\(crate\) fn cli_open_onboarding\(opts: &mut CliOptions, page: u64\) -> \(\) \{\n(.*?)\n\}\n',text,re.S)
    need(m is not None and m.group(1)+ '\n}'=='((*opts)).onboarding = true;\n((*opts)).has_explicit_mode = true;\n((*opts)).initial_mode = ViewMode::Onboarding;\n((*opts)).onboarding_step = if (((page) > (0u64))) {\n(page).checked_sub(1u64).expect("Blood integer arithmetic trap")\n} else {\n0u64\n}','actual generated four-field root checked mutation body differs')
    return result
def native_choices(q,l,test_names,ids):
    n=5
    need(l['ok']is True and l['listing']is True and l['listed']==l['picked']==n and all(l[k]==0 for k in ('executed','cached','passed','failed','skipped','refused','omitted','exit_code')) and
         l['requested_engine']=='auto' and l['route']=='query-v2' and l['head']==l['evaluated'] and b.hash64(l['head'])and b.hash64(l['compiler_hash']) and not l['release']and not l['refusals']and not l['exclusions'],'actual selection-only pure fixture envelope differs')
    by={x['name']:x for x in l['choices']};need(len(by)==len(l['choices'])==5 and set(by)==test_names and {k:v['id']for k,v in by.items()}==ids,'actual selected test canonical DefIds differ')
    for x in by.values():
        need(x['path']==source.TEST and x['tier']in ('','Pure','TargetPure')and x['process']is False and x['engine']==''and x['reason']=='Direct'and x['refusal']==''and x['depth']==0 and x['cases']==0 and x['observation']is None and x['cached']is False and not x['tape']and not x['fibers']and not x['widths'],'unexpected list scope or nonpure fixture')
    need(q['ok']is True and q['listing']is False and q['requested_engine']=='native'and q['picked']==q['executed']==q['passed']==n and all(q[k]==0 for k in ('cached','failed','skipped','refused','omitted','listed','exit_code'))and
         q['route']=='query-v2'and q['head']==q['evaluated']==l['head']and q['compiler_hash']==l['compiler_hash']and q['target']==l['target']and q['scope']==l['scope']and not q['release']and not q['refusals']and not q['exclusions'],'actual original native uncached pure test envelope differs')
    out={}
    for z in q['choices']:
        name=z['name'];x=z['observation']
        need(name in by and name not in out and z['id']==by[name]['id']and z['path']==source.TEST and z['tier']in ('Pure','TargetPure')and z['process']is False and z['engine']=='native'and z['cases']==1 and z['cached']is False and z['refusal']==''and z['reason']=='Direct'and z['depth']==z['first']==0 and not z['widths']and not z['tape']and not z['fibers']and not z['replay_passed'] and
             x['engine']=='native'and x['stop']=='Complete'and x['ran']==1 and x['budget_reached']is False and x['stdout']==x['stderr']=='','actual selected native test scope/result differs')
        out[name]={'id':z['id'],'tier':z['tier'],'cases':z['cases']}
    need(len(out)==len(q['choices'])==5 and set(out)==test_names,'native test selected identities differ');return out
def exact_map(root):
    fs={}
    for d,dirs,names in os.walk(root,followlinks=False):
        p=Path(d)
        if p==root and '.git'in dirs:dirs.remove('.git')
        for n in dirs:need(not (p/n).is_symlink(),'symlink in source map')
        for n in names:
            z=p/n;fs[z.relative_to(root).as_posix()]=b.sha_file(z)
    return fs
def blood_phase(a,D,name,pair,plan):
    c=js(D/(name+'.command.json'),pair[0]);r=js(D/(name+'.receipt.json'),pair[1])
    need(c['schema']==r['schema']==1 and c['phase']==r['phase']==name and c['kind']==r['kind']=='onboarding'and c['runner_sha256']==ORIGINAL_RUNNER and
         c['source_plan_sha256']==source.ANCHORED and c['workspace_sha256']==r['workspace_sha256']==plan['intended_workspace_sha256']and c['cases_sha256']==source.CASES and
         c['cwd']==str(D/'workspace')and c['fresh_db_absent']is True and c['guards']==GUARDS,'actual original test phase provenance differs')
    ts=c['tool_pins'];need(len(ts)==8 and set(ts.values())==set(TOOLS.values()),'actual fixture tool pin set differs')
    paths={k:next(Path(f)for f,h in ts.items()if h==v)for k,v in TOOLS.items()}
    need(all(b.sha_file(p)==TOOLS[k]for k,p in paths.items())and paths['git']==a.git,'actual pinned tool bytes differ')
    argv=['/usr/bin/nice','-n','10','/usr/bin/prlimit','--as=1717567488','--',str(paths['blood']),'test','--offline','--json','--no-color']
    argv+=['--list']if name=='blood-list'else ['--engine','native']
    argv+=['--db',str(D/(name+'-db')),source.TEST]
    own=D/(name+'-private');cl=paths['clang'];mold=paths['mold'];rust=paths['rustc'];stock=paths['blood'];llvm=paths['llvm']
    env={'PATH':':'.join(map(str,(cl.parent,mold.parent,rust.parent,stock.parent)))+':/usr/bin:/bin','LC_ALL':'C','HOME':str(own/'home'),'TMPDIR':str(own/'tmp'),'BLOOD_ROOT':str(a.blood),
         'BLOOD_STD_STORE':'0','BLOOD_CACHE_DIR':str(own/'cache'),'BLOOD_PKG_CACHE':str(own/'pkgs'),'BLOOD_OFFLINE':'1','BLOOD_TOOLCHAIN':'local',
         'BLOOD_TOOLCHAIN_AUTO':'0','BLOOD_JOBS':'1','BLOOD_THREADS':'1','BLOOD_QUERY_CACHE_MB':'128','BLOOD_CC':str(cl),'CC':str(cl),'BLOOD_DEV_CC':'clang',
         'BLOOD_TEST_CC':'clang','BLOOD_USE_MOLD':'1','GIT_OPTIONAL_LOCKS':'0','BLOOD_NO_VERDICT_CACHE':'1','BLOOD_TEST_COHORT':'0','BLOOD_TEST_VM':'0','BLOOD_DEV_BACKEND':'llvm','BLOOD_LIBLLVM':str(llvm),
         'LD_LIBRARY_PATH':str(llvm.parent)+':'+str(cl.parent.parent/'lib'),'GIT_CONFIG_NOSYSTEM':'1','GIT_CONFIG_GLOBAL':'/dev/null','GIT_NO_REPLACE_OBJECTS':'1','GIT_NO_LAZY_FETCH':'1','GIT_ALLOW_PROTOCOL':'file','GIT_TERMINAL_PROMPT':'0'}
    need(c['argv']==argv and c['env']==env and c['host_application_executed']is False,'actual exact original pure argv/env differs')
    need(r['actual_compiler_started']is True and type(r['exit_code'])is int and r['exit_code']==0 and r['guard']is None and r['source_and_tools_unchanged']is True and r['drift']is None and r['host_application_executed']is False and r['selected_fixture_tests_executed']is(name=='blood-test') and r['command_sha256']==pair[0]and type(r['wall_s'])in (int,float)and 0<r['wall_s']<=180,'actual original source/test guard/exit differs')
    raw=b.pinned(D/(name+'.stdout'),r['stdout_sha256']);need(len(raw)==r['stdout_bytes'],'actual original raw length differs')
    b.pinned(D/(name+'.stderr'),r['stderr_sha256']);pg=b.pinned(D/(name+'.progress'),r['progress_sha256'])
    need(pg,'actual original guard samples absent')
    prev=-1
    for line in pg.splitlines():
        z=b.decode(line);need(type(z['elapsed_s'])in (int,float)and prev<=z['elapsed_s']<=r['wall_s']and z['mem_available']>=GUARDS['stop_mem_bytes']and z['disk_free']>=GUARDS['stop_disk_bytes'],'actual original runtime guard contradicts receipt');prev=z['elapsed_s']
    return b.decode(raw),r,paths
def rust_phase(D,name,pair,root,argv,env,cap,summary,key):
    d=D/name;c=js(d/'command.json',pair[0]);r=js(d/'result.json',pair[1])
    expected={'argv':['/usr/bin/prlimit','--as='+str(cap*1024**2),'--','/usr/bin/nice','-n','19',*argv],
              'cwd':str(root),'disk_floor_mib':5120,'env':env,'ram_floor_mib':5632,'target_only_profile_env':{},'timeout_seconds':120}
    need(b.eq(c,expected),'actual exact unchanged generated Rust phase argv/env/cap differs '+name)
    need(b.eq(r,summary[key])and type(r['exit_code'])is int and r['exit_code']==0 and r['exit_signal']is None and r['guard']is None and r['sigkill_escalated']is False and 0<r['wall_seconds']<=120,'actual generated Rust phase failed '+name)
    raw=b.pinned(d/'stdout.json',r['stdout_sha256']);b.pinned(d/'stderr.log',r['stderr_sha256'])
    return raw.decode()
def static_scope(s,adapter,cases,plan,test_names):
    need(s['schema']=='r3b-exact-onboarding-original-static-gate-v1'and s['accepted']is True and s['host_executed']is s['compiler_or_test_executed_by_gate']is False and s['source_plan_sha256']==source.ANCHORED and s['workspace_sha256']==plan['intended_workspace_sha256']and
         s['actual_assertion_count']==265 and s['actual_root_mut_call_count']==4 and s['actual_same_fixture_local_contracts']==10 and s['actual_same_fixture_nominal_contracts']==8 and s['all_source_defaults_in_actual_Contract']is True and
         len(s['actual_unused_receipt_anchor_not_selected'])==6 and len(s['actual_generated_derive_metadata_only'])==6 and s['actual_terminal_owning_field_take_preserved_count']==5,'accepted exact prior independent static source/Contract/ownership evidence missing')
    need(set(s['actual_authored_tests'])==set(s['actual_list_test_ids'])==test_names and all(z['actual_complete_Access']['facts_complete']is z['actual_complete_Access']['identity_match']is True and z['actual_implicit_Asserts_retained']is True and not z['test_result_or_runtime_claimed']for z in s['actual_authored_tests'].values()),'actual independent authored complete Access/Asserts proof differs')
    need(s['actual_expected_initial_values_from_new_actual_Contract']==cases['expected_initial_defaults']and len(s['actual_new_default_DAG'])==53 and len(s['actual_original_four_checked_mutations'])==4,'actual exact source default DAG or mutation proof differs')
    for f,z in zip(cases['actual_default_DAG'],s['actual_new_default_DAG']):
        need(f['field']==z['field']and f['expected']==z['expected']and f['source_span']==z['source_span']and f['source_default_sha256']==z['source_default_sha256'],'actual prior/new source default identity drift')
    need(adapter['schema']=='onboarding-same-fixture-consumer-adapter-v1'and adapter['accepted']is True and adapter['same_fixture_only']is True and adapter['host_executed']is False and adapter['actual_producer_sha256']==SEMANTIC and adapter['adapter_patch_sha256']==PATCH and adapter['syntax_exporter_sha256']==SYNTAX and adapter['source_plan_sha256']==source.ANCHORED and
         adapter['workspace_sha256']==plan['intended_workspace_sha256']and adapter['source_files']==plan['all_source_files']and adapter['shared_cases_sha256']==source.CASES and adapter['assertion_count']==265 and set(adapter['test_roots'])==test_names,'actual same-fixture adapter does not bind independent proof')
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for k in ('switchblade','blood','git','base-refusal','base-root','blood-run','static-gate','adapter','native-result','rust-run','emitter-build','emitter-source-manifest','consumer-controls','ci-receipt','out'):
        p.add_argument('--'+k,type=Path,required=True)
    for k in ('git-sha','static-gate-sha','adapter-sha','native-result-sha','rust-summary-sha','rust-manifest-sha','rust-normalization-sha','generated-sha','emitter-build-sha','consumer-controls-sha','ci-receipt-sha','rust-exe-sha'):
        p.add_argument('--'+k,required=True)
    p.add_argument('--blood-phase-pin',nargs=3,action='append',required=True);p.add_argument('--rust-phase-pin',nargs=3,action='append',required=True)
    a=p.parse_args();base,plan,cases=source.plans();source.verify_workspace(a.base_root,source.fixture_bytes(a,base,plan,cases,use_anchors=False))
    bs=source.fixture_bytes(a,base,plan,cases,use_anchors=True);B=a.blood_run;W=B/'workspace';source.verify_workspace(W,bs)
    defaults,wants=expected_inputs(cases);test_names=set(wants);fields=list(defaults)
    gate=js(a.static_gate,a.static_gate_sha);adapter=js(a.adapter,a.adapter_sha);static_scope(gate,adapter,cases,plan,test_names)
    need(adapter['source_plan_path'] and b.sha_file(Path(adapter['source_plan_path']))==source.ANCHORED and adapter['static_gate_path']==str(a.static_gate)and adapter['static_gate_sha256']==a.static_gate_sha and adapter['workspace_root']==str(W),'actual adapter exact source/static path binding differs')
    original={r['caller']for f in plan['exact_original_files'].values()for r in f['preserved_exact_items']};need(set(adapter['original_selected'])==original==set(gate['actual_same_fixture_original_proofs'])and len(original)==10,'actual source independent local proof closure differs')
    pins={k:(ch,rh)for k,ch,rh in a.blood_phase_pin};need(len(pins)==len(a.blood_phase_pin)==2 and set(pins)=={'blood-list','blood-test'},'exact actual original phase pins required')
    l,lr,tools=blood_phase(a,B,'blood-list',pins['blood-list'],plan);q,qr,ts=blood_phase(a,B,'blood-test',pins['blood-test'],plan);need(tools==ts,'actual original list/test tools changed')
    native=native_choices(q,l,test_names,gate['actual_list_test_ids']);n=js(a.native_result,a.native_result_sha)
    expected={'schema':'r3b-exact-onboarding-original-uncached-native-test-v1','kind':'onboarding','source_plan_sha256':source.ANCHORED,
              'workspace_sha256':plan['intended_workspace_sha256'],'actual_static_gate_sha256':a.static_gate_sha,'actual_native_raw_sha256':qr['stdout_sha256'],
              'actual_native_tests':native,'actual_native_passed':5,'actual_cached':0,'actual_authored_assertions':265,'actual_root_mut_calls':4,'host_executed':False,'whole_application_or_generated_Rust_claimed':False}
    need(b.eq(n,expected),'actual native original result receipt cannot be reconstructed exactly')
    R=a.rust_run;summary=js(R/'summary.json',a.rust_summary_sha);manifest=js(R/'manifest.json',a.rust_manifest_sha);norm=js(R/'normalization.json',a.rust_normalization_sha)
    need(summary['schema']==1 and summary['actual_adapter_sha256']==a.adapter_sha and summary['independent_same_source_gate_sha256']==a.static_gate_sha and summary['workspace_sha256']==plan['intended_workspace_sha256'] and
         summary['raw_normal_sha256']==adapter['normal_raw_sha256']==gate['actual_static_output_sha256']['normal-all']and summary['host_or_app_executed']is summary['original_Blood_test_execution_claimed']is False and
         summary['actual_Rust_authored_tests_passed']is summary['generated_source_unchanged']is True and summary['actual_generated_authored_assertions']==265 and summary['actual_generated_authored_test_count']==5 and summary['runtime_crates']==[],'actual local generated Rust summary scope differs')
    need(norm=={'schema':1,'raw_sha256':adapter['normal_raw_sha256'],'adapter_sha256':a.adapter_sha,'manifest_sha256':a.rust_manifest_sha,'only_added_provenance_fields':True,'same_actual_workspace':plan['intended_workspace_sha256'],'test_roots':adapter['test_roots'],'expected_original':sorted(original),'source_or_generated_body_edited':False},'actual emitter normalization receipt differs')
    raw=b.pinned(Path(adapter['normal_raw_path']),adapter['normal_raw_sha256']);rows=[b.decode(line)for line in raw.splitlines()]
    f={x['report']['source_file']:x['report']for x in rows if x['kind']=='facts'}
    need(len(rows)==18 and len(f)==len(manifest['files'])==len(adapter['files'])==9 and all(x['kind']in ('facts','syntax')and set(x)=={'kind','report'}for x in rows),'exact raw same fixture batch scope differs')
    need(manifest['version']==1 and manifest['workspace_root']==str(W) and manifest['workspace_sha256']==plan['intended_workspace_sha256'] and manifest['exporter_sha256']==manifest['semantic_exporter_sha256']==SEMANTIC and manifest['syntax_exporter_sha256']==SYNTAX,'actual same producer manifest differs')
    for z,v in zip(manifest['files'],adapter['files']):
        name=z['relative'];need(name==v['relative']and name in f and z['source']==str(W/name)and v['source_sha256']==b.sha(bs[name])==f[name]['source_sha256']and z['syntax']==v['surface_path']and z['syntax_sha256']==v['surface_sha256']and v['surface_sha256']in gate['actual_static_output_sha256'].values(),'normalized per-file actual source/syntax provenance differs')
        b.pinned(Path(z['syntax']),z['syntax_sha256'])
        actual=js(Path(z['facts']),z['facts_sha256']);need(b.eq(actual,f[name]|{'workspace_sha256':plan['intended_workspace_sha256'],'exporter_sha256':SEMANTIC,'adapter_patch_sha256':PATCH}),'normalized actual raw semantic table changed '+name)
    need(set(z['relative']for z in manifest['files'])==set(f),'actual normalized file membership differs')
    audit=js(R/'audit.json',summary['actual_audit_sha256']);need(b.eq(audit,summary['audit_payload'])and audit['emission_ok']is True and audit['diagnostics']==[] and audit['source_files']==9 and audit['all_declarations']==21 and set(audit['selected'])==set(audit['emitted'])==original|test_names and len(audit['emitted'])==15 and set(audit['requested_roots'])==test_names and audit['workspace_sha256']==plan['intended_workspace_sha256'] and audit['runtime_crates']==[] and audit['semantic_exporter_sha256']==SEMANTIC and audit['syntax_exporter_sha256']==SYNTAX,'actual authored exact emitter selected 15 declarations differs')
    E=a.emitter_build;er=js(E/'accepted-build.json',a.emitter_build_sha);em=E/'blood2rs-native-static-text-constant'
    sm=js(a.emitter_source_manifest,EMITTER_SOURCE);controls=js(a.consumer_controls,a.consumer_controls_sha)
    need(er['compiler_checked']is er['native_build_actual']is True and er['application_executed']is False and er['source_manifest_sha256']==EMITTER_SOURCE and er['emitter_sha256']==EMITTER and b.sha_file(em)==EMITTER and exact_map(E/'workspace')==sm['postimage_sha256'],'actual corrected typed native emitter build/source drift')
    ck=js(E/'check/result.json',er['check_result_sha256']);br=js(E/'build/result.json',er['build_result_sha256']);rawcheck=js(E/'check/stdout.json',er['check_raw_sha256'])
    need(ck['exit_code']==br['exit_code']==0 and ck['guard']is br['guard']is None and rawcheck['ok']is True and not rawcheck['diagnostics'],'actual corrected consumer typecheck/build receipt differs')
    need(summary['actual_corrected_consumer_controls_sha256']==a.consumer_controls_sha and controls['all_refused']is True and len(controls['actual_mutations'])==16 and all(v['actual_refused_no_Rust']is True and v['actual_exit']['exit_code']in (1,2) and v['actual_exit']['guard']is None and v['actual_exit']['exit_signal']is None for v in controls['actual_mutations']),'actual corrected consumer controls absent')
    gen=R/'generated-authored.rs';text=b.pinned(gen,a.generated_sha).decode();need(summary['generated_sha256']==a.generated_sha and len(text.encode())==summary['generated_bytes'],'actual unchanged generated source digest/length differs')
    result=generated_exact(text,cases,gate);names={v['generated_Rust_test_name']for v in result.values()};need(names==set(summary['actual_rust_test_names']),'actual generated names differ')
    ex=R/'onboarding-tests';b.pinned(ex,a.rust_exe_sha)
    pins={k:(ch,rh)for k,ch,rh in a.rust_phase_pin};need(len(pins)==len(a.rust_phase_pin)==5 and set(pins)==set(RUST_PHASES),'explicit all actual Rust phases required')
    for name in RUST_PHASES:
        d=R/name;env={'PATH':'/usr/bin:/bin','HOME':str(d/'home'),'TMPDIR':str(d/'tmp'),'LC_ALL':'C','BLOOD_OFFLINE':'1','BLOOD_JOBS':'1','BLOOD_THREADS':'1','RUST_BACKTRACE':'0'}
        if name=='audit':args=[str(em),'--audit',str(R/'manifest.json'),str(R/'audit.json'),*adapter['test_roots']];root=W;cap=1536;key='actual_audit'
        elif name=='generation':args=[str(em),'--manifest',str(R/'manifest.json'),str(gen),*adapter['test_roots']];root=W;cap=1536;key='actual_generation'
        elif name=='rust-compile':
            cl,mold,llvm,rust=(tools[k]for k in ('clang','mold','llvm','rustc'));env['PATH']=':'.join(map(str,(cl.parent,mold.parent,rust.parent)))+':/usr/bin:/bin';env['LD_LIBRARY_PATH']=str(llvm.parent)+':'+str(cl.parent.parent/'lib')
            args=[str(rust),'--edition=2024','--test','--color=never',str(gen),'-C','linker='+str(cl),'-C','link-arg=-fuse-ld='+str(mold),'-o',str(ex)];root=R;cap=1638;key='actual_Rust_compile'
        elif name=='rust-list':args=[str(ex),'--list'];root=R;cap=1024;key='actual_Rust_list'
        else:args=[str(ex),'--test-threads=1'];root=R;cap=1024;key='actual_Rust_test'
        out=rust_phase(R,name,pins[name],root,args,env,cap,summary,key)
        if name=='rust-list':need(set(re.findall(r'^(b2r_test_\d+): test$',out,re.M))==names and '5 tests, 0 benchmarks'in out,'actual Rust exact test selection differs')
        elif name=='rust-test':need(set(re.findall(r'^test (b2r_test_\d+) \.\.\. ok$',out,re.M))==names and '5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out'in out,'actual Rust authored pass set differs')
    ci=js(a.ci_receipt,a.ci_receipt_sha);q=ci['results']['onboarding_authored']
    need(ci['schema']=='blood2rs-seven-sample-ci-observed-v1' and ci['source_and_guard_result']==ci['runtime_result']=='success'and ci['runtime_replaced']is False and ci['host_or_app_executed']is ci['original_Blood_same_inputs_executed_here']is False and
         q['actual_rust_tests_passed']==5 and q['input_count']==265 and q['generated_sha256']==q['test_crate_sha256']==a.generated_sha and b.hash64(ci['real_heme_rt_artifact_sha256'])and b.hash64(ci['actual_runtime_lock_sha256']),'separate curated actual CI artifact/unchanged test source receipt differs')
    negatives=[]
    for k,z in [('changed_assertion_value',text.replace('((opts).start_hidden) == (false)','((opts).start_hidden) == (true)',1)),
                ('changed_constructor_default',text.replace('start_hidden: false','start_hidden: true',1)),
                ('changed_root_page',text.replace('cli_open_onboarding(&mut (opts), 2u64)','cli_open_onboarding(&mut (opts), 3u64)',1)),
                ('changed_checked_const',text.replace('0x5357_424c_434e_4654u64','0x5357_424c_434e_4655u64',1)),
                ('changed_root_mutation',text.replace('((*opts)).onboarding = true','((*opts)).onboarding = false',1)),
                ('extra_generated_test_marker',text+'\n#[test]\n')]:
        need(z!=text,'negative control did not change probe source')
        try:generated_exact(z,cases,gate)
        except (ValueError,TypeError,KeyError,IndexError)as e:negatives.append({'control':k,'refused':str(e)})
        else:raise ValueError('accepted modified generated source '+k)
    source.verify_workspace(W,bs);b.pinned(gen,a.generated_sha)
    out={'schema':'onboarding-original-generated-authored-paired-independent-v1','source_plan_sha256':source.ANCHORED,'workspace_sha256':plan['intended_workspace_sha256'],'source_count':692,'actual_original_declarations':10,
         'actual_unused_receipt_anchors_not_emitted':6,'actual_independent_static_gate_sha256':a.static_gate_sha,'actual_same_fixture_adapter_sha256':a.adapter_sha,
         'actual_original_native_result_sha256':a.native_result_sha,'actual_original_native_raw_sha256':qr['stdout_sha256'],'actual_original_native_passed':5,'actual_original_all_Pure':all(z['tier']=='Pure'for z in native.values()),'actual_original_native_cached':0,
         'actual_original_selected_test_ids':{k:v['id']for k,v in native.items()},'actual_Rust_generated_sha256':a.generated_sha,'actual_Rust_summary_sha256':a.rust_summary_sha,'actual_Rust_manifest_sha256':a.rust_manifest_sha,
         'actual_Rust_authored_test_count':5,'actual_Rust_authored_passed':5,'same_checked_source_case_assertions_verified':265,'same_checked_source_constructor_fields_each':53,'exact_checked_root_mutation_fields':4,
         'actual_source_raw_normal_sha256':adapter['normal_raw_sha256'],'actual_normalization_added_only_provenance':True,'same_fixture_exact_source_and_case_sha256':source.CASES,
         'actual_generated_assertion_default_and_root_scope_matches':result,'actual_original_phase_receipt_pins':{k:list(v)for k,v in {k:(ch,rh)for k,ch,rh in a.blood_phase_pin}.items()},
         'actual_Rust_phase_receipt_pins':{k:list(v)for k,v in pins.items()},'actual_negative_generated_source_controls':negatives,
         'separate_CI_observation_receipt_sha256':a.ci_receipt_sha,'separate_CI_raw_log_independently_retrieved_by_this_gate':False,
         'separate_CI_run_id':ci['run_id'],'separate_CI_runtime_job':ci['runtime_job'],'separate_CI_source_commit':ci['source_commit'],
         'separate_CI_real_runtime_lock_sha256':ci['actual_runtime_lock_sha256'],'separate_CI_real_heme_rt_sha256':ci['real_heme_rt_artifact_sha256'],'separate_CI_same_generated_crate_passed':5,
         'new_compiler_or_test_invoked_by_gate':False,'host_or_app_executed':False,'full_application_conversion_claimed':False}
    print('independent paired actual receipt',b.write(a.out,out))
if __name__=='__main__':
    try:main()
    except (ValueError,KeyError,TypeError,IndexError,AssertionError,OSError)as e:print('REFUSED:',e,file=sys.stderr);raise SystemExit(2)
