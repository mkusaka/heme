#!/usr/bin/env python3
"""Fresh tuned-consumer giant frontier replay, without repeating the separately observed baseline. No app/test execution, no artifacts or raw logs published."""
from pathlib import Path,PurePosixPath
import argparse,collections,gc,hashlib,json,os,platform,re,resource,shutil,signal,subprocess,sys,tarfile,time,tomllib
PIN='c3b7430d145ebedb7248e0b92a86780d14c8c211'
SW='2398cb866bc79787ecbebb255540b96c3591e1c4'
HEME='4cbade357455a18c86b057c0fa2fea1ef60da714490f77e6b3a64a2ca77f3692'
WORKSPACE='913dcb55782987d8e1cbff91fbcaffc08ad74278b19132eeb3770b427a60128e'
WORKMAP='73dbbf52416e8f6acbb827324faffa14a0c6ab70060a25ae6fdbb9225ae15df2'
ORIGINALMAP='7c594dcaa7b71184742ca0735d21971201ea95d822044c8f080f60bfc4d76045'
STDMAP='808c6178e9d153192f8aa32083f98521ce89eb4e46e9c032815d290399eb29f7'
LOCK='e0fa796c0cc0ad9cc6cf2960daabc284f2b19b4cb06f86d9424d8c8af159bcd5'
CARGO_LOCK='f85324b887584fc598dbcc410e9940450d3419cdcadd763b2102219799199aae'
R3_PATCH='9a2570bde73ab293277830556fc6fc72128b5374aff181e5de52da0ec1968d07'
R3_MAN='097edc46660b807b398cd1240d38b972e11c57d1216cdcf2dca83f95a52e0cb8'
SCOPE={
'exec_hot_tc':{'file':'libs/bwasm/exec_hot_tc.blood','source':'5bb31bb686d0bc3c3a2977d65b20584306bc3f64a73937b97693c5c01831563a','raw':'35643eedd833b409de0119e08c66d2bc247f882245c609eb99d7bd092ed5fc3a','syntax':'bfa3659d2cabb22e6e71eab9c09a6554a98cb909e456ac6de3f26b94f682aa84','rows':135},
'exec_tc':{'file':'libs/bwasm/exec_tc.blood','source':'dd835fb7d405065bb0851c9551fc8096d5f871004715ef371b80f6ca8dd2ba8b','raw':'2d00c1beb837ad8d0c40116e73f18abcad7992dc37864658dbdec7e26ef111f8','syntax':'1b7d833a6046f21b31b248e7c45017c25339a73a3e8abc9aad25a36eb302a5a2','rows':136}}
M=1024**2
# Official dated Rust release pins, not a fallback to a different compiler.
RUST_VERSION='1.100.1'
RUST_TARGET='x86_64-unknown-linux-gnu'
RUST_DATE='2026-11-27'
RUST_DIST='https://static.rust-lang.org/dist/'
RUST_MANIFEST_SHA='5b7037aed7436905b9c8ebc5af92554df9e045408a294a8f08f216ff7687d273'
RUST_TREE_SHA='92b56b8163dd68543af22265c4df14f56b897605dd8661aa2de87c0497f1e991'
RUSTC_SHA='4b5fa0c9e8728ad557ac46724cfeee63b8e5849dd3c3e93f9f21ff32967730df'
CARGO_SHA='f5feea24962b670205ff7e8d9d465e4a2444f8e5b741beb063d3060d09c40f7f'
RUST_COMPONENTS={
 'rustc':('rustc','e8e8f0a79da23a7526aea34f2da59e96ea8f51e4ef5e5a3831f71f41e63a495e',84930740,40,422519205),
 'cargo':('cargo','f0a81f7ea2e3238e85fadb3b9f5bc03111ed368697a04dd350567f6ed836d638',10932160,44,36601975),
 'rust-std':('rust-std-'+RUST_TARGET,'27c6ff8ce7d6a968dc98c74e0c214a92a1e7b61d7c2b027189040bc649a4bdc1',31378852,63,168116084)}
def need(ok,phase):
 if not ok:raise RuntimeError(phase)
def sha(p):
 with Path(p).open('rb')as f:return hashlib.file_digest(f,'sha256').hexdigest()
def objsha(x):return hashlib.sha256(json.dumps(x,sort_keys=True,separators=(',',':'),ensure_ascii=True).encode()).hexdigest()
def load(p):return json.loads(Path(p).read_bytes())
def dump(p,x):
 with Path(p).open('x',encoding='utf8')as f:json.dump(x,f,sort_keys=True,separators=(',',':'),ensure_ascii=False);f.write('\n')
def say(x):print('B2R_CI_RESULT '+json.dumps(x,sort_keys=True,separators=(',',':'),ensure_ascii=True),flush=True)
def mem():
 return next(int(x.split()[1])*1024 for x in Path('/proc/meminfo').read_text().splitlines()if x.startswith('MemAvailable:'))
def fmap(p,exclude_git=True):
 out={}
 for q in sorted(Path(p).rglob('*')):
  rel=q.relative_to(p)
  if exclude_git and rel.parts[0]=='.git':continue
  need(not q.is_symlink(),'source_map_symlink')
  if q.is_file():out[rel.as_posix()]=sha(q)
  else:need(q.is_dir(),'source_map_nonregular')
 return out
def base_env(root):
 home=root/'home';tmp=root/'tmp';home.mkdir();tmp.mkdir()
 return {'PATH':os.environ['PATH'],'HOME':str(home),'TMPDIR':str(tmp),'LC_ALL':'C','LANG':'C.UTF-8','TZ':'UTC','GIT_CONFIG_NOSYSTEM':'1','GIT_CONFIG_GLOBAL':'/dev/null','GIT_TERMINAL_PROMPT':'0','GIT_ALLOW_PROTOCOL':'https:file','BLOOD_TOOLCHAIN':'local','BLOOD_TOOLCHAIN_AUTO':'0','BLOOD_OFFLINE':'1','BLOOD_JOBS':'1','BLOOD_THREADS':'1','BLOOD_QUERY_CACHE_MB':'128'}
