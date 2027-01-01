#!/usr/bin/env python3
"""Serial exact original source fixture. Only the explicitly authorized exact pure test scope.

list and normal3 first, no selected code executes. native mode only after
the separate independent actual static gate passes the same exact test IDs.
Immutable source copy, explicit offline private env, bounded owned process.
"""
from pathlib import Path
import argparse,os,subprocess,signal,time,shutil,json,sys
import baseline_core as b
from verify_startup_source import TEST,TEST_NAME,FILES
TESTS={TEST_NAME:180}
need=b.need
PREPARED='8b6544f5a59244bf03ba371efd9f1518e7fc60e418003d4aacea7c2349784234'
SOURCE_PROOF='0143e143980d72959d0e05f474ad0392a679b5156c477e0d7e28cf39fccc8942'
WORKSPACE='0aadc9189cf63e0a87a205e4a90d0d779b3add4a38fff21f8ecb1fae774e149e'
READER='164e0f38f9b90f168b64cf16d4094498152c5c505faaa91519d6f6968bb584af'
PINS={
 'blood-dist/toolchain/blood':'988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10',
 'clang-dist/sysroot/usr/lib/llvm-19/bin/clang':'0a3c55936ac43954fbe4914e6e73b577ca9e35e75d89ef13d3e28c187f41ca1a',
 'clang-dist/sysroot/usr/bin/mold':'1b32f316229b0dc8af1a46c2116370dfada02db6d6cfa34413e9e2200fbaa192',
 'clang-dist/sysroot/usr/lib/x86_64-linux-gnu/libLLVM.so.19.1':'3523f50f635d2a1ea47518a392451f2854b92823ceaf1345fb806099dd1a3b8a',
 'rust-toolchain-origin-proof/toolchain/bin/rustc':'4b5fa0c9e8728ad557ac46724cfeee63b8e5849dd3c3e93f9f21ff32967730df',
}
PHASES=('blood-list','normal')
def mem():return int(next(x.split()[1]for x in Path('/proc/meminfo').read_text().splitlines()if x.startswith('MemAvailable:')))*1024
def disk(root):return shutil.disk_usage(root).free
def verify_source(root,m):
    need(b.workspace_digest(root)==WORKSPACE and len(m['all_source_files'])==686,'exact prepared source map changed')
    for f,h in m['all_source_files'].items():b.pinned(root/b.u(f),h)
def toolpins(root,reader):
    need(reader.is_absolute() and reader.resolve(strict=True)==reader and b.sha_file(reader)==READER,'exact reader pin changed')
    return {**{str(root/f):h for f,h in PINS.items()if b.sha_file(root/f)==h},str(reader):READER}
def check_tools(root,reader):need(len(toolpins(root,reader))==len(PINS)+1,'exact tool SHA changed')
def env_for(R,out,phase):
    own=out/(phase+'-private');CL=R/'clang-dist/sysroot/usr/lib/llvm-19/bin/clang';MOLD=R/'clang-dist/sysroot/usr/bin/mold';STOCK=R/'blood-dist/toolchain/blood';RUST=R/'rust-toolchain-origin-proof/toolchain/bin/rustc';LLVM=R/'clang-dist/sysroot/usr/lib/x86_64-linux-gnu/libLLVM.so.19.1'
    return {'PATH':str(CL.parent)+':'+str(MOLD.parent)+':'+str(RUST.parent)+':'+str(STOCK.parent)+':/usr/bin:/bin','LC_ALL':'C','HOME':str(own/'home'),'TMPDIR':str(own/'tmp'),'BLOOD_ROOT':str(R/'blood'),'BLOOD_STD_STORE':'0','BLOOD_CACHE_DIR':str(own/'cache'),'BLOOD_PKG_CACHE':str(own/'pkgs'),'BLOOD_OFFLINE':'1','BLOOD_TOOLCHAIN':'local','BLOOD_TOOLCHAIN_AUTO':'0','BLOOD_JOBS':'1','BLOOD_THREADS':'1','BLOOD_QUERY_CACHE_MB':'128','BLOOD_CC':str(CL),'CC':str(CL),'BLOOD_DEV_CC':'clang','BLOOD_TEST_CC':'clang','BLOOD_USE_MOLD':'1','GIT_OPTIONAL_LOCKS':'0','BLOOD_NO_VERDICT_CACHE':'1','BLOOD_TEST_COHORT':'0','BLOOD_TEST_VM':'0','BLOOD_DEV_BACKEND':'llvm','BLOOD_LIBLLVM':str(LLVM),'LD_LIBRARY_PATH':str(R/'clang-dist/sysroot/usr/lib/x86_64-linux-gnu')+':'+str(R/'clang-dist/sysroot/usr/lib/llvm-19/lib'),'GIT_CONFIG_NOSYSTEM':'1','GIT_CONFIG_GLOBAL':'/dev/null','GIT_NO_REPLACE_OBJECTS':'1','GIT_NO_LAZY_FETCH':'1','GIT_ALLOW_PROTOCOL':'file','GIT_TERMINAL_PROMPT':'0'}
