"""Guarded exact pure original Glass/Accent fixture runner (optional).
Only static list/Surface/normal extraction first. No tests until independent
actual gate has accepted the exact selected source and observations.
"""
from pathlib import Path
import argparse,os,subprocess,signal,time,shutil,json,sys
import baseline_core as b
need=b.need
PINS={
 'blood_exe':'988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10',
 'clang':'0a3c55936ac43954fbe4914e6e73b577ca9e35e75d89ef13d3e28c187f41ca1a',
 'mold':'1b32f316229b0dc8af1a46c2116370dfada02db6d6cfa34413e9e2200fbaa192',
 'llvm_lib':'3523f50f635d2a1ea47518a392451f2854b92823ceaf1345fb806099dd1a3b8a',
 'rustc':'4b5fa0c9e8728ad557ac46724cfeee63b8e5849dd3c3e93f9f21ff32967730df'}
GIT='356db14e102d68a1a37d8a1ac577dfd678d45d46e92f468bef8b7154e7bfdc60'
SEMANTIC='164e0f38f9b90f168b64cf16d4094498152c5c505faaa91519d6f6968bb584af'
SYNTAX='bc3541f7aabf433be00bdba9afefcc778f67ce99bd2c376ae1fc4eb58b7e770b'
SPECS={
 'glass':{'plan_sha':'aa1ae14dccc90fa29362161d67594ec0c86a992a0b36f1a0fbfdbd28f65a7b6d','cases_sha':'3d5c35b6486e8cbdc2b080351629cccb7c5bda8a980df8dfe09a90370053a246','workspace':'c3ddc7842f55088be1c8877c8a75c8edfac82c3c8b756c1ad7c68152e4bbffc3','files':['app/glass.blood','app/glass_probe_tests.blood'],'case_file':'glass-preset-cases.json','tests':{'switchblade.origin glass preset alias static cases':110,'switchblade.origin glass preset numeric ids exact cases':12},'assertions':122},
 'accent':{'plan_sha':'158f9e729c4c5dbea6ea647a45db9f1d1682eea0d1bf0f6955c07dc69ef838b6','cases_sha':'9546c48790bcf9580878ddc63401e6d89b1188f7fc037a5d0252626ae2a7909c','workspace':'f68c1af6ac091412ed4cb4fbe95997e96081b58168c0d272055e28119face863','files':['app/theme_tables.blood','app/accent_probe_tests.blood'],'case_file':'accent-preset-cases.json','tests':{'switchblade.origin accent preset exact aliases and misses':35,'switchblade.origin accent preset index and display names':12},'assertions':47}}
PHASES=('blood-list','syntax-original','syntax-tests','normal')
GUARDS={'as_mib':1638,'syntax_as_mib':384,'start_mem_bytes':int(6.5*2**30),'stop_mem_bytes':int(5.5*2**30),'start_disk_bytes':6*2**30,'stop_disk_bytes':5*2**30,'wall_s':180}
def mem():return int(next(x.split()[1]for x in Path('/proc/meminfo').read_text().splitlines()if x.startswith('MemAvailable:')))*1024
def disk(r):return shutil.disk_usage(r).free
def inputs(a):
    sp=SPECS[a.kind];m=b.decode(b.pinned(a.prepared/'source-prepared.json',sp['plan_sha']));cases=b.decode(b.pinned(a.prepared/sp['case_file'],sp['cases_sha']))
    need(m['source_only']is True and m['compiler_or_test_executed']is m['host_executed']is False and m['std_materialized']is False and m['Blood']==b.COMPILER and m['intended_workspace_sha256']==sp['workspace'] and b.cj(m['all_source_files'])==sp['workspace']and len(m['all_source_files'])==685 and cases['assertions']==sp['assertions'],'exact reviewed source/case plan differs')
    need({f for f in m['all_source_files']if not f.startswith('std/')}=={*sp['files'],'workspace.blood','app/package.blood'}and len(m.get('expected_authored_sites',m.get('expected_authored_call_sites')))==sp['assertions'],'exact planned original/test source set differs')
    return sp,m,cases