def phase(root,name,argv,env,cwd,seconds=600,as_mib=None,start_ram=2048,stop_ram=1536,disk_floor=3072,stdout_path=None):
 out=stdout_path or root/(name+'.stdout');err=root/(name+'.stderr');rec={'phase':name,'launched':False,'as_mib':as_mib,'start_mem_available_bytes':mem(),'start_disk_bytes':shutil.disk_usage(root).free}
 if mem()<start_ram*M or shutil.disk_usage(root).free<disk_floor*M:
  rec['guard']='preflight_resource';say(rec);return rec
 cmd=[str(x)for x in argv]
 if as_mib:cmd=['/usr/bin/prlimit',f'--as={as_mib*M}','--',*cmd]
 t=time.monotonic();guard=None;peak=0
 with out.open('xb')as fo,err.open('xb')as fe:
  proc=subprocess.Popen(cmd,cwd=str(cwd),env=env,stdout=fo,stderr=fe,stdin=subprocess.DEVNULL,start_new_session=True)
  rec['launched']=True
  try:
   while proc.poll()is None:
    try:
     rss=next(int(l.split()[1])*1024 for l in Path(f'/proc/{proc.pid}/status').read_text().splitlines()if l.startswith('VmRSS:'));peak=max(peak,rss)
    except (OSError,StopIteration,ValueError):pass
    if time.monotonic()-t>seconds:guard='time'
    elif mem()<stop_ram*M:guard='memory'
    elif shutil.disk_usage(root).free<disk_floor*M:guard='disk'
    if guard:
     try:os.killpg(proc.pid,signal.SIGTERM)
     except ProcessLookupError:pass
     try:proc.wait(timeout=10)
     except subprocess.TimeoutExpired:
      try:os.killpg(proc.pid,signal.SIGKILL)
      except ProcessLookupError:pass
      proc.wait()
     break
    time.sleep(.5)
  except BaseException:
   try:os.killpg(proc.pid,signal.SIGTERM)
   except ProcessLookupError:pass
   try:proc.wait(timeout=15)
   except subprocess.TimeoutExpired:
    try:os.killpg(proc.pid,signal.SIGKILL)
    except ProcessLookupError:pass
    proc.wait()
   raise
 rc=proc.wait()
 rec.update(exit_code=rc,exit_signal=-rc if rc<0 else None,guard=guard,wall_seconds=round(time.monotonic()-t,3),sampled_main_rss_peak_bytes=peak,stdout_sha256=sha(out),stderr_sha256=sha(err),stdout_bytes=out.stat().st_size,stderr_bytes=err.stat().st_size)
 # Only fixed safe categories, no raw source, diagnostics, logs or binary bytes.
 with err.open('rb')as f:first=f.readline(1024)
 rec['arena_trap_exact_first_line']=first.rstrip()==b'blood trap: arena_out_of_memory in std.buf.reserve at std/vec.blood:42'
 rec['arena_out_of_memory_reported']=first.startswith(b'blood trap: arena_out_of_memory in ')
 say(rec);return rec
def ok(r,phase_name):need(r.get('exit_code')==0 and r.get('guard')is None,phase_name)
def download(root,name,url,pin,env):
 p=root/name
 ok(phase(root,'download-'+name,['curl','--fail','--location','--silent','--show-error','--retry','2','--max-time','300','-o',p,url],env,root,400), 'download_'+name)
 need(sha(p)==pin,'download_sha_'+name);return p
def extract_rust_payload(archive,prefix,stem,component,expected_count,expected_bytes):
 # No installer scripts, archive links, manifest traversal, or system mutations.
 # The caller checks the entire exact official archive before and after extraction.
 need(prefix.resolve()==prefix and prefix.is_dir() and not prefix.is_symlink(),'exact_private_rust_prefix')
 seen=set();total=0
 with tarfile.open(archive,mode='r|xz') as z:
  for member in z:
   path=PurePosixPath(member.name)
   need(not path.is_absolute() and '..' not in path.parts and path.parts and path.parts[0]==stem,'exact_rust_archive_member_path')
   if len(path.parts)<3 or path.parts[1]!=component:continue
   rel=PurePosixPath(*path.parts[2:])
   if rel.as_posix()=='manifest.in':
    need(member.isfile(),'regular_rust_component_manifest');continue
   q=prefix.joinpath(*rel.parts)
   need(q.is_relative_to(prefix) and q.resolve()==q and not q.is_symlink(),'exact_rust_payload_path')
   if member.isdir():
    q.mkdir(parents=True,exist_ok=True);continue
   need(member.isfile() and not member.issym() and not member.islnk() and rel not in seen and not q.exists(),'unique_regular_rust_payload')
   need(len(seen)<expected_count and total+member.size<=expected_bytes,'bounded_rust_component_payload')
   q.parent.mkdir(parents=True,exist_ok=True)
   with z.extractfile(member) as r,q.open('xb') as w:shutil.copyfileobj(r,w,1024*1024)
   need(q.stat().st_size==member.size,'exact_rust_payload_file_size')
   q.chmod(member.mode&0o777)
   seen.add(rel);total+=member.size
 need(len(seen)==expected_count and total==expected_bytes,'exact_rust_component_population')
def rust_component(a):
 component,pin,compressed,count,size=RUST_COMPONENTS[a.component]
 stem=a.component+'-'+RUST_VERSION+'-'+RUST_TARGET
 need(a.prefix.parent==a.archive.parent and a.prefix.name=='official-rust','exact_rust_component_sibling_prefix')
 need(a.archive.name==stem+'.tar.xz' and a.archive.resolve()==a.archive and a.archive.is_file() and not a.archive.is_symlink() and a.archive.stat().st_size==compressed and sha(a.archive)==pin,'exact_rust_component_archive')
 extract_rust_payload(a.archive,a.prefix,stem,component,count,size)
 need(sha(a.archive)==pin,'unchanged_rust_component_archive')
 say({'phase':'official_rust_component_payload','component':a.component,'regular_files':count,'payload_bytes':size,'archive_sha256':pin})
def rust_tree(prefix):
 files={p:{'sha256':digest,'size':(prefix/p).stat().st_size} for p,digest in fmap(prefix,exclude_git=False).items()}
 need(len(files)==147 and sum(v['size']for v in files.values())==627237264 and objsha(files)==RUST_TREE_SHA,'exact_rust_installed_tree')
 return objsha(files)
def setup_exact_rust(root,env):
 # Authenticate the fixed channel manifest and all three official component
 # archives first. We deliberately do not ask rustup to choose/install anything.
 manifest=download(root,'channel-rust-'+RUST_VERSION+'.toml',RUST_DIST+'channel-rust-'+RUST_VERSION+'.toml',RUST_MANIFEST_SHA,env)
 m=tomllib.loads(manifest.read_text());need(m.get('date')==RUST_DATE,'exact_rust_manifest_date')
 prefix=root/'official-rust';prefix.mkdir()
 for name,(component,pin,compressed,count,size) in RUST_COMPONENTS.items():
  archive_name=name+'-'+RUST_VERSION+'-'+RUST_TARGET+'.tar.xz';url=RUST_DIST+RUST_DATE+'/'+archive_name
  target=m['pkg'][name]['target'][RUST_TARGET]
  need(target.get('available')is True and target.get('xz_url')==url and target.get('xz_hash')==pin,'exact_rust_manifest_component_pin')
  archive=download(root,archive_name,url,pin,env);need(archive.stat().st_size==compressed,'exact_rust_component_compressed_bytes')
  ok(phase(root,'extract-official-'+name,[sys.executable,'-B',Path(__file__).resolve(),'rust-component','--component',name,'--archive',archive,'--prefix',prefix],env,root,300,as_mib=1024,start_ram=3072,stop_ram=2048,disk_floor=4096),'extract_official_rust_component')
 installed=rust_tree(prefix)
 rustc=prefix/'bin/rustc';cargo=prefix/'bin/cargo'
 need(sha(rustc)==RUSTC_SHA and sha(cargo)==CARGO_SHA and os.access(rustc,os.X_OK) and os.access(cargo,os.X_OK),'exact_rust_executables')
 rust_env={k:env[k]for k in ('HOME','TMPDIR','LC_ALL','LANG','TZ','GIT_CONFIG_NOSYSTEM','GIT_CONFIG_GLOBAL','GIT_TERMINAL_PROMPT','GIT_ALLOW_PROTOCOL')}
 rust_env.update(PATH=str(prefix/'bin')+':/usr/bin:/bin',LD_LIBRARY_PATH=str(prefix/'lib'),CARGO_HOME=str(root/'cargo'),CARGO_BUILD_JOBS='1',RUSTC=str(rustc),CARGO_TARGET_DIR=str(root/'rust-target'))
 for name,path in [('rustc',rustc),('cargo',cargo),('rust-driver',prefix/'lib/librustc_driver-4f6ebaf8368ebbbd.so'),('rust-llvm',prefix/'lib/libLLVM.so.23.1-rust-1.100.1-stable')]:
  result=phase(root,'ldd-official-'+name,['ldd',path],rust_env,root,30)
  ok(result,'official_rust_host_dependency_check')
  need(b'not found' not in (root/('ldd-official-'+name+'.stdout')).read_bytes(),'official_rust_host_dependency_missing')
 for name,args,expect in [('rustc-version',[rustc,'-Vv'],'rustc 1.100.1 (20ddd0171 2026-11-25)'),('cargo-version',[cargo,'-V'],'cargo 1.100.1 (3acc79c0c 2026-11-05)'),('rustc-sysroot',[rustc,'--print','sysroot'],str(prefix)),('rustc-target-libdir',[rustc,'--print','target-libdir','--target',RUST_TARGET],str(prefix/'lib/rustlib'/RUST_TARGET/'lib'))]:
  ok(phase(root,'official-'+name,args,rust_env,root,60,as_mib=1536),'official_rust_probe')
  need((root/('official-'+name+'.stdout')).read_text().splitlines()[0]==expect,'exact_official_rust_version_or_sysroot')
 probe=root/'official-rust-compile-probe.rs';probe.write_text('pub const B2R_CI_PROBE: u64 = 7;\n');out=root/'official-rust-compile-probe.rlib'
 ok(phase(root,'official-rust-compile-probe',[rustc,'--edition=2024','--crate-type','lib','--emit=link','--crate-name','b2r_ci_probe',probe,'-o',out],rust_env,root,60,as_mib=1536,start_ram=3072,stop_ram=2048,disk_floor=4096),'official_rust_compile_probe')
 need(actual_rlib(out) and rust_tree(prefix)==installed,'official_rust_probe_artifact_and_tree')
 say({'phase':'official_rust_toolchain_accepted','version':RUST_VERSION,'target':RUST_TARGET,'actual_tree_sha256':installed,'actual_rustc_sha256':sha(rustc),'actual_cargo_sha256':sha(cargo),'actual_compile_only_probe':True,'no_application_or_test_execution':True})
 return rust_env,rustc,cargo,prefix,installed