def args_for(root,out,phase,as_mib,reader):
    p=['/usr/bin/nice','-n','10','/usr/bin/prlimit','--as='+str(as_mib*1024**2),'--'];stock=root/'blood-dist/toolchain/blood';W=out/'workspace'
    if phase=='normal':return p+[str(reader),str(W),str(out/'normal-db'),'--batch',*FILES]
    orig=p+[str(stock),'test','--offline','--json','--no-color']
    if phase=='blood-list':return orig+['--list','--db',str(out/'blood-list-db'),TEST]
    need(phase=='blood-test','unknown authorized phase')
    return orig+['--engine','native','--db',str(out/'blood-test-db'),TEST]
def selected_list(q):
    need(q['ok']is True and q['listing']is True and q['listed']==q['picked']==1 and all(q[x]==0 for x in ('executed','cached','passed','failed','skipped','refused','omitted','exit_code')) and q['requested_engine']=='auto' and len(q['choices'])==1,'actual exact selection-only list failed')
    need(q['route']=='query-v2'and q['head']==q['evaluated'] and b.hash64(q['head'])and b.hash64(q['compiler_hash']) and not q['release']and not q['refusals']and not q['exclusions'],'actual pure list proof envelope differs')
    by={}
    for z in q['choices']:
        need(z['name']in TESTS and z['name']not in by and z['path']==TEST and z['tier']in ('','Pure','TargetPure')and z['process']is False and z['engine']==''and z['reason']=='Direct'and z['refusal']=='' and z['depth']==0 and z['cases']==0 and z['observation']is None and not z['cached']and not z['tape']and not z['fibers']and not z['widths'],'actual list selected unexpected test/process or effect tier')
        import re
        need(type(z['id'])is str and re.fullmatch('[0-9]+:[0-9]+',z['id']),'actual selected test ID invalid')
        by[z['name']]=z
    need(set(by)==set(TESTS),'actual selected test identity differs')
    return by
def verify_native(q,listed):
    choices=selected_list(listed);need(q['ok']is True and q['listing']is False and q['requested_engine']=='native' and q['picked']==q['executed']==q['passed']==1 and all(q[x]==0 for x in ('cached','failed','skipped','refused','omitted','listed','exit_code'))and len(q['choices'])==1,'actual uncached original selected one test did not pass')
    need(q['route']=='query-v2'and q['head']==q['evaluated']==listed['head']and q['compiler_hash']==listed['compiler_hash'] and q['target']==listed['target']and q['scope']==listed['scope'] and not q['release']and not q['refusals']and not q['exclusions'],'same exact native test source/head/target proof envelope differs')
    seen=set()
    for z in q['choices']:
        name=z['name'];need(name in choices and name not in seen and z['id']==choices[name]['id']and z['path']==TEST and z['tier']in ('Pure','TargetPure') and z['process']is False and z['engine']=='native' and z['cases']==1 and z['cached']is False and z['refusal']=='' and z['reason']=='Direct'and z['depth']==0 and z['first']==0 and not z['widths']and not z['tape']and not z['fibers']and not z['replay_passed'],'actual native test purity/identity mismatch')
        seen.add(name);obs=z['observation'];need(obs['engine']=='native'and obs['stop']=='Complete'and obs['ran']==1 and obs['budget_reached']is False and obs['stdout']==obs['stderr']=='','actual pure original test did not complete without output')
    need(seen==set(TESTS),'actual native test identity set differs')
    return {z['name']:{'id':z['id'],'tier':z['tier'],'actual_case_count':z['cases'],'actual_passed':True}for z in q['choices']}
