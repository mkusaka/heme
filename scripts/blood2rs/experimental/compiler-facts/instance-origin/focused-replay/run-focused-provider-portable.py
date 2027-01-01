#!/usr/bin/env python3
"""Neutral tiny static fixture baseline/index/replay runner; independent proof required."""
from pathlib import Path
import argparse,hashlib,importlib.util,json,os,re,shlex,shutil,signal,stat,subprocess,sys,time
sys.dont_write_bytecode=True
E=Path(__file__).resolve().parent
PIN='c3b7430d145ebedb7248e0b92a86780d14c8c211'
PATCH='75abd518bb1f54d343ee9c707a00a54f62b82a324dbc7c239346310ca5c668b2'
MANIFEST='c5cda0333054112ee11f4b35fdaccb683c9c69ec2f7738133ccd2d67425e314e'
TOOLS=('988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10',
 '0a3c55936ac43954fbe4914e6e73b577ca9e35e75d89ef13d3e28c187f41ca1a','3523f50f635d2a1ea47518a392451f2854b92823ceaf1345fb806099dd1a3b8a')
FIXTURE={'package.blood':'35ee785f95ad9e54f357079080c7207d0a24862049a7b0084c9a14220f112041',
         'provide.blood':'7164d0d56d8106dd1505b5a43f961eb5a66379516889d91c9f285c0363686066'}
def need(ok,msg):
    if not ok:raise ValueError(msg)