def git_capture(root,name,args,env,cwd):ok(phase(root,name,['git',*args],env,cwd,300),name);return (root/(name+'.stdout')).read_text().strip()
def verify_map(root,want,count):
 m=fmap(root);need(len(m)==count and objsha(m)==want,'exact_source_map');return m
def v1_audit_projection(j):
 need(set(j)==set(['abstract_emission_ok', 'abstract_template_declarations', 'all_declarations', 'diagnostics', 'emission_ok', 'emitted', 'heap_counter_tests', 'requested_roots', 'runtime_crates', 'rust_verified', 'schema', 'selected', 'semantic_exporter_sha256', 'source_files', 'syntax_exporter_sha256', 'test_budgets', 'workspace_sha256']),'exact_v1_audit_projection_schema')
 return objsha({k:v for k,v in j.items()if k not in ('semantic_exporter_sha256','syntax_exporter_sha256')})
def audit_context_gate(j,stage,relative,workspace_sha,semantic_sha,syntax_sha,requested,full=False):
 catalog={x['canonical']:x for x in stage};order=[x['canonical']for x in stage]
 need(len(catalog)==len(stage),'unique_exact_stage_canonical_roots')
 need(j.get('schema')==1 and j.get('workspace_sha256')==workspace_sha and j.get('semantic_exporter_sha256')==semantic_sha and j.get('syntax_exporter_sha256')==syntax_sha and j.get('source_files')==1 and j.get('all_declarations')==len(stage),'exact_audit_world_and_source_count')
 need(j.get('requested_roots')==requested and len(requested)==len(set(requested)) and set(requested)<=set(catalog),'exact_audit_requested_order')
 selected=j.get('selected');emitted=j.get('emitted');ds=j.get('diagnostics')
 need(isinstance(selected,list)and isinstance(emitted,list)and isinstance(ds,list)and len(selected)==len(set(selected))and len(emitted)==len(set(emitted))and set(emitted)<=set(selected)<=set(catalog),'exact_audit_unique_stage_selection')
 need(j.get('rust_verified')is False and isinstance(j.get('abstract_template_declarations'),list)and isinstance(j.get('emission_ok'),bool)and isinstance(j.get('abstract_emission_ok'),bool),'exact_audit_not_rust_or_abstract_claim')
 need(isinstance(j.get('runtime_crates'),list)and all(isinstance(x,str)for x in j['runtime_crates'])and len(set(j['runtime_crates']))==len(j['runtime_crates']),'exact_runtime_crates_shape')
 if not full:return None
 need(requested==order and set(selected)==set(catalog)and j['abstract_template_declarations']==[]and j['abstract_emission_ok']is False,'full_original_unique_root_catalog')
 own=set()
 for d in ds:
  item=d.get('item');q=catalog.get(item);a=d.get('start');b=d.get('end')
  need(q is not None and d.get('file')==relative and type(a)is int and type(b)is int and q['start']<=a<=b<=q['end']and isinstance(d.get('reason'),str),'exact_own_diagnostic_source_span')
  own.add(item)
 need(not own&set(emitted) and own|set(emitted)==set(catalog),'exact_full_emitted_refused_identity_partition')
 return len(own)
def runtime_snapshot(repo):
 expected='8ca66e6cbd03b9b89888f2d336ea4f405c47501a55eba11be07362236aed57aa'
 def regular(p):
  need(p.is_file()and not p.is_symlink()and p.resolve()==p,'exact_regular_runtime_source')
  return p
 rows={p:sha(regular(repo/p))for p in ('Cargo.toml','Cargo.lock')}
 for k in ('heme-rt','heme-math','heme-alloc','heme-blake3','heme-simd'):
  for r,dirs,files in os.walk(repo/'crates'/k,followlinks=False):
   dirs[:]=[d for d in dirs if d not in ('target','.git','__pycache__')]
   for d in dirs:need(not (Path(r)/d).is_symlink(),'runtime_directory_not_symlink')
   for n in files:
    p=regular(Path(r)/n);rows[p.relative_to(repo).as_posix()]=sha(p)
 digest=hashlib.sha256(json.dumps(rows,sort_keys=True,separators=(',',':'),ensure_ascii=False).encode()).hexdigest()
 need(digest==expected and rows['Cargo.lock']==CARGO_LOCK,'exact_runtime_source_and_lock')
 return digest
def generated_rust_prefix(p):
 if not p.is_file()or p.is_symlink()or p.stat().st_size==0:return False
 with p.open('rb')as f:
  return f.readline()==b'// Blood-native blood2rs output; compiler-checked source, supported subset.\n' and f.readline()==b'#![forbid(unsafe_code)]\n'
def actual_rlib(p):
 if not p.is_file()or p.is_symlink()or p.stat().st_size<=8:return False
 with p.open('rb')as f:return f.read(8)==b'!<arch>\n'