def tools(a):
    need(b.sha_file(a.git)==GIT and b.sha_file(a.reader)==SEMANTIC and b.sha_file(a.syntax_reader)==SYNTAX,'exact pinned compiler/syntax/Git tool differs')
    expected={str(getattr(a,f)):h for f,h in PINS.items()}
    need(len(expected)==len(PINS) and all(b.sha_file(Path(f))==h for f,h in expected.items()),'exact reviewed dev tool differs')
    need(a.ld_dir==[a.llvm_lib.parent,a.clang.parent.parent/'lib'] and all(x.is_absolute()and x.resolve(strict=True)==x and x.is_dir()for x in a.ld_dir),'exact canonical LLVM library search dirs required')
    return expected|{str(a.reader):SEMANTIC,str(a.syntax_reader):SYNTAX,str(a.git):GIT}

def verify_source(a,m,root):
    need(b.workspace_digest(root)==m['intended_workspace_sha256'],'exact source workspace identity differs')
    for f,h in m['all_source_files'].items():b.pinned(root/b.u(f),h)
def planned_bytes(a,m,f):
    h=m['all_source_files'][f];u=b.u(f)
    return b.pinned(a.blood_source/u,h)if f.startswith('std/')else b.pinned(a.prepared/'authored-source'/u,h)
def materialize(a,m,sp):
    need(a.out.is_absolute()and a.out.parent.resolve(strict=True)==a.out.parent and not a.out.exists() and not a.out.is_symlink() and all(a.out!=p and not a.out.is_relative_to(p)and not p.is_relative_to(a.out)for p in (a.prepared,a.blood_source)),'fresh separate output required')
    need(mem()>=GUARDS['start_mem_bytes']and disk(a.out.parent)>=GUARDS['start_disk_bytes'],'fresh source materialization resource guard')
    a.out.mkdir(mode=0o700);root=a.out/'workspace';root.mkdir(mode=0o700)
    for f in sorted(m['all_source_files']):
        raw=planned_bytes(a,m,f);p=root/b.u(f);p.parent.mkdir(parents=True,exist_ok=True)
        with p.open('xb')as o:o.write(raw)
    verify_source(a,m,root)
    env={'PATH':'/usr/bin:/bin','LC_ALL':'C','HOME':'/nonexistent','GIT_CONFIG_NOSYSTEM':'1','GIT_CONFIG_GLOBAL':'/dev/null','GIT_ALLOW_PROTOCOL':'file','GIT_NO_LAZY_FETCH':'1','GIT_NO_REPLACE_OBJECTS':'1','GIT_TERMINAL_PROMPT':'0'}
    args=[str(a.git),'-C',str(root),'init','--quiet','--object-format=sha1']
    p=subprocess.run(args,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,check=True);need(not p.stdout and not p.stderr,'unexpected local Git fixture initialization output')
    print('source materialized',b.write(a.out/'source-materialized.json',{'schema':'preset-exact-source-materialized-v1','source_plan_sha256':sp['plan_sha'],'workspace_sha256':sp['workspace'],'actual_files':len(m['all_source_files']),'git_init_argv':args,'git_init_tool_sha256':GIT,'compiler_or_test_executed':False,'host_executed':False}),flush=True)