def sha(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def cn(x):return json.dumps(x,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()
def hs(x):return hashlib.sha256(x).hexdigest()
def write(p,obj):
    with p.open('xb') as f:f.write(cn(obj)+b'\n')
def put(p,raw):
    with p.open('xb') as f:f.write(raw)
def pin(p,d):
    need(p.is_absolute() and p.resolve(strict=True)==p and stat.S_ISREG(p.lstat().st_mode) and
       isinstance(d,str) and re.fullmatch('[0-9a-f]{64}',d) and sha(p)==d,'exact regular pinned input')
    return p
def unique(pairs):
    r={}
    for k,v in pairs:
        need(k not in r,'duplicate JSON field');r[k]=v
    return r
def read(p):return json.loads(p.read_bytes(),object_pairs_hook=unique)
def prog(name,digest):
    p=pin(E/name,digest);s=importlib.util.spec_from_file_location(p.stem,p);m=importlib.util.module_from_spec(s);s.loader.exec_module(m);return m
def mem():return int(next(x.split()[1] for x in Path('/proc/meminfo').read_text().splitlines() if x.startswith('MemAvailable:')))*1024
def disk(root):return shutil.disk_usage(root).free
def git(where,*args):
    env={'PATH':'/usr/bin:/bin','LC_ALL':'C','HOME':'/nonexistent','GIT_CONFIG_NOSYSTEM':'1','GIT_CONFIG_GLOBAL':'/dev/null',
         'GIT_OPTIONAL_LOCKS':'0','GIT_NO_REPLACE_OBJECTS':'1','GIT_TERMINAL_PROMPT':'0','GIT_ALLOW_PROTOCOL':'file',
         'GIT_AUTHOR_NAME':'fixture','GIT_AUTHOR_EMAIL':'fixture@example.invalid','GIT_COMMITTER_NAME':'fixture','GIT_COMMITTER_EMAIL':'fixture@example.invalid',
         'GIT_AUTHOR_DATE':'2000-01-01T00:00:00Z','GIT_COMMITTER_DATE':'2000-01-01T00:00:00Z'}
    return subprocess.run(['/usr/bin/git','-C',str(where),*args],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,check=True).stdout
def check_fixture(w,p):
    need(p.manifest(w,skip_git=True)==FIXTURE and not git(w,'status','--porcelain=v1','--untracked-files=all') and
         not git(w,'remote'),'exact private synthetic checkout')
    return git(w,'rev-parse','HEAD').decode().strip()
def materialize(out,p):
    w=out/'workspace';w.mkdir()
    for n,d in FIXTURE.items():put(w/n,pin(E/'fixture'/n,d).read_bytes())
    git(w,'init','--quiet','--template=');git(w,'add','--all');git(w,'commit','--quiet','-m','tiny pure provider fixture')
    head=check_fixture(w,p)
    for n in ('home','cache','tmp','pkgs','objs'):(out/n).mkdir()
    need(not p.manifest(out/'pkgs') and not (out/'db').exists(),'fresh cache and DB')
    return w,head,p.manifest(w)
def check_build(b,reader_sha,p):
    need(b.is_absolute() and b.resolve(strict=True)==b,'canonical actual build directory')
    reader=pin(b/'blood-facts-origin-proof-o2',reader_sha)
    with reader.open('rb') as f:need(f.read(4)==b'\x7fELF','actual ELF required')
    pin(b/'candidate-full.patch',PATCH);m=read(pin(b/'source-manifest.json',MANIFEST))
    need(m['compiler_sha']==PIN and m['patch_sha256']==PATCH and len(m['files'])==3224 and p.manifest(b/'src',skip_git=True)==m['files'],'exact independent build source')
    for phase in ('load','check','build'):
        need((b/(phase+'.exit')).read_text().strip()=='0' and not (b/(phase+'.guard')).read_text().strip(),'clean official build phase')
    check=read(b/'check.log');need(check['ok'] is True and not check['diagnostics'],'actual type/Access proof')
    records=(b/'build-sha256.txt').read_text().splitlines()
    need(len(records)==2 and dict((l.split(maxsplit=1)[1].strip(),l.split(maxsplit=1)[0]) for l in records)=={str(reader):reader_sha,str(b/'candidate-full.patch'):PATCH},'actual build ELF receipt')
    entries=(b/'tools.sha256').read_text().splitlines();ds=[];paths=[]
    for item in entries:
        digest,path=item.split(maxsplit=1);pin(Path(path),digest);ds.append(digest);paths.append(path)
    need(len(entries)==3 and tuple(ds)==TOOLS,'exact reviewed official tools')
    command=shlex.split((b/'build.command').read_text())
    need(command==[paths[0],'build','--dev','--opt','2','--lto','off','--pgo','off','--offline','--db',str(b/'db'),'blood.drive.facts_main','-o',str(reader)],'actual build argv and flags')
    hashes={n:sha(b/n) for n in ('load.command','load.exit','load.guard','load.log','check.command','check.exit','check.guard','check.log',
       'build.command','build.exit','build.guard','build.log','build-sha256.txt','tools.sha256','source-boundary.txt')}
    return reader,hashes
def baseline_shape(report,workspace):
    # Expected tiny *transport* shape; independent body/CFG/Facts proof required.
    need(report['compiler_sha']==PIN and report['entry']=='app.main' and report['target']=='x86_64-unknown-linux-gnu' and
         report['source_files']==[{'file':'provide.blood','sha256':FIXTURE['provide.blood'],'bytes':172}],'actual tiny baseline source/target')
    l=report['link_products'];ins=report['instances']
    need(len(l)==len(ins)==2 and [x['row_index'] for x in l]==[0,1] and
         all(x['calls_status']=='ready' and x['source_file']=='provide.blood' and x['source_origin']=='local' and x['selected_source_def'] for x in l),'exact two complete Link products')
    keys=lambda x:(x['id_hi'],x['id_lo'],x['specialization'])
    need(len(set(map(keys,l)))==2 and set(map(keys,l))==set(map(keys,ins)) and
         {x['status'] for x in ins}=={'checked_plain','checked_layer_op'},'expected observed proof classes, not independent proof')
    return {keys(x):x for x in l}
def verified_run(d,phase,csha,rsha,rawsha,reader_sha,workspace,p):
    need(d.is_absolute() and d.resolve(strict=True)==d,'actual prior phase directory')
    c=read(pin(d/'command.json',csha));run=read(pin(d/'run.json',rsha));raw=pin(d/'raw.jsonl',rawsha)
    need(c['phase']==run['phase']==phase and c['reader_sha256']==run['reader_sha256']==reader_sha and
         c['adapter_patch_sha256']==run['adapter_patch_sha256']==PATCH and c['source_manifest_sha256']==run['source_manifest_sha256']==MANIFEST and
         c['workspace_sha256']==run['workspace_sha256']==workspace and c['source_files']==run['source_files_after']==FIXTURE and
         c['external_pkg_cache_before']==run['external_pkg_cache_after']=={} and c['fresh_db_absent'] is True and
         run['actual_compiler_started'] is True and run['exit_code']==0 and run['guard'] is None and
         run['command_sha256']==csha and run['raw_sha256']==rawsha and run['raw_bytes']==raw.stat().st_size and
         run['source_unchanged'] is True and run['external_pkg_cache_unchanged'] is True and run['tool_pins_unchanged'] is True and
         run['transport_accepted'] is True and run['host_executed'] is False and run['native_linked'] is False,'exact actual prior static run')
    need(c['cwd']==c['workspace_root']==str(d/'workspace') and check_fixture(d/'workspace',p)==c['git_head'] and not p.manifest(d/'pkgs'),'prior immutable fixture/cache')
    verb='--instances' if phase=='baseline' else '--instance-'+phase
    suffix=['provide.blood'] if phase=='baseline' else [str(d/'request.json')]
    need(c['argv']==['/usr/bin/prlimit','--as=1073741824','--',c['reader_path'],str(d/'workspace'),str(d/'db'),verb,'app.main',*suffix],
         'actual prior command scope')
    expected_env={'PATH':'/usr/bin:/bin','LC_ALL':'C','HOME':str(d/'home'),'XDG_CACHE_HOME':str(d/'cache'),'TMPDIR':str(d/'tmp'),
        'BLOOD_OFFLINE':'1','BLOOD_STD_STORE':'0','BLOOD_TOOLCHAIN':'local','BLOOD_TOOLCHAIN_AUTO':'0','BLOOD_JOBS':'1','BLOOD_THREADS':'1',
        'BLOOD_QUERY_CACHE_MB':'128','BLOOD_CACHE_DIR':str(d/'cache'),'BLOOD_PKG_CACHE':str(d/'pkgs'),'BLOOD_OBJ_CACHE':str(d/'objs'),
        'GIT_CONFIG_NOSYSTEM':'1','GIT_CONFIG_GLOBAL':'/dev/null','GIT_NO_REPLACE_OBJECTS':'1','GIT_OPTIONAL_LOCKS':'0','GIT_TERMINAL_PROMPT':'0','GIT_ALLOW_PROTOCOL':'file'}
    need(set(c['env'])==set(expected_env)|{'BLOOD_ROOT'} and all(c['env'][k]==v for k,v in expected_env.items()),'exact prior static environment')
    pin(Path(c['reader_path']),reader_sha)
    need(c['host_executed'] is False and c['native_linked'] is False and c['as_bytes']==1073741824 and
         c['start_mem_floor_bytes']>=int(6.5*2**30) and c['start_disk_floor_bytes']>=6*2**30 and
         c['stop_mem_bytes']>=int(5.5*2**30) and c['stop_disk_bytes']>=5*2**30 and c['wall_limit_s']<=90,'exact prior guard scope')
    return c,run,raw
def check_base_gate(g,args,workspace):
    need(g['schema']=='blood2rs-focused-provider-baseline-proof-v1' and g['accepted'] is True and g['actual_compiler_exit']==0 and
       g['guard'] is None and g['host_executed'] is False and g['native_linked'] is False and g['products']==2 and
       g['command_sha256']==args.prior_command_sha256 and g['run_receipt_sha256']==args.prior_run_sha256 and
       g['raw_sha256']==args.prior_raw_sha256 and g['workspace_sha256']==workspace and
       g['reader_sha256']==args.reader_sha256 and g['adapter_patch_sha256']==PATCH and g['source_manifest_sha256']==MANIFEST,'actual independent baseline gate pin')
    for k in ('all_actual_link_rows_verified','all_calls_pack_sha_recomputed','all_selected_storage_body_proofs_verified','actual_source_and_tool_pins_verified'):
        need(g[k] is True,'independent baseline proof missing '+k)
def main():
    a=argparse.ArgumentParser(description=__doc__)
    a.add_argument('phase',choices=['plan','baseline','index','replay'])
    a.add_argument('--build-dir',type=Path);a.add_argument('--reader-sha256');a.add_argument('--blood-source',type=Path);a.add_argument('--out',type=Path)
    a.add_argument('--prior-dir',type=Path);a.add_argument('--prior-gate',type=Path)
    for k in ('prior-command-sha256','prior-run-sha256','prior-raw-sha256','prior-gate-sha256'):a.add_argument('--'+k)
    x=a.parse_args()
    p=prog('make-exact-product-request.py','b9d98909a6d0f886ea3b7020b699fd9ceb6ca1791cf3c4f37921e032f80e6a91')
    q=prog('make-focused-replay-input.py','9c33e09173f2b486b0c9b5ec4d3a83919254ea4259a3847b559b8e72d71d171c')
    for n,d in FIXTURE.items():pin(E/'fixture'/n,d)
    pin(E/'compiler-v24-instance-r4b-admission-r4.patch',PATCH);pin(E/'r4b-admission-r4-full-source-manifest.json',MANIFEST)
    pin(E/'prepare-origin-candidate-source.py','b96ef638736e734dfbb269a269d6bfab973465b599d25d229512ab384e37389d')
    pin(E/'run-origin-o2-selfbuild.sh','95dcd6980ff4023720be418775f0eb01292997ec19865dc1de62093cf758b18d')
    workspace=hs(cn(FIXTURE))
    if x.phase=='plan':
        print(json.dumps({'pinned_source_inputs_verified':True,'fixture_workspace_sha256':workspace,'compiler_executed':False}));return
    need(x.out and x.build_dir and x.reader_sha256 and x.blood_source,'explicit actual local paths')
    need(os.getenv('B2R_PORTABLE_FOCUSED_GO')=='approved-'+x.phase+'-'+x.reader_sha256,'explicit actual phase GO')
    b=x.build_dir;r=x.blood_source;out=x.out
    need(r.is_absolute() and r.resolve(strict=True)==r and git(r,'rev-parse','HEAD').decode().strip()==PIN and
         not git(r,'status','--porcelain=v1','--untracked-files=all'),'exact clean official Blood source')
    need(out.is_absolute() and out.parent.resolve(strict=True)==out.parent and not out.exists() and
         not any(out.is_relative_to(z) or z.is_relative_to(out) for z in (b,r,E)),'fresh private phase output outside inputs')
    # Never write phase outputs into an existing caller Git worktree.
    try:git(out.parent,'rev-parse','--show-toplevel')
    except subprocess.CalledProcessError as e:need(b'not a git repository' in e.stderr,'could not prove output outside Git checkout')
    else:raise ValueError('output parent inside Git checkout')
    reader,build_records=check_build(b,x.reader_sha256,p)
    request=None;witness=None;prior=None;idx_shape=None;bindings={}
    if x.phase!='baseline':
        need(all((x.prior_dir,x.prior_gate,x.prior_command_sha256,x.prior_run_sha256,x.prior_raw_sha256,x.prior_gate_sha256)),'prior actual independently accepted run+receipt pins required')
        d=x.prior_dir
        c,run,raw=verified_run(d,'baseline' if x.phase=='index' else 'index',x.prior_command_sha256,x.prior_run_sha256,x.prior_raw_sha256,x.reader_sha256,workspace,p)
        g=read(pin(x.prior_gate,x.prior_gate_sha256))
        bindings={'prior_command_sha256':x.prior_command_sha256,'prior_run_sha256':x.prior_run_sha256,'prior_raw_sha256':x.prior_raw_sha256,'prior_independent_gate_sha256':x.prior_gate_sha256}
        if x.phase=='index':
            check_base_gate(g,x,workspace);prior=read(raw);loc=baseline_shape(prior,workspace)
            request=p.request_for_keys(prior,{'workspace_sha256':workspace,'frozen_source_files':FIXTURE,'frozen_cache_files':{}},loc,list(loc),x.prior_gate_sha256,d/'workspace',d/'pkgs')
        else:
            need(g['run_receipt_sha256']==x.prior_run_sha256 and g['reader_sha256']==x.reader_sha256 and
                 g['adapter_patch_sha256']==PATCH and g['source_manifest_sha256']==MANIFEST,'independent actual index pins')
            idx_shape=q.shape(raw.read_bytes());old_request=read(pin(d/'request.json',c['request_sha256']))
            request={**old_request,'baseline_link_receipt_sha256':x.prior_gate_sha256}
            witness=q.make_input(raw.read_bytes(),g,x.prior_gate_sha256,request)
            prior=idx_shape[0]['report']
    need(mem()>=int(6.5*2**30) and disk(out.parent)>=6*2**30,'opening resource guard')
    out.mkdir(mode=0o700);w,head,full=materialize(out,p)
    env={'PATH':'/usr/bin:/bin','LC_ALL':'C','HOME':str(out/'home'),'XDG_CACHE_HOME':str(out/'cache'),'TMPDIR':str(out/'tmp'),
         'BLOOD_ROOT':str(r),'BLOOD_OFFLINE':'1','BLOOD_STD_STORE':'0','BLOOD_TOOLCHAIN':'local','BLOOD_TOOLCHAIN_AUTO':'0',
         'BLOOD_JOBS':'1','BLOOD_THREADS':'1','BLOOD_QUERY_CACHE_MB':'128','BLOOD_CACHE_DIR':str(out/'cache'),
         'BLOOD_PKG_CACHE':str(out/'pkgs'),'BLOOD_OBJ_CACHE':str(out/'objs'),'GIT_CONFIG_NOSYSTEM':'1','GIT_CONFIG_GLOBAL':'/dev/null',
         'GIT_NO_REPLACE_OBJECTS':'1','GIT_OPTIONAL_LOCKS':'0','GIT_TERMINAL_PROMPT':'0','GIT_ALLOW_PROTOCOL':'file'}
    verb='--instances' if x.phase=='baseline' else '--instance-'+x.phase
    argv=['/usr/bin/prlimit','--as=1073741824','--',str(reader),str(w),str(out/'db'),verb,'app.main']
    request_sha=None
    if request is None:argv.append('provide.blood')
    else:
        put(out/'request.json',p.encode(request));request_sha=sha(out/'request.json');argv.append(str(out/'request.json'))
    if witness is not None:
        put(out/'replay-witness.json',witness);bindings['replay_input_sha256']=sha(out/'replay-witness.json');argv.append(str(out/'replay-witness.json'))
    command={'schema':1,'phase':x.phase,'argv':argv,'cwd':str(w),'env':env,'workspace_root':str(w),'workspace_sha256':workspace,
      'source_files':FIXTURE,'external_pkg_cache_before':{},'reader_sha256':x.reader_sha256,'adapter_patch_sha256':PATCH,'source_manifest_sha256':MANIFEST,
      'build_records':build_records,'compiler_sha':PIN,'reader_path':str(reader),'request_sha256':request_sha,'fresh_db_absent':True,'git_head':head,
      'as_bytes':1073741824,'start_mem_floor_bytes':int(6.5*2**30),'start_disk_floor_bytes':6*2**30,'stop_mem_bytes':int(5.5*2**30),
      'stop_disk_bytes':5*2**30,'wall_limit_s':90,'start_mem_bytes':mem(),'start_disk_bytes':disk(out),'bindings':bindings,'host_executed':False,'native_linked':False}
    write(out/'command.json',command)
    raw=out/'raw.jsonl';err=out/'stderr.log';progpath=out/'progress.jsonl'
    rc=None;guard=None;elapsed=0.0;started=False;failures=[];transport=False
    try:
        with raw.open('xb') as stdout,err.open('xb') as stderr,progpath.open('x') as log:
            if mem()<command['start_mem_floor_bytes'] or disk(out)<command['start_disk_floor_bytes']:guard='preflight_resource_refusal'
            else:
                t=time.monotonic();proc=subprocess.Popen(argv,cwd=w,env=env,stdout=stdout,stderr=stderr,start_new_session=True);started=True
                try:
                    while proc.poll() is None:
                        m,di,dt=mem(),disk(out),time.monotonic()-t
                        log.write(json.dumps({'elapsed_s':dt,'mem_available_bytes':m,'disk_free_bytes':di})+'\n');log.flush()
                        if m<command['stop_mem_bytes'] or di<command['stop_disk_bytes'] or dt>=90:
                            guard='memory_guard' if m<command['stop_mem_bytes'] else 'disk_guard' if di<command['stop_disk_bytes'] else 'wall_guard'
                            os.killpg(proc.pid,signal.SIGTERM)
                            try:proc.wait(timeout=3)
                            except subprocess.TimeoutExpired:os.killpg(proc.pid,signal.SIGKILL)
                            break
                        time.sleep(.1)
                except BaseException:
                    guard='interrupted';os.killpg(proc.pid,signal.SIGTERM)
                    try:proc.wait(timeout=3)
                    except subprocess.TimeoutExpired:os.killpg(proc.pid,signal.SIGKILL)
                    raise
                finally:rc=proc.wait();elapsed=time.monotonic()-t
        if rc==0 and guard is None:
            if x.phase=='baseline':baseline_shape(read(raw),workspace)
            elif x.phase=='index':
                report,meta,prows,parents,footer,keys=q.shape(raw.read_bytes())
                p.gate_transport(report,request,request_sha,prior)
                need(report['report']['selected_source_defs']==prior['selected_source_defs'] and report['report']['instances']==prior['instances'] and
                     footer['products']==2 and footer['specialized']==1 and len(parents)==1 and meta['workspace_sha256']==workspace,'exact previous body/Link transport')
            else:
                got=read(raw);report,meta,prows,parents,footer,keys=idx_shape
                need(got['schema']==1 and got['proof_scope']=='product_replay_against_prior_static_link' and got['same_capture'] is True and
                     got['whole_link_observed'] is False and got['prior_index_receipt_sha256']==x.prior_gate_sha256 and
                     got['prior_index_stream_sha256']==x.prior_raw_sha256 and got['request_sha256']==request_sha and
                     got['replay_input_sha256']==bindings['replay_input_sha256'] and got['host_executed'] is False and got['native_linked'] is False and
                     got['source_files']==request['files'] and got['source_storage']==report['source_storage'],'same capture replay actual receipt')
                expected={z['row_index']:z for z in prows};old={p.identity(z):z for z in prior['instances']};seen=set()
                need(len(got['observations'])==2,'actual two replay observations')
                for o in got['observations']:
                    i=o['row_index'];need(i in expected and i not in seen,'exact replay row');seen.add(i);v=expected[i]
                    need(all(o[k]==v[k] for k in ('base_checked_sha256','checked_unit_sha256','body_sha256','calls_sha256','projection_sha256')) and
                         all(o[k] is True for k in ('checked_raw_equal','body_raw_equal','projection_raw_equal')) and o['actual_dev_row_hex']==v['dev_row_hex'] and
                         o['instance']==old[p.identity(o['instance'])],'old actual body/projection transport parity')
            transport=True
    except BaseException as e:failures.append(str(e))
    source_after={};pkg_after={};source_ok=False;pkg_ok=False;tools_ok=False
    try:
        source_after=p.manifest(w,skip_git=True);pkg_after=p.manifest(out/'pkgs')
        source_ok=source_after==FIXTURE and p.manifest(w)==full and check_fixture(w,p)==head
        pkg_ok=not pkg_after
        _,records_after=check_build(b,x.reader_sha256,p);tools_ok=(records_after==build_records and git(r,'rev-parse','HEAD').decode().strip()==PIN and not git(r,'status','--porcelain=v1','--untracked-files=all'))
        need(source_ok and pkg_ok and tools_ok,'post source/cache/tool identity')
        if request is not None:pin(out/'request.json',request_sha)
        if witness is not None:pin(out/'replay-witness.json',bindings['replay_input_sha256'])
        if x.phase!='baseline':
            verified_run(x.prior_dir,'baseline' if x.phase=='index' else 'index',x.prior_command_sha256,x.prior_run_sha256,x.prior_raw_sha256,x.reader_sha256,workspace,p)
            pin(x.prior_gate,x.prior_gate_sha256)
    except BaseException as e:failures.append(str(e))
    run={'schema':1,'phase':x.phase,'command_sha256':sha(out/'command.json'),'actual_compiler_started':started,'exit_code':rc,'guard':guard,'wall_s':elapsed,
      'raw_sha256':sha(raw) if raw.is_file() else None,'raw_bytes':raw.stat().st_size if raw.is_file() else 0,'stderr_sha256':sha(err) if err.is_file() else None,
      'progress_sha256':sha(progpath) if progpath.is_file() else None,'source_unchanged':source_ok,'source_files_after':source_after,
      'external_pkg_cache_unchanged':pkg_ok,'external_pkg_cache_after':pkg_after,'tool_pins_unchanged':tools_ok,'reader_sha256':x.reader_sha256,
      'adapter_patch_sha256':PATCH,'source_manifest_sha256':MANIFEST,'request_sha256':request_sha,'workspace_sha256':workspace,
      'transport_accepted':transport and rc==0 and guard is None and not failures and source_ok and pkg_ok and tools_ok,'transport_refusals':failures,
      'independent_semantic_gate_supplied':False,'prior_independent_gate_supplied':x.phase!='baseline','host_executed':False,'native_linked':False,'app_conversion_claim':False}
    write(out/'run.json',run)
    print(json.dumps({'run_sha256':sha(out/'run.json'),'raw_sha256':run['raw_sha256'],'transport_accepted':run['transport_accepted']}))
    if not run['transport_accepted']:raise SystemExit(1)
if __name__=='__main__':main()