def normalize(args):
 # Fresh independently admitted raw bytes must match the actual prior
 # frozen report byte-for-byte; no pin rewriting or guessed facts.
 scope=SCOPE[args.scope];raw=args.raw;surface=args.surface
 need(sha(raw)==scope['raw']and sha(surface)==scope['syntax']and sha(args.workspace/scope['file'])==scope['source'],'exact_actual_replay_raw_or_surface')
 with raw.open('rb')as f:
  a=json.loads(f.readline());b=json.loads(f.readline());need(f.readline()==b'','exact_two_records')
 need(a['kind']=='facts'and b['kind']=='syntax','ordered_actual_pair')
 q=a['report'];s=b['report'];v=load(surface)
 need(q['version']==1 and q['schema']==2 and q['compiler_sha']==PIN and q['source_file']==s['file']==v['file']==scope['file'] and q['source_sha256']==s['source_sha256']==v['source_sha256']==scope['source']and len(v['stage_declarations'])==scope['rows'],'exact_source_identity')
 for k,w in [('exporter_sha256',sha(args.reader)),('workspace_sha256',WORKSPACE),('adapter_patch_sha256',R3_PATCH)]:
  need(k not in q or q[k]==w,'contradictory_raw_identity');q[k]=w
 facts=args.out/'facts.json';dump(facts,q)
 m={'version':1,'exporter_sha256':sha(args.reader),'semantic_exporter_sha256':sha(args.reader),'syntax_exporter_sha256':sha(args.syntax_reader),'workspace_root':str(args.workspace),'workspace_sha256':WORKSPACE,'files':[{'relative':scope['file'],'source':str(args.workspace/scope['file']),'facts':str(facts),'facts_sha256':sha(facts),'syntax':str(surface),'syntax_sha256':sha(surface)}]}
 dump(args.out/'manifest.json',m)
 say({'phase':'normalize_exact_replayed_actual_facts','source_rows':scope['rows'],'raw_sha256':sha(raw),'surface_sha256':sha(surface),'facts_sha256':sha(facts),'actual_same_report_bytes':True})
