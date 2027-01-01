#!/usr/bin/env python3
"""Build the real locked Heme runtime and test two exact generated snapshots.

No Blood execution, substitute runtime, source rewriting, or application launch.
For already fetched dependencies pass --offline (CI's initial build may fetch).
"""
from pathlib import Path
import argparse,json,os,stat,subprocess,sys
from prepare_multifile_tests import HERE,PINS,need,read,sha,pinned,rust_harness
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
 p.add_argument('--offline',action='store_true');a=p.parse_args()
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
 for n in ('proof_card','parse_mode_arg'):
  raw=pinned(n+'.generated.rs');h,count=rust_harness(n);tests[n]=(raw,raw+h,count)
 out.mkdir(mode=0o700)
 target=out/'target'
 args=[cargo,'build','--locked','--lib','-p','heme-rt','--target-dir',target,'--message-format=json']
 if a.offline:args.append('--offline')
 raw=phase(args,root,env,out/'build',900)
 messages=[json.loads(l) for l in raw.splitlines()]
 artifacts=[v for v in messages if v.get('reason')=='compiler-artifact' and v.get('target',{}).get('name')=='heme_rt' and v['target']['kind']==['lib']]
 need(len(artifacts)==1 and artifacts[0]['target']['src_path']==str(root/'crates/heme-rt/src/lib.rs'),'actual runtime artifact')
 rlibs=[Path(x) for x in artifacts[0]['filenames'] if x.endswith('.rlib')]
 need(len(rlibs)==1 and rlibs[0].resolve(strict=True)==rlibs[0] and rlibs[0].is_relative_to(target),'actual RLIB location')
 rlib=rlibs[0];deps=target/'debug/deps';need(deps.is_dir(),'actual locked runtime dependencies')
 need(any(v.get('reason')=='build-finished' and v.get('success') is True for v in messages),'actual build finished')
 result={}
 for n,(prefix,code,count) in tests.items():
  file=out/(n+'-test.rs');exe=out/(n+'-test')
  file.write_bytes(code)
  cmd=[rustc,'--edition=2024','--test','--crate-name','blood2rs_'+n,'--color=never','-C','opt-level=2','-C','overflow-checks=yes','-C','codegen-units=1',file,'-o',exe]
  if n=='parse_mode_arg':cmd.extend(['--extern','heme_rt='+str(rlib),'-L','dependency='+str(deps)])
  phase(cmd,out,env,out/(n+'-compile'),180)
  observed=phase([exe,'--test-threads=1','--nocapture'],out,env,out/(n+'-run'),60)
  need(b'1 passed; 0 failed' in observed and read(file)==code and code.startswith(prefix) and pinned(n+'.generated.rs')==prefix,'exact generated source/test result')
  result[n]={'generated_sha256':sha(prefix),'test_crate_sha256':sha(code),'input_count':count,'actual_rust_tests_passed':1}
 need(sha(read(root/'Cargo.lock'))==LOCK,'locked dependency drift')
 final={'rust_version':RUST,'actual_runtime_lock_sha256':LOCK,'real_heme_rt_artifact_sha256':sha(read(rlib)),
 'runtime_replaced':False,'results':result,'original_Blood_same_inputs_executed_here':False,'host_or_app_executed':False}
 (out/'receipt.json').write_text(json.dumps(final,sort_keys=True,indent=2)+'\n');print(json.dumps(final,sort_keys=True))
if __name__=='__main__':main()