def env_for(a,phase):
    own=a.out/(phase+'-private');CL=a.clang;MOLD=a.mold;STOCK=a.blood_exe;RUST=a.rustc;LLVM=a.llvm_lib
    return {'PATH':str(CL.parent)+':'+str(MOLD.parent)+':'+str(RUST.parent)+':'+str(STOCK.parent)+':/usr/bin:/bin','LC_ALL':'C','HOME':str(own/'home'),'TMPDIR':str(own/'tmp'),'BLOOD_ROOT':str(a.blood_source),'BLOOD_STD_STORE':'0','BLOOD_CACHE_DIR':str(own/'cache'),'BLOOD_PKG_CACHE':str(own/'pkgs'),'BLOOD_OFFLINE':'1','BLOOD_TOOLCHAIN':'local','BLOOD_TOOLCHAIN_AUTO':'0','BLOOD_JOBS':'1','BLOOD_THREADS':'1','BLOOD_QUERY_CACHE_MB':'128','BLOOD_CC':str(CL),'CC':str(CL),'BLOOD_DEV_CC':'clang','BLOOD_TEST_CC':'clang','BLOOD_USE_MOLD':'1','GIT_OPTIONAL_LOCKS':'0','BLOOD_NO_VERDICT_CACHE':'1','BLOOD_TEST_COHORT':'0','BLOOD_TEST_VM':'0','BLOOD_DEV_BACKEND':'llvm','BLOOD_LIBLLVM':str(LLVM),'LD_LIBRARY_PATH':':'.join(map(str,a.ld_dir)),'GIT_CONFIG_NOSYSTEM':'1','GIT_CONFIG_GLOBAL':'/dev/null','GIT_NO_REPLACE_OBJECTS':'1','GIT_NO_LAZY_FETCH':'1','GIT_ALLOW_PROTOCOL':'file','GIT_TERMINAL_PROMPT':'0'}
def args(a,sp,phase):
    cap=GUARDS['syntax_as_mib'if phase.startswith('syntax-')else 'as_mib']
    p=['/usr/bin/nice','-n','10','/usr/bin/prlimit','--as='+str(cap*1024**2),'--'];root=a.out/'workspace';stock=a.blood_exe
    if phase.startswith('syntax-'):
        f=sp['files'][0 if phase=='syntax-original' else 1];return p+[str(a.syntax_reader),str(root/f),f]
    if phase=='normal':return p+[str(a.reader),str(root),str(a.out/'normal-db'),'--batch',*sp['files']]
    orig=p+[str(stock),'test','--offline','--json','--no-color']
    if phase=='blood-list':return orig+['--list','--db',str(a.out/'blood-list-db'),sp['files'][1]]
    need(phase=='blood-test','unsupported actual fixture phase')
    return orig+['--engine','native','--db',str(a.out/'blood-test-db'),sp['files'][1]]
def selected_list(q,sp):
    n=len(sp['tests']);need(q['ok']is True and q['listing']is True and q['listed']==q['picked']==n and all(q[x]==0 for x in ('executed','cached','passed','failed','skipped','refused','omitted','exit_code')) and q['requested_engine']=='auto' and len(q['choices'])==n and q['route']=='query-v2'and q['head']==q['evaluated']and b.hash64(q['head'])and b.hash64(q['compiler_hash']) and not q['release']and not q['refusals']and not q['exclusions'],'actual selection-only scope differs')
    by={}
    for z in q['choices']:
        need(z['name']in sp['tests'] and z['name']not in by and z['path']==sp['files'][1]and z['tier']in ('','Pure','TargetPure')and z['process']is False and z['engine']==''and z['reason']=='Direct'and z['refusal']=='' and z['depth']==0 and z['cases']==0 and z['observation']is None and not z['cached']and not z['tape']and not z['fibers']and not z['widths'],'actual list selected unexpected fixture/process/tier')
        import re
        need(type(z['id'])is str and re.fullmatch('[0-9]+:[0-9]+',z['id']),'actual list DefId absent');by[z['name']]=z
    need(set(by)==set(sp['tests']),'actual list omitted test');return by
