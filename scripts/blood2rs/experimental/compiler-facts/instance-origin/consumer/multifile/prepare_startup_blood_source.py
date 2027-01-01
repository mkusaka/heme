"""Exact original multi-file startup root source-preserving fixture; no compiler."""
from pathlib import Path
import argparse,json,hashlib,sys
sys.path.insert(0,str(Path(__file__).resolve(strict=True).parent.parent))
from prepare_cli_probe import need,sha,digest,read,tree,canonical,repo,blob,git_call,SWITCHBLADE,BLOOD
FILES={
'src/cli_args.blood':('148c39a3d3e96c2e3b78d7db1fe5c3a30396cd7a2ab98d9598f574ac04846096',111,'11ed1b063aae5e5cb7dfcb45023e0838572d2728502d0a2c062211d8a5a7ae41',
 [('switchblade.startup_wants_cmd_space',24096,24527,'f9b3c656c14eabbeb068b13162b30158d7b7f2cbd54c6e7522efdd6f7a53ab3a')]),
'src/search/overrides.blood':('71a3260c2e7782f5ee66da4622cf45db88a6387ee50e29f6608a499dc1ba3b72',219,'d81a33b1b3620df5473839fbb348612272c12fbb42c0fa8c4cda47075c52cfa0',[
 ('switchblade.SummonHotkey',767,969,'0681d5a141a2de5018e0ef01e3f54dcdbd0dde0b123036a9563165710c09b421'),
 ('switchblade.resolve_summon_hotkey',1816,2171,'c7849f108cbcb1f7fd6b8b8f71671854f19a2800640dd6ef5cfaebde8077d2cb')])}
CASES='d2301fbb78009b3150065bf9fd064ede89c750999847bc70aedc2b823d10d1aa'
def tests(raw):
 need(sha(raw)==CASES,'exact shared marked explicit constructors')
 xs=json.loads(raw);need(xs['all_fields_explicit']is True and xs['spotlight_active']==[False,True] and len(xs['cases'])==9,'case shape')
 rows=[]
 kinds={'Auto':(set(),'pref',True),'CmdSpace':(set(),'yes',True),'OptSpace':(set(),'no',False),'CtrlSpace':(set(),'no',False),'Copilot':(set(),'no',False),'DoubleTap':({'mods'},'no',False),'Custom':({'mac_keycode','mods','key_ascii'},'no',False)}
 for x in xs['cases']:
  fields,kind,when=kinds[x['variant']]
  need(set(x['fields'])==fields and x['cli_kind']==kind and x['pref_when_inactive'] is when and all(type(i)is int and 0<=i<=4294967295 for i in x['fields'].values()),'explicit cases')
  v='SummonHotkey.'+x['variant']
  if fields:v+=' { '+', '.join(f'{k}: {i}u32'for k,i in sorted(x['fields'].items()))+' }'
  rows.append((v,kind,when))
 out='namespace switchblade\n\ntest "origin startup hotkey explicit variants exact inputs" {\n';n=0
 for pref,_,when in rows:
  for active in (False,True):
   arg=str(active).lower();want=str(when and not active).lower()
   out+=f'    assert resolve_summon_hotkey({pref}, {arg}) == {want}\n';n+=1
   for cli,kind,_ in rows:
    expected=str(kind=='yes' or kind=='pref' and when and not active).lower()
    out+=f'    assert startup_wants_cmd_space({cli}, {pref}, {arg}) == {expected}\n';n+=1
 need(n==180,'assertion count')
 return(out+'}\n').encode()
def main():
 p=argparse.ArgumentParser(description=__doc__)
 for n in ('switchblade','blood','git','git-sha256','cases','out'):p.add_argument('--'+n,required=True)
 a=p.parse_args();g=Path(a.git);need(g.is_absolute() and g.resolve(strict=True)==g and digest(g)==a.git_sha256,'reviewed Git')
 sw=repo(g,a.switchblade,SWITCHBLADE);bl=repo(g,a.blood,BLOOD);case=Path(a.cases);need(case.is_absolute() and case.resolve(strict=True)==case,'canonical case path')
 out=Path(a.out);need(out.is_absolute() and out.parent.resolve(strict=True)==out.parent and not out.exists() and not out.is_symlink() and all(out!=p and not out.is_relative_to(p)and not p.is_relative_to(out)for p in(sw,bl,g.parent,case.parent)),'fresh isolated output')
 sources={};proof={}
 for n,(h,prefix,ph,ranges) in FILES.items():
  raw=blob(g,sw,SWITCHBLADE,n);need(sha(raw)==h and sha(raw[:prefix])==ph,'original source')
  b=bytearray(v if v in (10,13)else 32 for v in raw);b[:prefix]=raw[:prefix]
  for name,lo,hi,sh in ranges:need(sha(raw[lo:hi])==sh,'exact selected '+name);b[lo:hi]=raw[lo:hi]
  rel='app/'+Path(n).name;sources[rel]=bytes(b);proof[rel]={'source':n,'source_sha256':h,'exact_ranges':ranges,'masked_sha256':sha(b)}
 sources['app/startup_probe_tests.blood']=tests(read(case));sources['app/package.blood']=b'Package { name: "switchblade", version: "0.1.0" }\n';sources['workspace.blood']=b'Workspace { toolchain: "0.0.28", members: ["std", "app"] }\n'
 for row in git_call(g,bl,'ls-tree','-r','--full-tree','-z',BLOOD,'--','std').split(b'\0'):
  if not row:continue
  m,p=row.split(b'\t',1);mode,kind,oid=m.split(b' ');p=p.decode()
  if not p.endswith('.blood'):continue
  need(mode in(b'100644',b'100755')and kind==b'blob'and p.startswith('std/')and p not in sources,'std file')
  v=blob(g,bl,BLOOD,p);need(hashlib.sha1(b'blob '+str(len(v)).encode()+b'\0'+v).hexdigest().encode()==oid,'std exact blob')
  sources[p]=v
 need(len(sources)==686,'exact fixture source count');out.mkdir(mode=0o700)
 for n,v in sorted(sources.items()):
  p=out/n;p.parent.mkdir(parents=True,exist_ok=True)
  with p.open('xb')as f:f.write(v)
 git_call(g,out,'init','--quiet','--object-format=sha1');hashes={n:sha(v)for n,v in sources.items()};need(tree(out)==hashes,'source readback')
 print(json.dumps({'schema':1,'source_only':True,'workspace_sha256':sha(canonical(hashes)),'all_source_files':hashes,'source_file_proofs':proof,'shared_cases_sha256':CASES,'assertions':180,'synthetic_test_sha256':hashes['app/startup_probe_tests.blood'],'original_test_executed':False,'host_executed':False},sort_keys=True))
if __name__=='__main__':main()