def run(a,m,phase):
    R=a.root;out=a.out;W=out/'workspace';verify_source(a.original,m);verify_source(W,m);check_tools(R,a.reader)
    need(mem()>=int(6.5*2**30) and disk(R)>=6*2**30,'fresh actual resource preflight refusal')
    own=out/(phase+'-private');own.mkdir(mode=0o700)
    for k in ('home','tmp','cache','pkgs'):(own/k).mkdir(mode=0o700)
    need(not (out/(phase+'-db')).exists(),'private DB already exists')
    argv=args_for(R,out,phase,a.as_mib,a.reader);env=env_for(R,out,phase);command={'schema':1,'phase':phase,'argv':argv,'env':env,'cwd':str(W),'workspace_sha256':WORKSPACE,'prepared_sha256':PREPARED,'independent_source_review_sha256':SOURCE_PROOF,'tool_pins':toolpins(R,a.reader),'fresh_db_absent':True,'guards':{'as_mib':a.as_mib,'start_mem_bytes':int(6.5*2**30),'stop_mem_bytes':int(5.5*2**30),'start_disk_bytes':6*2**30,'stop_disk_bytes':5*2**30,'wall_s':a.wall_seconds},'runner_sha256':b.sha_file(Path(__file__).resolve()),'host_application_executed':False}
    csha=b.write(out/(phase+'.command.json'),command)
    start=time.monotonic();reason=None;code=None;proc=None
    s=out/(phase+'.stdout');e=out/(phase+'.stderr');pr=out/(phase+'.progress')
    try:
        with s.open('xb')as so,e.open('xb')as se,pr.open('x')as pg:
            proc=subprocess.Popen(argv,env=env,cwd=W,stdout=so,stderr=se,start_new_session=True)
            while proc.poll()is None:
                elapsed=time.monotonic()-start;ma=mem();d=disk(R);pg.write(json.dumps({'elapsed_s':elapsed,'mem_available':ma,'disk_free':d})+'\n');pg.flush()
                if ma<int(5.5*2**30) or d<5*2**30 or elapsed>=a.wall_seconds:
                    reason='memory_guard'if ma<int(5.5*2**30) else 'disk_guard'if d<5*2**30 else 'wall_guard';os.killpg(proc.pid,signal.SIGTERM)
                    try:proc.wait(timeout=3)
                    except subprocess.TimeoutExpired:os.killpg(proc.pid,signal.SIGKILL)
                    break
                time.sleep(.2)
            code=proc.wait()
    except BaseException:
        reason='runner_interrupted'
        if proc is not None and proc.poll()is None:
            os.killpg(proc.pid,signal.SIGTERM)
            try:proc.wait(timeout=3)
            except subprocess.TimeoutExpired:os.killpg(proc.pid,signal.SIGKILL);proc.wait()
        raise
    finally:
        drift=None
        try:verify_source(a.original,m);verify_source(W,m);check_tools(R,a.reader)
        except Exception as exc:drift=str(exc)
        row={'phase':phase,'actual_compiler_started':proc is not None,'exit_code':code,'guard':reason,'wall_s':time.monotonic()-start,'command_sha256':csha,'workspace_sha256':WORKSPACE,'source_and_tools_unchanged':drift is None,'drift':drift,
             'stdout_sha256':b.sha_file(s)if s.is_file()else None,'stderr_sha256':b.sha_file(e)if e.is_file()else None,'progress_sha256':b.sha_file(pr)if pr.is_file()else None,'stdout_bytes':s.stat().st_size if s.is_file()else 0,'host_application_executed':False,'selected_fixture_tests_executed':phase=='blood-test' and proc is not None}
        rsha=b.write(out/(phase+'.receipt.json'),row);print(phase,rsha,code,reason,row['wall_s'],flush=True)
    need(code==0 and reason is None and drift is None,'actual phase failed '+phase)
    return row