def verify_native(q,listed,sp):
    choices=selected_list(listed,sp);n=len(choices);need(q['ok']is True and q['listing']is False and q['requested_engine']=='native'and q['picked']==q['executed']==q['passed']==n and all(q[x]==0 for x in ('cached','failed','skipped','refused','omitted','listed','exit_code')) and len(q['choices'])==n and q['route']=='query-v2'and q['head']==q['evaluated']==listed['head']and q['compiler_hash']==listed['compiler_hash']and q['target']==listed['target']and q['scope']==listed['scope'] and not q['release'] and not q['refusals']and not q['exclusions'],'actual same-input uncached native test envelope differs')
    seen=set()
    for x in q['choices']:
        nm=x['name'];need(nm in choices and nm not in seen and x['id']==choices[nm]['id'] and x['path']==sp['files'][1]and x['tier']in ('Pure','TargetPure')and x['process']is False and x['engine']=='native' and x['cases']==1 and x['cached']is False and x['refusal']==''and x['reason']=='Direct'and x['depth']==0 and x['first']==0 and not x['widths']and not x['tape']and not x['fibers']and not x['replay_passed'],'actual native test not exact pure same source identity')
        seen.add(nm);obs=x['observation'];need(obs['engine']=='native'and obs['stop']=='Complete'and obs['ran']==1 and obs['budget_reached'] is False and obs['stdout']==obs['stderr']=='','actual native test not complete without output')
    need(seen==set(choices),'actual native selected identities differ');return {x['name']:{'id':x['id'],'tier':x['tier'],'cases':x['cases']}for x in q['choices']}
def run(a,sp,m,phase):
    root=a.out/'workspace';verify_source(a,m,root);pins=tools(a);need(mem()>=GUARDS['start_mem_bytes'] and disk(a.out)>=GUARDS['start_disk_bytes'],'actual fresh resource preflight refused')
    own=a.out/(phase+'-private');own.mkdir(mode=0o700)
    for n in ('home','tmp','cache','pkgs'):(own/n).mkdir(mode=0o700)
    need(not (a.out/(phase+'-db')).exists(),'private DB exists')
    argv=args(a,sp,phase);env=env_for(a,phase);cmd={'schema':1,'phase':phase,'kind':a.kind,'argv':argv,'env':env,'cwd':str(root),'workspace_sha256':sp['workspace'],'source_plan_sha256':sp['plan_sha'],'cases_sha256':sp['cases_sha'],'tool_pins':pins,'fresh_db_absent':True,'guards':GUARDS,'runner_sha256':b.sha_file(Path(__file__).resolve()),'host_application_executed':False}
    ch=b.write(a.out/(phase+'.command.json'),cmd);start=time.monotonic();p=None;reason=None;rc=None;so=a.out/(phase+'.stdout');se=a.out/(phase+'.stderr');pr=a.out/(phase+'.progress')
    try:
        with so.open('xb')as stdout,se.open('xb')as stderr,pr.open('x')as progress:
            p=subprocess.Popen(argv,cwd=root,env=env,stdout=stdout,stderr=stderr,start_new_session=True)
            while p.poll()is None:
                elapsed=time.monotonic()-start;ma=mem();di=disk(a.out);progress.write(json.dumps({'elapsed_s':elapsed,'mem_available':ma,'disk_free':di})+'\n');progress.flush()
                if ma<GUARDS['stop_mem_bytes'] or di<GUARDS['stop_disk_bytes'] or elapsed>=GUARDS['wall_s']:
                    reason='memory_guard'if ma<GUARDS['stop_mem_bytes']else 'disk_guard'if di<GUARDS['stop_disk_bytes']else 'wall_guard';os.killpg(p.pid,signal.SIGTERM)
                    try:p.wait(timeout=3)
                    except subprocess.TimeoutExpired:os.killpg(p.pid,signal.SIGKILL)
                    break
                time.sleep(.2)
            rc=p.wait()
    except BaseException:
        reason='runner_interrupted'
        if p is not None and p.poll()is None:
            os.killpg(p.pid,signal.SIGTERM)
            try:p.wait(timeout=3)
            except subprocess.TimeoutExpired:os.killpg(p.pid,signal.SIGKILL);p.wait()
        raise
    finally:
        drift=None
        try:verify_source(a,m,root);need(tools(a)==pins,'tool drift')
        except Exception as e:drift=str(e)
        rr={'schema':1,'phase':phase,'kind':a.kind,'actual_compiler_started':p is not None,'exit_code':rc,'guard':reason,'wall_s':time.monotonic()-start,'command_sha256':ch,'workspace_sha256':sp['workspace'],'source_and_tools_unchanged':drift is None,'drift':drift,'stdout_sha256':b.sha_file(so)if so.is_file()else None,'stderr_sha256':b.sha_file(se)if se.is_file()else None,'progress_sha256':b.sha_file(pr)if pr.is_file()else None,'stdout_bytes':so.stat().st_size if so.is_file()else 0,'host_application_executed':False,'selected_fixture_tests_executed':phase=='blood-test' and p is not None}
        print(phase,b.write(a.out/(phase+'.receipt.json'),rr),rc,reason,rr['wall_s'],flush=True)
    need(rc==0 and reason is None and drift is None,'actual guarded phase did not complete cleanly '+phase);return rr
