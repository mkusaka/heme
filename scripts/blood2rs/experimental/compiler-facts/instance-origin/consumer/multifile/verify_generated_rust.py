#!/usr/bin/env python3
"""Build the real locked Heme runtime and test nine exact generated snapshots (seven original-source scopes and two synthetic rule fixtures).

No Blood execution, substitute runtime, source rewriting, or application launch.
For already fetched dependencies pass --offline (CI's initial build may fetch).
"""
from pathlib import Path
import argparse,json,os,stat,subprocess,sys,tarfile
from pathlib import PurePosixPath
from prepare_multifile_tests import HERE,PINS,SAMPLES,expected_tests,need,read,sha,pinned,rust_harness
LOCK='f85324b887584fc598dbcc410e9940450d3419cdcadd763b2102219799199aae'
RUST='1.100.1'
def path(raw):
 p=Path(raw);need(p.is_absolute() and p.resolve(strict=True)==p,'canonical input required');return p
def run(args,where,env,timeout):
 r=subprocess.run(args,cwd=where,env=env,stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=timeout)
 return r
def phase(args,where,env,out,timeout):
 p=run(args,where,env,timeout)
 (out.with_suffix('.stdout')).write_bytes(p.stdout);(out.with_suffix('.stderr')).write_bytes(p.stderr)
 (out.with_suffix('.json')).write_text(json.dumps({'argv':list(map(str,args)),'exit_code':p.returncode,'stdout_sha256':sha(p.stdout),'stderr_sha256':sha(p.stderr)},sort_keys=True)+'\n')
 if p.returncode!=0:
  sys.stderr.write(p.stderr.decode(errors='replace')[-12000:])
  raise RuntimeError('Guarded command refused: '+str(args[0]))
 return p.stdout