def main():
    ap=argparse.ArgumentParser()
    ap.add_argument('mode',choices=('facts','native'))
    for k in ('root','reader','original','prepared','source-proof','out'):ap.add_argument('--'+k,type=Path,required=True)
    ap.add_argument('--as-mib',type=int,default=1638);ap.add_argument('--wall-seconds',type=int,default=180)
    ap.add_argument('--static-gate',type=Path);ap.add_argument('--static-gate-sha')
    a=ap.parse_args();need(os.getenv('B2R_STARTUP_ACTUAL_GO')=='approved-'+a.mode+'-'+SOURCE_PROOF,'explicit exact serial scope authorization required')
    need(a.as_mib==1638 and a.wall_seconds==180,'unreviewed resource cap')
    m=b.decode(b.pinned(a.prepared,PREPARED));src=b.decode(b.pinned(a.source_proof,SOURCE_PROOF));need(src['workspace_sha256']==WORKSPACE and src['actual_assertion_count']==180,'prior independent exact source fixture review missing')
    verify_source(a.original,m);check_tools(a.root,a.reader)
    if a.mode=='facts':
        need(a.out.is_absolute()and a.out.parent.resolve(strict=True)==a.out.parent and not a.out.exists(),'fresh isolated startup output')
        a.out.mkdir(mode=0o700);shutil.copytree(a.original,a.out/'workspace',symlinks=False)
        verify_source(a.out/'workspace',m)
        row=run(a,m,'blood-list');listed=b.decode(b.pinned(a.out/'blood-list.stdout',row['stdout_sha256']));choices=selected_list(listed)
        normal=run(a,m,'normal')
        print('ACTUAL LIST AND NORMAL3 ready',normal['stdout_sha256'],{k:v['id']for k,v in choices.items()},flush=True)
    else:
        need(a.static_gate and b.hash64(a.static_gate_sha),'independent actual static gate required before native execution')
        g=b.decode(b.pinned(a.static_gate,a.static_gate_sha));need(g['schema']=='r3b-startup-actual-static-test-gate-v1'and g['accepted']is True and g['workspace_sha256']==WORKSPACE and g['source_review_sha256']==SOURCE_PROOF and g['compiler_or_test_executed_by_gate']is False and len(g['actual_static_budget_contracts'])==2 and all(x['actual_compiler_budget']=={'copies':None,'allocs':0,'steps':None,'runtime':False}for x in g['actual_static_budget_contracts']),'no accepted exact actual static test proof')
        need(g['list_sha256']==b.sha_file(a.out/'blood-list.stdout')and g['normal_raw_sha256']==b.sha_file(a.out/'normal.stdout'),'exact independently accepted source proof/report bytes changed')
        listed=b.decode(b.pinned(a.out/'blood-list.stdout',g['list_sha256']));choices=selected_list(listed)
        need({k:v['id']for k,v in choices.items()}==g['actual_selected_list_ids'],'actual independent source/list IDs differ')
        row=run(a,m,'blood-test');native=b.decode(b.pinned(a.out/'blood-test.stdout',row['stdout_sha256']));res=verify_native(native,listed)
        final={'schema':'r3b-original-startup-actual-native-test-v1','workspace_sha256':WORKSPACE,'source_review_sha256':SOURCE_PROOF,'actual_prior_static_gate_sha256':a.static_gate_sha,'actual_list_sha256':g['list_sha256'],'actual_normal_raw_sha256':g['normal_raw_sha256'],'actual_native_test_raw_sha256':row['stdout_sha256'],'actual_test_command_sha256':row['command_sha256'],'actual_original_selected_tests':res,'actual_passed':1,'actual_cached':0,'explicit_variants':9,'spotlight_modes':2,'authored_assertions':180,'actual_static_budget_contracts':g['actual_static_budget_contracts'],'runtime_allocator_measurement_claimed':False,'host_application_executed':False,'new_rust_execution_or_whole_application_claim':False}
        print('ACTUAL original native 1/1',b.write(a.out/'actual-original-native-result.json',final),res,flush=True)
if __name__=='__main__':main()