def add_paths(p):
    for n in ('reader','syntax-reader','git','blood-source','blood-exe','clang','mold','llvm-lib','rustc','prepared','out'):p.add_argument('--'+n,type=Path,required=True)
    p.add_argument('--ld-dir',type=Path,action='append',required=True)
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('kind',choices=SPECS);p.add_argument('mode',choices=('facts','native'));add_paths(p)
    p.add_argument('--static-gate',type=Path);p.add_argument('--static-gate-sha');a=p.parse_args();sp,m,cases=inputs(a);tools(a)
    need(os.getenv('B2R_PRESET_ACTUAL_GO')=='approved-'+a.kind+'-'+a.mode+'-'+sp['plan_sha'],'explicit exact serial scope authorization required')
    if a.mode=='facts':
        materialize(a,m,sp);row=run(a,sp,m,'blood-list');listed=selected_list(b.decode(b.pinned(a.out/'blood-list.stdout',row['stdout_sha256'])),sp)
        for phase in PHASES[1:]:run(a,sp,m,phase)
        print('ACTUAL list/syntax2/normal2 ready',{k:v['id']for k,v in listed.items()},flush=True)
    else:
        need(a.static_gate is not None and b.hash64(a.static_gate_sha),'independent actual static receipt required');g=b.decode(b.pinned(a.static_gate,a.static_gate_sha))
        need(g['schema']=='r3b-exact-preset-original-static-test-gate-v1'and g['accepted']is True and g['kind']==a.kind and g['source_plan_sha256']==sp['plan_sha'] and g['workspace_sha256']==sp['workspace']and g['actual_assertion_count']==sp['assertions']and g['compiler_or_test_executed_by_gate']is g['host_executed']is False and all(b.sha_file(a.out/(phase+'.stdout'))==g['actual_static_output_sha256'][phase] for phase in PHASES),'actual approved exact same-input static gate differs')
        listed=b.decode(b.pinned(a.out/'blood-list.stdout',g['actual_static_output_sha256']['blood-list']));sel=selected_list(listed,sp);need({k:v['id']for k,v in sel.items()}==g['actual_list_test_ids'],'actual list/independent DefIds differ')
        rr=run(a,sp,m,'blood-test');results=verify_native(b.decode(b.pinned(a.out/'blood-test.stdout',rr['stdout_sha256'])),listed,sp)
        result={'schema':'r3b-exact-preset-original-uncached-native-test-v1','kind':a.kind,'source_plan_sha256':sp['plan_sha'],'workspace_sha256':sp['workspace'],'actual_static_gate_sha256':a.static_gate_sha,'actual_native_raw_sha256':rr['stdout_sha256'],'actual_native_tests':results,'actual_native_passed':len(results),'actual_cached':0,'actual_authored_assertions':sp['assertions'],'host_executed':False,'whole_application_or_generated_Rust_claimed':False}
        print('ACTUAL original native fixture',b.write(a.out/'actual-native-result.json',result),results,flush=True)
if __name__=='__main__':
    try:main()
    except (ValueError,KeyError,TypeError,IndexError,AssertionError,OSError,subprocess.SubprocessError)as e:print('REFUSED:',e,file=sys.stderr);raise SystemExit(2)