def run(a):
 repo=a.repo;root=a.out;scope=SCOPE[a.scope]
 need(root.is_absolute() and not root.exists() and not root.is_relative_to(repo),'fresh_external_root')
 root.mkdir();env=base_env(root)
 say({'phase':'runner_resources','os':'linux','arch':platform.machine(),'logical_cpus':os.cpu_count(),'memory_total_bytes':next(int(l.split()[1])*1024 for l in Path('/proc/meminfo').read_text().splitlines()if l.startswith('MemTotal:')),'available_bytes':mem(),'disk_free_bytes':shutil.disk_usage(root).free,'scope':a.scope})
 need(platform.machine()=='x86_64','linux_x64')
 need(git_capture(root,'exact_heme_base',['merge-base','--is-ancestor',HEME,'HEAD'],env,repo)=='','exact_heme_parent')
 need(sha(repo/'Cargo.lock')==CARGO_LOCK,'exact_runtime_lock')
 rust_env,rustc,cargo,rust_prefix,rust_installed=setup_exact_rust(root,env)
 cf=repo/'scripts/blood2rs/experimental/compiler-facts';o=cf/'instance-origin';c=o/'consumer';multi=c/'multifile'
 t=cf/'instance-perf/toolchain-linux-x64.json';need(sha(t)=='2b0f39eb0455d12d5669fb5334fc236238890c2e1a54c0eea36b3c3d8b1cba7a','exact_toolchain_pin')
 pins=load(t)
 tar=download(root,'blood-release.tar.gz',pins['blood_release']['url'],pins['blood_release']['sha256'],env)
 stockdir=root/'stock';stockdir.mkdir()
 with tarfile.open(tar)as z:z.extractall(stockdir,filter='data')
 stock=stockdir/'blood';need(sha(stock)==pins['observed_executable_sha256']['blood'],'exact_stock_elf')
 sysroot=root/'sysroot';sysroot.mkdir()
 for n,p in sorted(pins['debian_packages_amd64'].items()):
  deb=download(root,n+'.deb',pins['debian_archive_base']+p['Filename'],p['SHA256'],env)
  ok(phase(root,'extract-'+n,['dpkg-deb','-x',deb,sysroot],env,root,180),'extract_'+n)
 xml_deb=download(root,'libxml2.deb',pins['debian_archive_base']+'pool/main/libx/libxml2/libxml2_2.12.7+dfsg+really2.9.14-2.1+deb13u3_amd64.deb','e0c6b63ce4602a036a526f60fe5e6c1586710688058d98fc1001b9b3147b7efd',env)
 ok(phase(root,'extract-libxml2',['dpkg-deb','-x',xml_deb,sysroot],env,root,180),'extract_libxml2')
 xml=(sysroot/'usr/lib/x86_64-linux-gnu/libxml2.so.2').resolve(strict=True)
 need(xml.is_relative_to(sysroot) and sha(xml)=='8f2643af68a9eba917929046806dabd1848867068d0eee0f6799288a8e886963','exact_libxml2_soname2')
 cc=(sysroot/'usr/lib/llvm-19/bin/clang').resolve(strict=True);llvm=(sysroot/'usr/lib/x86_64-linux-gnu/libLLVM.so.19.1').resolve(strict=True);mold=(sysroot/'usr/bin/mold').resolve(strict=True)
 for n,p,key in [('clang',cc,'clang'),('llvm',llvm,'libLLVM.so.19.1'),('mold',mold,'mold_available')]:need(p.is_relative_to(sysroot) and sha(p)==pins['observed_executable_sha256'][key],'exact_'+n)
 env.update(PATH=str(cc.parent)+':'+str(mold.parent)+':'+str(stockdir)+':'+env['PATH'],LD_LIBRARY_PATH=str(llvm.parent)+':'+str(sysroot/'usr/lib/llvm-19/lib'),CC=str(cc),BLOOD_CC=str(cc),BLOOD_DEV_CC='clang',BLOOD_TEST_CC='clang',BLOOD_USE_MOLD='1')
 for n,p in [('stock',stock),('clang',cc),('llvm',llvm),('mold',mold)]:
  lr=phase(root,'ldd-'+n,['ldd',p],env,root,30)
  lp=root/('ldd-'+n+'.stdout')
  missing=sorted(set(re.findall(r'^\s*([A-Za-z0-9_.+-]+\.so(?:\.[A-Za-z0-9_.+-]+)?)\s*=>\s*not found',lp.read_text(errors='replace'),flags=re.M))) if lp.is_file()else[]
  if missing:say({'phase':'toolchain_missing_dynamic_libraries','tool':n,'sonames':missing})
  need(not missing,'pinned_toolchain_host_dependency_missing')
  ok(lr,'pinned_toolchain_ldd_'+n)
 for n,p in [('stock',stock),('clang',cc),('mold',mold)]:ok(phase(root,'version-'+n,[p,'--version'],env,root,30),'version_'+n)
 blood=root/'blood-source';sw=root/'switchblade-source'
 for n,url,tag,pin,d in [('blood','https://github.com/anomalyco/blood.git','v0.0.28',PIN,blood),('switchblade','https://github.com/anomalyco/switchblade.git','v0.1.25',SW,sw)]:
  ok(phase(root,'clone-'+n,['git','clone','--depth=1','--branch',tag,url,d],env,root,600),'clone_'+n)
  need(git_capture(root,'pin-'+n,['rev-parse','HEAD'],env,d)==pin,'exact_commit_'+n)
  need(git_capture(root,'clean-'+n,['status','--porcelain=v1','--untracked-files=all'],env,d)=='','clean_source_'+n)
 env['BLOOD_ROOT']=str(blood);env['BLOOD_STD_STORE']=str(stockdir/'std-store')
 r3base=root/'r3-base';r3out=root/'r3-build';pp=o/'special-origins/compiler-origin-proof-r3b.patch';mp=o/'special-origins/origin-proof-r3b-source-manifest.json'
 ok(phase(root,'r3-exact-source',[sys.executable,'-B',o/'prepare-origin-candidate-source.py','--blood-checkout',blood,'--out',r3base,'--patch',pp,'--patch-sha',R3_PATCH,'--manifest',mp,'--manifest-sha',R3_MAN],env,root,300),'r3_source')
 renv={**env,'B2R_BASE':str(r3base),'B2R_MANIFEST':str(mp),'B2R_MANIFEST_SHA':R3_MAN,'B2R_PATCH':str(pp),'B2R_PATCH_SHA':R3_PATCH,'B2R_SOURCE_COUNT':'3223','B2R_OUT':str(r3out),'B2R_STOCK_BLOOD':str(stock),'B2R_LLVM':str(llvm),'B2R_APPROVED_BUILD':'exact-origin-proof-o2'}
 for ph in ('plan','prepare','load','check','build'):
  ok(phase(root,'r3-'+ph,['bash',o/'run-origin-o2-selfbuild.sh',ph],renv,root,5400 if ph=='build' else 600,start_ram=2048,stop_ram=2048,disk_floor=4096),'r3_'+ph)
 reader=r3out/'blood-facts-origin-proof-o2';need(reader.is_file()and reader.stat().st_size>0,'actual_reader_elf')
 say({'phase':'r3_build_identity','actual_reader_sha256':sha(reader),'source_manifest_sha256':R3_MAN,'local_reference_elf_equal':sha(reader)=='164e0f38f9b90f168b64cf16d4094498152c5c505faaa91519d6f6968bb584af'})
 v26=root/'syntax-build';ve={**env,'BLOOD_SYNTAX_PROJECTION':'capability-v26','BLOOD_STD_STORE':'0'}
 ok(phase(root,'v26-syntax-build',['bash',repo/'scripts/blood2rs/native/compiler/build_syntax_reader_from_combined.sh',stock,blood,cf/'compiler-v2.1.patch',v26],ve,root,3600,start_ram=6144,stop_ram=2048,disk_floor=4096),'v26_build')
 syntax_reader=v26/'blood-syntax';need(syntax_reader.is_file(),'actual_syntax_elf')
 say({'phase':'v26_build_identity','actual_syntax_reader_sha256':sha(syntax_reader),'local_reference_elf_equal':sha(syntax_reader)=='bc3541f7aabf433be00bdba9afefcc778f67ce99bd2c376ae1fc4eb58b7e770b'})
 native=root/'native-source';gitbin=Path(shutil.which('git')).resolve()
 ok(phase(root,'v26-native-source',[sys.executable,'-B',c/'prepare_native_snapshot.py','--heme',repo,'--git',gitbin,'--git-sha256',sha(gitbin),'--manifest',c/'native-v26-verified-emitter-snapshot.json','--patch',c/'native-v26-verified-emitter-snapshot.patch','--out',native],env,root,180),'native_base')
 patches=[(multi/'static-text-constant-v5-r2.patch',multi/'static-text-constant-v5-r2-source-manifest.json'),(multi/'local-text-loan/local-text-loan.patch',multi/'local-text-loan/source-manifest.json'),(multi/'transient-fallible-view/transient-fallible-view.patch',multi/'transient-fallible-view/source-manifest.json')]
 for i,(p,m)in enumerate(patches):
  q=load(m);need(fmap(native)==q['preimage_sha256'],'native_preimage_'+str(i))
  want=q.get('patch_sha256')or q['rebased_incremental_patch_sha256'];need(sha(p)==want,'native_patch_pin_'+str(i))
  ok(phase(root,'native-patch-check-'+str(i),['git','apply','--check',p],env,native,30),'patch_check')
  ok(phase(root,'native-patch-'+str(i),['git','apply',p],env,native,30),'patch_apply')
  need(fmap(native)==q['postimage_sha256'],'native_postimage_'+str(i))
 native_map=fmap(native);need(len(native_map)==7 and native_map['emit.blood']=='49f9a13d66dd199ac664fdfc1e86b74c29c329dbc045101243e3059472f842c2' and native_map['main.blood']=='67c761cab28d77770456474027e13596030f1a9f169b7573f05bb933563b27ed','effective_consumer_postimages')
 pc=Path(__file__).with_name('candidate-source-pins.json');pp=Path(__file__).with_name('perf-stream-reserve-bucket3-v2b.patch')
 need(sha(pc)=='6dcc215b70265b6399c6b00c2d3b71ca706c03a94ff0d0b0632b012e9d4a415c','exact_tuned_candidate_manifest');pr=load(pc)
 need(pr['schema']=='blood2rs-candidate-only-ci-exact-v2b' and pr['candidate']=='stream-reserve-bucket3-v2b' and (pr['candidate_first_as_mib'],pr['candidate_retry_as_mib'])==(1536,2048) and pr['base_ci_commit']=='9348c82baf113772d27693dbe47877a316552e393684d6ed5cb843bdd0ac3854' and pr['patch_sha256']==sha(pp) and pr['preimage_sha256']==native_map,'exact_tuned_candidate_preimage')
 need(sha(repo/'scripts/blood2rs/experimental/current-retry-ci/ci_retry.py')=='3ce849ad030ced64a1a83561d21e23f360350e113d120242380d22e4480ed959' and pr['base_ci_script_sha256']=='3ce849ad030ced64a1a83561d21e23f360350e113d120242380d22e4480ed959','actual_corrected_baseline_script')
 need(git_capture(root,'exact_ci_base_parent',['merge-base','--is-ancestor',pr['base_ci_commit'],'HEAD'],env,repo)=='','exact_candidate_ci_ancestor')
 ok(phase(root,'tuned-patch-check',['git','apply','--check',pp],env,native,30),'tuned_patch_check')
 ok(phase(root,'tuned-patch-apply',['git','apply',pp],env,native,30),'tuned_patch_apply')
 native_map=fmap(native);need(native_map==pr['postimage_sha256'],'exact_tuned_candidate_postimage')
 say({'phase':'tuned_source_identity','actual_source_map_sha256':objsha(native_map),'patch_sha256':sha(pp),'previous_separate_baseline_ci_run_id':pr['previous_separate_baseline_ci_run_id'],'baseline_not_repeated':True,'no_cross_runner_speed_claim':True})
 for d in ['native-home','native-cache','native-pkgs','native-tmp']:(root/d).mkdir()
 ne={**env,'HOME':str(root/'native-home'),'TMPDIR':str(root/'native-tmp'),'BLOOD_CACHE_DIR':str(root/'native-cache'),'BLOOD_PKG_CACHE':str(root/'native-pkgs')}
 emitter=root/'native-emitter'
 for n,cmd in [('load',[stock,'load','--stage-only','--db',root/'native-check-db','.']),('check',[stock,'check','--offline','--json','--all-errors','--db',root/'native-check-db']),('build',[stock,'build','--offline','--dev','--db',root/'native-build-db','-o',emitter,'heme_b2r_native.main'])]:
  ok(phase(root,'native-'+n,cmd,ne,native,1800 if n=='build'else 300,as_mib=4096,start_ram=6144,stop_ram=3072,disk_floor=4096),'native_'+n)
  need(fmap(native)==native_map,'native_source_unchanged')
 say({'phase':'effective_emitter_identity','actual_emitter_sha256':sha(emitter),'actual_source_map_sha256':objsha(native_map),'local_reference_elf_equal':sha(emitter)=='4d6b85c2d8cd030ec77820a8bf4e8d242ec3c946dc5d6a0e59ffe190f59d05f2'})
 # additive exact source projection; never modify the original checkout.
 w=root/'query-workspace';w.mkdir()
 tar0=root/'switchblade.tar';ok(phase(root,'archive-original',['git','archive','--format=tar',SW],env,sw,180,stdout_path=tar0),'archive_original')
 with tarfile.open(tar0)as z:z.extractall(w,filter='data')
 verify_map(w,ORIGINALMAP,1586)
 st=root/'std-archive.tar';ok(phase(root,'archive-std',['git','archive','--format=tar',PIN,'std'],env,blood,180,stdout_path=st),'archive_std')
 with tarfile.open(st)as z:
  for f in z:
   if f.isfile()and f.name.startswith('std/')and f.name.endswith('.blood'):
    q=w/f.name;need(q.resolve().is_relative_to(w),'safe_std_path');q.parent.mkdir(parents=True,exist_ok=True);q.write_bytes(z.extractfile(f).read())
 stdmap={'std/'+k:v for k,v in fmap(w/'std').items()};need(len(stdmap)==681 and objsha(stdmap)==STDMAP,'exact_std_map')
 (w/'workspace.blood').write_text('Workspace { toolchain: "0.0.28", members: ["std", "libs/*", "src", "dev"] }\n')
 verify_map(w,WORKMAP,2267);need(sha(w/'package.lock')==LOCK,'exact_original_lock')
 ok(phase(root,'query-local-git',['git','init','--quiet','--template=',w],env,root,30),'query_git_boundary')
 for d in ['query-home','query-cache','query-pkgs','query-tmp']:(root/d).mkdir()
 qe={k:env[k] for k in ('LC_ALL','LANG','TZ','GIT_CONFIG_NOSYSTEM','GIT_CONFIG_GLOBAL','GIT_TERMINAL_PROMPT','GIT_ALLOW_PROTOCOL','BLOOD_TOOLCHAIN','BLOOD_TOOLCHAIN_AUTO','BLOOD_OFFLINE')};qe.update({'PATH':'/usr/bin:/bin','HOME':str(root/'query-home'),'TMPDIR':str(root/'query-tmp'),'BLOOD_CACHE_DIR':str(root/'query-cache'),'BLOOD_PKG_CACHE':str(root/'query-pkgs'),'BLOOD_STD_STORE':'0','BLOOD_JOBS':'4','BLOOD_THREADS':'4'})
 ok(phase(root,'official-pkg-fetch',[stock,'pkg','fetch','--json'],{**qe,'BLOOD_OFFLINE':'0'},w,600,start_ram=6144,stop_ram=3072,disk_floor=4096),'official_pkg_fetch')
 ok(phase(root,'frozen-pkg-offline',[stock,'pkg','fetch','--frozen','--offline','--json'],{**qe,'GIT_ALLOW_PROTOCOL':'file'},w,180),'frozen_pkg_offline')
 need(verify_map(w,WORKMAP,2267) and sha(w/'package.lock')==LOCK,'original_projection_unchanged')
 ppath=repo/'scripts/blood2rs/experimental/current-retry-ci/pkg-authoritative-paths.json';need(sha(ppath)=='0acc6126cc721f8477f62729f4e38adb17fdb8e5c509ab06a514b0d5d611f422' and pr['base_pkg_authoritative_paths_sha256']=='0acc6126cc721f8477f62729f4e38adb17fdb8e5c509ab06a514b0d5d611f422','exact_existing_pkg_authoritative_manifest');pp=load(ppath);paths=pp['paths'];need(len(paths)==119 and len(set(paths))==119,'exact_authoritative_paths')
 def pkgcheck():
  m={}
  for n in paths:
   q=root/'query-pkgs'/n;need(q.is_file() and not q.is_symlink() and q.resolve().is_relative_to(root/'query-pkgs'),'exact_authoritative_path');m[n]=sha(q)
  need(objsha(m)==pp['map_sha256']=='3c552bf553f2c97b15d52eba767dd1680b3988ea551ef7c43c925355095591a8','exact_authoritative_pkg_bytes')
 pkgcheck()
 raw=root/'normal.jsonl';surface=root/'v26-surface.json'
 ok(phase(root,'actual-giant-normal',[reader,w,root/'query-db','--batch',scope['file']],{**qe,'GIT_ALLOW_PROTOCOL':'file'},w,600,as_mib=4608,start_ram=7168,stop_ram=4608,disk_floor=5120,stdout_path=raw),'actual_giant_normal')
 ok(phase(root,'actual-giant-v26-surface',[syntax_reader,w/scope['file'],scope['file']],{**qe,'GIT_ALLOW_PROTOCOL':'file'},w,180,as_mib=1024,start_ram=6144,stop_ram=3072,disk_floor=4096,stdout_path=surface),'actual_giant_surface')
 verify_map(w,WORKMAP,2267);pkgcheck()
 say({'phase':'fresh_raw_comparison','actual_raw_sha256':sha(raw),'expected_raw_sha256':scope['raw'],'raw_equal':sha(raw)==scope['raw'],'actual_surface_sha256':sha(surface),'surface_equal':sha(surface)==scope['syntax']})
 inp=root/'input';inp.mkdir()
 ok(phase(root,'exact-actual-normalize',[sys.executable,'-B',Path(__file__),'normalize','--scope',a.scope,'--raw',raw,'--surface',surface,'--workspace',w,'--reader',reader,'--syntax-reader',syntax_reader,'--out',inp],env,root,600,as_mib=5120,start_ram=6144,stop_ram=3072,disk_floor=4096),'exact_fresh_report_admission')
 manifest=inp/'manifest.json';s=load(surface);stage=s['stage_declarations'];need(len(stage)==scope['rows'],'exact_surface_stage_rows')
 ce={'PATH':'/usr/bin:/bin','HOME':str(root/'query-home'),'TMPDIR':str(root/'query-tmp'),'LC_ALL':'C','BLOOD_OFFLINE':'1','BLOOD_JOBS':'1','BLOOD_THREADS':'1','GIT_ALLOW_PROTOCOL':'file'}
 runtime_sha=runtime_snapshot(repo)
 actual_inputs={p:sha(p)for p in (manifest,raw,surface,emitter,reader,syntax_reader)}
 m=load(manifest);need(len(m['files'])==1,'exact_singleton_giant_manifest')
 for f in m['files']:
  for k in ('facts','syntax'):
   p=Path(f[k]);need(sha(p)==f[k+'_sha256'],'exact_normalized_report_input');actual_inputs[p]=f[k+'_sha256']
 def unchanged():
  need(all(sha(p)==h for p,h in actual_inputs.items()),'actual_manifest_report_and_executable_bytes_unchanged')
  verify_map(w,WORKMAP,2267);pkgcheck()
  need(fmap(native)==native_map and runtime_snapshot(repo)==runtime_sha,'source_and_tuned_converter_unchanged')
 # The baseline was measured separately in the existing CI run; do not
 # repeat it or claim cross-run wall-time speed. Probe the tuned 1536 MiB
 # frontier first; retry at 2048 MiB only after an actual arena failure.
 actual=None;native_attempts=[]
 stage_order=[x['canonical']for x in stage]
 need(len(stage_order)==len(set(stage_order))==scope['rows'],'exact_stage_unique_roots')
 parity=pr['previous_v1_audit_and_generated_parity_pins'][a.scope]
 for cap in (pr['candidate_first_as_mib'],pr['candidate_retry_as_mib']):
  audit=root/f'audit-{cap}.json';rr=phase(root,f'actual-native-audit-as{cap}',[emitter,'--audit',manifest,audit],ce,w,600,as_mib=cap,start_ram=7168,stop_ram=3072,disk_floor=4096)
  native_attempts.append(rr);unchanged()
  if audit.exists():
   # Do not reinterpret a present partial/refused output by raising the cap.
   need(audit.is_file()and not audit.is_symlink()and rr.get('launched')and rr.get('exit_code')in(0,1)and rr.get('guard')is None and rr.get('exit_signal')is None,'present_audit_not_ordinary_complete')
   j=load(audit);own=audit_context_gate(j,stage,scope['file'],WORKSPACE,sha(reader),sha(syntax_reader),stage_order,True)
   need(j['emission_ok']==(rr['exit_code']==0) and (rr['exit_code']!=0 or not j['diagnostics']),'ordinary_audit_emission_verdict')
   observed_projection=v1_audit_projection(j)
   expected_projection=parity['exact_prior_v1_full_audit_projection_sha256']
   say({'phase':'actual_v1_semantic_audit_projection_comparison','expected_sha256':expected_projection,'actual_sha256':observed_projection,'exact_equal':observed_projection==expected_projection,'producer_elf_identity_fields_independently_checked':True})
   need(observed_projection==expected_projection,'capacity_candidate_audit_projection_changed')
   actual=(cap,j,audit)
   say({'phase':'actual_audit_verdict','as_mib':cap,'audit_sha256':sha(audit),'requested':len(j['requested_roots']),'selected':len(j['selected']),'audit_emitted':len(j['emitted']),'distinct_own_diagnostic_roots':own,'diagnostic_occurrences':len(j['diagnostics']),'source_rows':scope['rows']})
   break
  # A bounded higher-cap retry is meaningful only for actual reported arena
  # exhaustion, not an unlaunched guard, ordinary semantic refusal or signal.
  if not(rr.get('launched')and rr.get('guard')is None and rr.get('exit_signal')is None and rr.get('exit_code')==101 and rr.get('arena_out_of_memory_reported')is True):break
 if actual is None:
  unchanged();need(rust_tree(rust_prefix)==rust_installed,'exact_rust_toolchain_after_no_audit')
  say({'phase':'final','scope':a.scope,'actual_native_input_attempted':any(r['launched']for r in native_attempts),'actual_native_processes_launched':sum(r['launched']for r in native_attempts),'actual_audit_output':False,'source_and_tuned_converter_unchanged':True,'baseline_not_repeated':True,'no_cross_runner_speed_claim':True,'no_individual_unsupported_claim':True,'host_or_app_executed':False});raise RuntimeError('candidate_audit_not_completed')
 cap,j,audit=actual
 # Real generation for clean scoped roots; split bounded contextual
 # failure. Never execute generated or original code.
 cnt=collections.Counter(x['canonical']for x in stage);audit_positive=[n for n in j['emitted']if cnt[n]==1]
 # The prior v1 run attempted broad positive-root scopes. For
 # this allocation-only candidate, independently compare its complete
 # audit decisions and re-generate the known exact clean original root.
 root_name=parity['expected_clean_original_root'];need(root_name in audit_positive,'exact_prior_clean_original_root_in_positive_audit');roots=[root_name]
 generated=[];attempted=set();accepted_audit_roots=set();manifest_attempted=set();calls=0
 t=time.monotonic()
 def emit_group(names):
  nonlocal calls
  if not names or calls>=20 or time.monotonic()-t>900:return
  calls+=1;n=calls;out=root/f'group-{n}-audit.json';rr=phase(root,f'rooted-audit-{n}',[emitter,'--audit',manifest,out,*names],ce,w,300,as_mib=cap,start_ram=7168,stop_ram=3072,disk_floor=4096)
  if rr.get('launched'):attempted.update(names)
  unchanged()
  if not out.is_file()or rr.get('guard')is not None or rr.get('exit_signal')is not None or rr.get('exit_code')not in(0,1):return
  a0=load(out);audit_context_gate(a0,stage,scope['file'],WORKSPACE,sha(reader),sha(syntax_reader),names)
  accepted_audit_roots.update(names)
  clean=rr.get('exit_code')==0 and a0['emission_ok']is True and not a0['diagnostics']and not a0['abstract_template_declarations']and a0['abstract_emission_ok']is False and set(names)<=set(a0['selected'])==set(a0['emitted'])
  if clean:need(a0['selected']==a0['emitted']==names==roots and a0['runtime_crates']==[],'exact_prior_clean_singleton_root_scope')
  if not clean:
   if len(names)>1:
    k=len(names)//2;emit_group(names[:k]);emit_group(names[k:])
   return
  rust=root/f'group-{n}.rs';er=phase(root,f'actual-generate-{n}',[emitter,'--manifest',manifest,rust,*names],ce,w,300,as_mib=cap,start_ram=7168,stop_ram=3072,disk_floor=4096)
  if er.get('launched'):manifest_attempted.update(names)
  unchanged()
  if er.get('exit_code')==0 and er.get('guard')is None and er.get('exit_signal')is None and generated_rust_prefix(rust):
   need(sha(rust)==parity['expected_prior_unchanged_generated_rust_sha256'],'capacity_candidate_generated_rust_changed')
   generated.append((rust,a0,n));say({'phase':'actual_generated_group','root_count':len(names),'emitted_count':len(a0['emitted']),'generated_sha256':sha(rust),'audit_sha256':sha(out)})
 for i in range(0,len(roots),100):emit_group(roots[i:i+100])
 compiled=set()
 if generated:
  need(rust_tree(rust_prefix)==rust_installed and sha(rustc)==RUSTC_SHA and sha(cargo)==CARGO_SHA,'exact_rust_toolchain_before_actual_generated_compile')
  # Each successful artifact must correspond to the original generated
  # bytes. Generated tests are not credited by a library-only build.
  non_test={x['canonical']for x in stage if x['kind']!='test'}
  rust_env['RUSTC']=str(rustc);rust_env['CARGO_TARGET_DIR']=str(root/'rust-target')
  sys.path.insert(0,str(repo/'scripts/blood2rs'))
  from cargo_lock_provenance import verify as verify_lock
  expected_external={('cfg-if','1.0.5'):'4e7648175b45a9a48536d676f68d918270699102aa8dab5496df06904c914600',('crc32fast','1.5.6'):'fd9ae8fcb3ea71b0b26338b4ffb13006bb175de8fd07921089a906ce7e5e6945',('libc','0.2.192'):'8cccbe505377e09edd634cc071be482879f2a2c6e8503a71693da34dba924308'}
  allowed_runtime={'heme-rt','heme-math','heme-alloc','heme-blake3','heme-simd'}
  runtime_attempted=0;runtime_compiled=0;runtime_unhandled=0
  for rust,a0,n in generated:
   original_sha=sha(rust);artifact=None
   if not a0['runtime_crates']:
    out=root/f'group-{n}.rlib'
    r=phase(root,f'actual-rustc-{n}',[rustc,'--edition=2024','--crate-type','lib','--emit=link','--crate-name',f'b2r_scope_{n}',rust,'-o',out],rust_env,root,600,as_mib=4096,start_ram=6144,stop_ram=3072,disk_floor=4096)
    if r.get('exit_code')==0 and r.get('guard')is None and r.get('exit_signal')is None and actual_rlib(out):artifact=out
   elif set(a0['runtime_crates'])<={'heme-rt','heme-math'}:
    runtime_attempted+=1
    crate=root/f'cargo-scope-{n}';crate.mkdir();(crate/'src').mkdir()
    shutil.copyfile(rust,crate/'src/lib.rs');need(sha(crate/'src/lib.rs')==original_sha,'unchanged_generated_rust_copy')
    name=f'b2r_giant_scope_{n}'
    deps=''.join(d+' = { path = '+json.dumps(str(repo/'crates'/d))+' }\n' for d in sorted(set(a0['runtime_crates'])))
    (crate/'Cargo.toml').write_text('[package]\nname = '+json.dumps(name)+'\nversion = "0.0.0"\nedition = "2024"\npublish = false\n[workspace]\nresolver = "3"\n[dependencies]\n'+deps)
    shutil.copyfile(repo/'Cargo.lock',crate/'Cargo.lock')
    meta=root/f'metadata-{n}.json';rr=phase(root,f'cargo-metadata-offline-{n}',[cargo,'metadata','--offline','--format-version','1'],rust_env,crate,300,as_mib=4096,stdout_path=meta)
    if rr.get('exit_code')!=0 or rr.get('guard')is not None:
     meta=root/f'metadata-online-{n}.json';rr=phase(root,f'cargo-metadata-online-{n}',[cargo,'metadata','--format-version','1'],rust_env,crate,600,as_mib=4096,stdout_path=meta)
    if rr.get('exit_code')!=0 or rr.get('guard')is not None:continue
    md=load(meta);proof=verify_lock((repo/'Cargo.lock').read_bytes(),(crate/'Cargo.lock').read_bytes(),md,crate,repo)
    need(proof['all_dependencies_pinned']and set(a0['runtime_crates'])<={z['name']for z in proof['active_local_runtime']}<=allowed_runtime,'exact_runtime_lock')
    for z in proof['external_locked_packages']:
     key=(z['name'],z['version']);need(expected_external.get(key)==z['checksum'],'exact_public_crate_pin')
     files=list((root/'cargo/registry/cache').glob(f'*/{key[0]}-{key[1]}.crate'))
     need(len(files)==1 and sha(files[0])==z['checksum'],'exact_public_crate_bytes')
    lock_sha=sha(crate/'Cargo.lock')
    locked=root/f'metadata-locked-{n}.json'
    ok(phase(root,f'cargo-metadata-locked-{n}',[cargo,'metadata','--offline','--locked','--format-version','1'],rust_env,crate,300,as_mib=4096,stdout_path=locked),'cargo_locked_metadata')
    need(sha(crate/'Cargo.lock')==lock_sha,'exact_resolved_lock_unchanged')
    result=root/f'cargo-build-{n}.jsonl';r=phase(root,f'cargo-build-{n}',[cargo,'build','--offline','--locked','--lib','--message-format=json'],rust_env,crate,900,as_mib=4096,start_ram=6144,stop_ram=3072,disk_floor=4096,stdout_path=result)
    if r.get('exit_code')==0 and r.get('guard')is None and r.get('exit_signal')is None:
     rr=[json.loads(line)for line in result.open()if line.strip()]
     finished=[x for x in rr if x.get('reason')=='build-finished'];need(len(finished)==1 and finished[0].get('success')is True,'exact_actual_cargo_build_finished')
     arts=[Path(f)for x in rr if x.get('reason')=='compiler-artifact'and x.get('package_id')==md['resolve']['root'] and 'lib' in x.get('target',{}).get('kind',[]) and x.get('profile',{}).get('test')is False for f in x.get('filenames',[])if f.endswith('.rlib')]
     need(len(arts)==1 and actual_rlib(arts[0]) and arts[0].resolve().is_relative_to(root/'rust-target'),'actual_cargo_rlib_artifact')
     need(sha(crate/'src/lib.rs')==original_sha and sha(crate/'Cargo.lock')==lock_sha,'generated_rust_and_lock_unchanged')
     artifact=arts[0];runtime_compiled+=1
   else:
    runtime_unhandled+=1;say({'phase':'actual_generated_runtime_compile_deferred','runtime_crates':sorted(set(a0['runtime_crates'])),'not_individual_unsupported':True})
   unchanged();need(sha(rust)==original_sha and generated_rust_prefix(rust),'actual_generated_source_bytes_unchanged')
   if artifact is not None:
    good=set(a0['emitted'])&non_test;compiled.update(good)
    need(sha(rust)==original_sha,'unchanged_generated_rust')
    say({'phase':'actual_rust_library_artifact','artifact_sha256':sha(artifact),'generated_sha256':original_sha,'compiled_original_non_test_count':len(good),'real_locked_runtime':bool(a0['runtime_crates'])})
 else:runtime_attempted=0;runtime_compiled=0;runtime_unhandled=0
 unchanged();need(rust_tree(rust_prefix)==rust_installed and sha(rustc)==RUSTC_SHA and sha(cargo)==CARGO_SHA,'exact_rust_toolchain_after_actual_generated_compile')
 source_bytes=(w/scope['file']).read_bytes()
 def identities(names):
  return [{'path':scope['file'],'canonical':z['canonical'],'kind':z['kind'],'start':z['start'],'end':z['end'],'source_span_sha256':hashlib.sha256(source_bytes[z['start']:z['end']]).hexdigest()}for z in stage if z['canonical']in names and cnt[z['canonical']]==1]
 say({'phase':'final','scope':a.scope,'actual_audit_as_mib':cap,'actual_native_processes_launched':sum(r['launched']for r in native_attempts),'audit_positive_original_roots':len(audit_positive),'expected_prior_clean_roots_retested':len(roots),'actual_required_prior_root_compiled':len(generated)==1 and compiled==set(roots),'actual_rooted_audit_launched_scope_roots':len(attempted),'actual_rooted_ordinary_audit_output_roots':len(accepted_audit_roots),'actual_manifest_requested_root_count':len(manifest_attempted),'actual_generated_original_rows':identities({x for _,a0,_ in generated for x in a0['emitted']}),'actual_compiled_original_non_test_rows':identities(compiled),'runtime_dependent_generated_groups_attempted':runtime_attempted,'runtime_dependent_generated_groups_compiled':runtime_compiled,'runtime_dependent_generated_groups_deferred':runtime_unhandled,'actual_runtime_snapshot_sha256':runtime_sha,'baseline_not_repeated':True,'no_cross_runner_speed_claim':True,'host_or_app_executed':False,'no_individual_unsupported_claim_from_group_failure':True})
 need(len(generated)==1 and compiled==set(roots),'actual_same_prior_generated_root_rust_library_required')
