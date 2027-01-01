#!/usr/bin/env python3
"""Prepare exact original multi-file pure test slice, no compiler invocation."""
from pathlib import Path
import argparse,sys,hashlib,json
# In the publication tree, the already verified exact Git/blob helpers are
# one directory above this script. A local separate checkpoint may provide it via PYTHONPATH.
sys.path.insert(0,str(Path(__file__).resolve(strict=True).parent.parent))
from prepare_cli_probe import need,sha,digest,read,tree,canonical,repo,blob,git_call,SWITCHBLADE,BLOOD
from prepare_multifile_tests import blood_test_source
ORIGINALS={
 'src/app/app_types.blood':('a10ed03fc74d493a8f720850ff6dab90e06a9926540846840c9743d6f16a3d42',114,'e10dd49d5de19d1063fa768553e55527b8e0141cd4c5451e42cfa9a2fd0059d6',[
 ('switchblade.ViewMode',115,577,'cbadcbda50e2321fea77d8843b267dea786e6cadbc5a4f866d8ec4cdcecff4ac')]),
 'src/app/panel_card.blood':('b05620a59c60e95e2e6ae265a23dc40a380926c85608609a8510d160f9bcd6d3',313,'667d9c0d1a1d07212336874623f15beadd84f86109c99fd8b89fd15e87c96e99',[
 ('switchblade.PanelCard',405,797,'1358937a320adc411d3a3d57ed1c1c57eb488ff0ec29f50b993d0a8156f46e56')]),
 'src/control/control.blood':('6df4fbcce8e88c100401efebb0dd4a857747844c5a7e5f1595f97a7e8ef61505',123,'1859ed3b6791338735dbd739bc75839e1049219fa7f6c29cc727456b0569750e',[
 ('switchblade.ViewMode.parse',3680,5915,'30605fc58d631fd08ca371f185354b67a2c3bdecb5034f89d47d4b33154c46a5')]),
 'src/cli_args.blood':('148c39a3d3e96c2e3b78d7db1fe5c3a30396cd7a2ab98d9598f574ac04846096',111,'11ed1b063aae5e5cb7dfcb45023e0838572d2728502d0a2c062211d8a5a7ae41',[
 ('switchblade.parse_mode_arg',4351,4436,'b1e2fb5ec4b5455edc846ab559242a59dea4ed85e65b78bb7bbb4d3637616336'),
 ('switchblade.proof_card',21455,21733,'a39b055d20b2d6c480fb337b8c32d5211c2905357d1b8e5075de066c5c12e0dc')])}
def build_sources(git,sw,bl):
 sources={};proof={}
 for path,(pin,end,prefix,ranges) in ORIGINALS.items():
  raw=blob(git,sw,SWITCHBLADE,path)
  need(sha(raw)==pin and sha(raw[:end])==prefix and raw[:end].endswith(b'namespace switchblade\n'),'original source identity')
  masked=bytearray(c if c in (10,13) else 32 for c in raw)
  masked[:end]=raw[:end]
  for n,x,y,h in ranges:
   need(sha(raw[x:y])==h,'exact original declaration: '+n)
   masked[x:y]=raw[x:y]
  masked.decode('utf8')
  key='app/'+Path(path).name
  sources[key]=bytes(masked)
  proof[key]={'original':path,'original_sha256':pin,'namespace_prefix_end':end,'namespace_prefix_sha256':prefix,'exact_ranges':ranges,'masked_sha256':sha(masked)}
 sources['app/multifile_probe_tests.blood']=blood_test_source()
 sources['app/package.blood']=b'Package { name: "switchblade", version: "0.1.0" }\n'
 sources['workspace.blood']=b'Workspace { toolchain: "0.0.28", members: ["std", "app"] }\n'
 for row in git_call(git,bl,'ls-tree','-r','--full-tree','-z',BLOOD,'--','std').split(b'\0'):
  if not row:continue
  meta,name=row.split(b'\t',1);mode,kind,oid=meta.split(b' ');p=name.decode()
  if not p.endswith('.blood'):continue
  need(mode in (b'100644',b'100755') and kind==b'blob' and p.startswith('std/') and p not in sources,'std tree entry')
  v=blob(git,bl,BLOOD,p)
  need(hashlib.sha1(b'blob '+str(len(v)).encode()+b'\0'+v).hexdigest().encode()==oid,'exact official std blob')
  sources[p]=v
 need(len(sources)==688,'exact fixture source count')
 return sources,proof
def main():
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('switchblade','blood','git','git-sha256','out'):p.add_argument('--'+n,required=True)
 a=p.parse_args();g=Path(a.git)
 need(g.is_absolute() and g.resolve(strict=True)==g and digest(g)==a.git_sha256,'reviewed Git')
 sw=repo(g,a.switchblade,SWITCHBLADE);bl=repo(g,a.blood,BLOOD);out=Path(a.out)
 need(out.is_absolute() and out.parent.resolve(strict=True)==out.parent and not out.exists() and not out.is_symlink() and all(out!=x and not out.is_relative_to(x) and not x.is_relative_to(out) for x in (sw,bl,g.parent,Path(__file__).resolve().parent)),'fresh external fixture')
 sources,proof=build_sources(g,sw,bl)
 out.mkdir(mode=0o700)
 for n,b in sorted(sources.items()):
  path=out/n;path.parent.mkdir(parents=True,exist_ok=True)
  with path.open('xb') as f:f.write(b)
 git_call(g,out,'init','--quiet','--object-format=sha1')
 hashes={n:sha(b) for n,b in sources.items()}
 need(tree(out)==hashes,'exact source readback')
 print(json.dumps({'schema':1,'switchblade_revision':SWITCHBLADE,'blood_revision':BLOOD,'workspace_sha256':sha(canonical(hashes)),
 'all_source_files':hashes,'selected_originals':proof,'synthetic_tests_sha256':hashes['app/multifile_probe_tests.blood'],
 'source_only':True,'compiler_executed':False,'host_executed':False},sort_keys=True))
if __name__=='__main__':main()