def main():
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('repo','cargo','rustc','out'):p.add_argument('--'+n,required=True)
 p.add_argument('--offline',action='store_true');p.add_argument('--prepare-only',action='store_true');a=p.parse_args()
 root,cargo,rustc=map(path,(a.repo,a.cargo,a.rustc))
 need(root.is_dir() and all(stat.S_ISREG(x.lstat().st_mode) and os.access(x,os.X_OK) for x in (cargo,rustc)),'tool and source paths')
 need(sha(read(root/'Cargo.lock'))==LOCK,'exact measured Heme Cargo.lock')
 need((root/'crates/heme-rt/Cargo.toml').is_file(),'runtime missing')
 out=Path(a.out)
 need(out.is_absolute() and out.parent.resolve(strict=True)==out.parent and not out.exists() and not out.is_symlink() and not out.is_relative_to(root) and not root.is_relative_to(out),'fresh output outside source tree')
 # No indirect runtime substitution or user flags. Use platform C linker in CI.
 env={k:os.environ[k] for k in ('PATH','HOME','CARGO_HOME','RUSTUP_HOME','TMPDIR','SSL_CERT_FILE','SSL_CERT_DIR') if k in os.environ}
 env|={'LC_ALL':'C','RUSTC':str(rustc),'CARGO_PROFILE_DEV_DEBUG':'0','CARGO_TERM_COLOR':'never','CARGO_NET_RETRY':'2','CARGO_BUILD_JOBS':'2','RUST_BACKTRACE':'0'}
 for x,prefix in ((rustc,'rustc'),(cargo,'cargo')):
  v=run([x,'--version'],root,env,15)
  need(v.returncode==0 and v.stdout.decode().split()[:2]==[prefix,RUST],'wrong actual toolchain version')
 # Precompute the exact fixture prefix and source-derived expected tests first.
 tests={}
 for n in SAMPLES:
  raw=pinned(n+'.generated.rs');h,count=rust_harness(n);tests[n]=(raw,raw+h,count)
 # Cargo owns intermediate artifact layout and dependency linkage. An
 # isolated committed source snapshot gets only the synthetic same-input test files.
 git=Path('/usr/bin/git')
 g=[git,'--no-replace-objects','-c','core.hooksPath=/dev/null','-C',root]
 tracked=run(g+['status','--porcelain=v1','--untracked-files=no'],root,env,30)
 need(tracked.returncode==0 and not tracked.stdout,'source checkout must be tracked-clean')
 head=run(g+['rev-parse','HEAD'],root,env,15)
 need(head.returncode==0,'exact committed source')
 head=head.stdout.decode().strip()
 out.mkdir(mode=0o700)
 archive=out/'source.tar';stage=out/'workspace';stage.mkdir()
 phase(g+['archive','--format=tar','--output='+str(archive),head],root,env,out/'archive-step',90)
 with tarfile.open(archive,'r:') as tar:
  seen=set()
  for m in tar.getmembers():
   name=PurePosixPath(m.name)
   need(not name.is_absolute() and name.parts and all(x not in ('','.','..','.git') for x in name.parts)
        and name.as_posix()==m.name.rstrip('/') and m.name not in seen and (m.isdir() or m.isfile()),'unsafe source archive member')
   seen.add(m.name)
  tar.extractall(stage,filter='data')
 need(sha(read(stage/'Cargo.lock'))==LOCK,'exact snapshot lock')
 need(read(stage/'crates/heme-rt/src/lib.rs')==read(root/'crates/heme-rt/src/lib.rs')
      and read(stage/'crates/heme-rt/Cargo.toml')==read(root/'crates/heme-rt/Cargo.toml'),'actual workspace runtime source')
 names={n:'blood2rs_generated_'+n for n in tests}
 for n,(prefix,code,count) in tests.items():
  file=stage/'crates/heme-rt/tests'/(names[n]+'.rs')
  need(not file.exists() and not file.is_symlink(),'fresh isolated test path')
  with file.open('xb') as f:f.write(code)
  need(read(file).startswith(prefix),'generated prefix unchanged')
 archive_sha=sha(read(archive))
 if a.prepare_only:
  print(json.dumps({'source_commit':head,'source_archive_sha256':archive_sha,'actual_compiler_executed':False,'test_crate_sha256':{n:sha(code) for n,(_,code,_) in tests.items()}},sort_keys=True));return
 target=out/'target';intermediate=out/'intermediate'
 env|={'CARGO_BUILD_BUILD_DIR':str(intermediate),'CARGO_PROFILE_TEST_OPT_LEVEL':'2',
       'CARGO_PROFILE_TEST_OVERFLOW_CHECKS':'true','CARGO_PROFILE_TEST_CODEGEN_UNITS':'1','CARGO_PROFILE_TEST_DEBUG':'0'}
 args=[cargo,'test','--locked','--no-run','-p','heme-rt','--target-dir',target,'--message-format=json']
 for name in names.values():args.extend(['--test',name])
 if a.offline:args.append('--offline')
 raw=phase(args,stage,env,out/'build',900)
 messages=[json.loads(l) for l in raw.splitlines()]
 artifacts=[v for v in messages if v.get('reason')=='compiler-artifact' and v.get('target',{}).get('name')=='heme_rt' and v['target']['kind']==['lib']]
 need(len(artifacts)==1 and artifacts[0]['target']['src_path']==str(stage/'crates/heme-rt/src/lib.rs'),'actual runtime artifact')
 rlibs=[Path(x) for x in artifacts[0]['filenames'] if x.endswith('.rlib')]
 need(len(rlibs)==1 and rlibs[0].resolve(strict=True)==rlibs[0] and rlibs[0].is_relative_to(out),'actual RLIB location')
 rlib=rlibs[0]
 need(any(v.get('reason')=='build-finished' and v.get('success') is True for v in messages),'actual build finished')
 result={}
 for n,(prefix,code,count) in tests.items():
  file=stage/'crates/heme-rt/tests'/(names[n]+'.rs')
  matched=[v for v in messages if v.get('reason')=='compiler-artifact' and v.get('target',{}).get('name')==names[n] and v['target']['kind']==['test'] and v['target']['src_path']==str(file)]
  need(len(matched)==1 and isinstance(matched[0].get('executable'),str),'exact actual Cargo test artifact')
  exe=Path(matched[0]['executable'])
  need(exe.resolve(strict=True)==exe and exe.is_relative_to(out) and exe.is_file() and os.access(exe,os.X_OK),'actual test binary')
  observed=phase([exe,'--test-threads=1','--nocapture'],stage,env,out/(n+'-run'),60)
  need(f'{expected_tests(n)} passed; 0 failed'.encode() in observed and read(file)==code and code.startswith(prefix) and pinned(n+'.generated.rs')==prefix,'exact generated source/test result')
  result[n]={'generated_sha256':sha(prefix),'test_crate_sha256':sha(code),'input_count':count,'actual_rust_tests_passed':expected_tests(n)}
  if n=='local_text_loan_authored':result[n]['fixture_scope']='synthetic checked-loan rule; not original CLI cohort'
  if n=='transient_parse_next':result[n]['fixture_scope']='synthetic transient view with separately authored oracle; not original CLI cohort'
 need(sha(read(stage/'Cargo.lock'))==LOCK and sha(read(archive))==archive_sha,'snapshot lock/archive changed')
 tracked=run(g+['status','--porcelain=v1','--untracked-files=no'],root,env,30)
 need(tracked.returncode==0 and not tracked.stdout,'original source checkout changed')
 need(sha(read(root/'Cargo.lock'))==LOCK,'locked dependency drift')
 final={'rust_version':RUST,'actual_runtime_lock_sha256':LOCK,'real_heme_rt_artifact_sha256':sha(read(rlib)),
 'source_commit':head,'source_archive_sha256':archive_sha,'runtime_replaced':False,'results':result,'original_Blood_same_inputs_executed_here':False,'host_or_app_executed':False}
 (out/'receipt.json').write_text(json.dumps(final,sort_keys=True,indent=2)+'\n');print(json.dumps(final,sort_keys=True))
if __name__=='__main__':main()