def main():
 p=argparse.ArgumentParser();sub=p.add_subparsers(dest='mode',required=True);r=sub.add_parser('run');r.add_argument('--scope',choices=sorted(SCOPE),required=True);r.add_argument('--repo',type=Path,required=True);r.add_argument('--out',type=Path,required=True);n=sub.add_parser('normalize');n.add_argument('--scope',choices=sorted(SCOPE),required=True)
 for x in ['raw','surface','workspace','reader','syntax-reader','out']:n.add_argument('--'+x,type=Path,required=True)
 z=sub.add_parser('rust-component');z.add_argument('--component',choices=sorted(RUST_COMPONENTS),required=True);z.add_argument('--archive',type=Path,required=True);z.add_argument('--prefix',type=Path,required=True)
 a=p.parse_args()
 try:({'run':run,'normalize':normalize,'rust-component':rust_component}[a.mode])(a)
 except Exception as e:
  # No raw exception messages, paths, tracebacks, source or secrets in public logs.
  say({'phase':'workflow_refused_or_blocked','error_class':type(e).__name__,'safe_reason':str(e) if isinstance(e,RuntimeError) and str(e).replace('_','').isalnum() and len(str(e))<120 else 'see_checked_phase_receipts','no_application_or_host_execution':True});raise SystemExit(1)
if __name__=='__main__':main()
