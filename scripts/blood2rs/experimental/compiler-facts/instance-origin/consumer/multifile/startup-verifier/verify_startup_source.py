"""Independent source-only original startup variant fixture proof.

Exact parser AST and Git blob coordinates, no compiler or host execution.
"""
from pathlib import Path
import argparse,hashlib,json,collections
import baseline_core as b
from trusted_git import git
need=b.need
TEST='app/startup_probe_tests.blood'
TEST_NAME='switchblade.origin startup hotkey explicit variants exact inputs'
ROOT='switchblade.startup_wants_cmd_space'
HELPER='switchblade.resolve_summon_hotkey'
ENUM='switchblade.SummonHotkey'
SW='2398cb866bc79787ecbebb255540b96c3591e1c4'
WORKSPACE='0aadc9189cf63e0a87a205e4a90d0d779b3add4a38fff21f8ecb1fae774e149e'
PREPARED='8b6544f5a59244bf03ba371efd9f1518e7fc60e418003d4aacea7c2349784234'
CASE_SHA='d2301fbb78009b3150065bf9fd064ede89c750999847bc70aedc2b823d10d1aa'
SUMMARY='8aeafe7dfb3822ccc90ecedd5dba01c2e089644969593b31fbcbf96d31ae69fe'
READER='bc3541f7aabf433be00bdba9afefcc778f67ce99bd2c376ae1fc4eb58b7e770b'
FILES=('app/cli_args.blood','app/overrides.blood',TEST)
SPECS={
 'app/cli_args.blood':('src/cli_args.blood',111,[(ROOT,24096,24527)]),
 'app/overrides.blood':('src/search/overrides.blood',219,[(ENUM,767,969),(HELPER,1816,2171)]),
}
def expr_map(s):return {x['id']:x for x in s['expressions']}
def one(xs,label):
 rows=list(xs);need(len(rows)==1,'missing exact '+label);return rows[0]
def declaration(s,name):return one((d for d in s['declarations']if d['canonical']==name),'source declaration '+name)
def reviewed_match(s,src,name,fields):
 d=declaration(s,name);e=expr_map(s);tys={x['id']:x for x in s['types']};p={x['id']:x for x in s['patterns']}
 need(d['kind']=='fn' and d['visibility']=='private'and d['attrs']==['budget']and len(d['budget_args'])==1 and d['budget_args'][0]['key']=='max_heap_allocs'and not d['generic_count']and not d['has_needs']and not d['has_fails']and not d['has_contracts']and tys[d['ret']]['name']=='bool','source original fn header/budget differs')
 bu=e[d['budget_args'][0]['value']];need(bu['kind']=='lit'and bu['text']=='0'and src[bu['start']:bu['end']]==b'0'and d['start']<=bu['start']<bu['end']<d['head'],'source exact zero-static-allocation budget literal differs')
 expected=[('cli_hotkey','SummonHotkey'),('pref','SummonHotkey'),('spotlight_active','bool')]if name==ROOT else [('pref','SummonHotkey'),('spotlight_active','bool')]
 need([(x['name'],tys[x['ty']]['name'])for x in d['params']]==expected and all(x['mode']=='view'and x['default_value']is None for x in d['params']),'source original parameter types differ')
 q=e[d['root']];need(q['kind']=='block'and not q['children']and q['tail']is not None,'source original body shape')
 m=e[q['tail']];need(m['kind']=='match'and len(m['children'])==1 and e[m['children'][0]]['kind']=='path'and e[m['children'][0]]['name']==expected[0][0],'source scrutinee differs')
 def pats(z):
  if z['kind']=='or':return [v for i in z['children']for v in pats(p[i])]
  need(z['kind']=='variant'and z['name'].startswith('SummonHotkey.')and not z['children']and not z['fields'],'unknown variant pattern')
  n=z['name'].split('.')[-1];need(n in fields and z['rest']==z['braced']==bool(fields[n]),'actual payload variant pattern shape differs')
  need(src[z['start']:z['end']].decode()==z['name']+(' { .. }'if fields[n]else ''),'source variant exact span differs')
  return [n]
 out={}
 for arm in m['arms']:
  need(arm['guard']is None,'unreviewed guard');x=e[arm['body']]
  if x['kind']=='lit':need(x['text']in ('true','false')and src[x['start']:x['end']].decode()==x['text'],'actual bool literal differs');val=x['text']
  elif x['kind']=='unary':
   need(name==HELPER and x['text']=='!'and len(x['children'])==1 and e[x['children'][0]]['kind']=='path'and e[x['children'][0]]['name']=='spotlight_active'and src[x['start']:x['end']]==b'!spotlight_active','actual helper bool inversion differs');val='not_active'
  else:
   need(name==ROOT and x['kind']=='call'and len(x['children'])==3 and [(e[i]['kind'],e[i]['name'])for i in x['children']]==[('path','resolve_summon_hotkey'),('path','pref'),('path','spotlight_active')] and src[x['start']:x['end']]==b'resolve_summon_hotkey(pref, spotlight_active)','actual original helper call differs');val='helper'
  for z in pats(p[arm['pat']]):need(z not in out,'duplicate actual source match variant');out[z]=val
 need(set(out)==set(fields),'actual source match not exhaustive')
 return out,{'name':name,'actual_surface_id':d['id'],'actual_source_span':[d['start'],d['end']],'actual_budget_literal_id':bu['id'],'actual_budget_literal_span':[bu['start'],bu['end']],'actual_source_max_heap_allocs':0,'runtime_allocator_measured':False,'actual_match_rules':out}
def test_sites(surface,src,fields,root_map,helper_map,cases):
 e=expr_map(surface);d=declaration(surface,TEST_NAME);need(d['kind']=='test'and not d['attrs']and not d['params']and not d['has_needs']and not d['has_fails'],'actual authored pure test header')
 q=e[d['root']];need(q['kind']=='block','actual authored test block')
 def enumarg(x):
  if x['kind']=='field':h=x;fv={}
  else:
   need(x['kind']=='construct'and len(x['children'])==1,'unreviewed authored nominal constructor')
   h=e[x['children'][0]];fv={}
   for f in x['fields']:
    v=e[f['value']];need(v['kind']=='lit' and v['text'].endswith('u32') and v['text']==src[v['start']:v['end']].decode(),'actual explicit u32 literal differs');n=int(v['text'].removesuffix('u32'));need(0<=n<2**32 and f['name']not in fv,'actual constructor field shape differs');fv[f['name']]=n
  need(h['kind']=='field'and len(h['children'])==1 and e[h['children'][0]]['kind']=='path'and e[h['children'][0]]['name']=='SummonHotkey' and h['name']in fields and set(fv)==set(fields[h['name']]),'actual authored full variant fields required')
  return {'variant':h['name'],'fields':fv}
 def boolarg(x):need(x['kind']=='lit'and x['text']in ('true','false')and src[x['start']:x['end']].decode()==x['text'],'actual bool literal differs');return x['text']=='true'
 def calc(n,variant):return n[variant]
 expected=[]
 vals=[{'variant':x['variant'],'fields':x['fields']}for x in cases['cases']]
 need(len(vals)==9 and cases['spotlight_active']==[False,True]and cases['all_fields_explicit'] is True,'exact shared case grid differs')
 for x in vals:
  for active in (False,True):
   hy=helper_map[x['variant']];need(hy in ('false','true','not_active'),'unexpected helper branch');h=hy=='true' or hy=='not_active'and not active
   expected.append((HELPER,[x,active],h))
   for cli in vals:
    branch=root_map[cli['variant']];need(branch in ('true','false','helper'),'unexpected startup branch')
    expected.append((ROOT,[cli,x,active],branch=='true'or branch=='helper'and h))
 actual=[];calls=set()
 for x in sorted([x for x in e.values()if x['kind']=='assert'],key=lambda q:q['start']):
  need(len(x['children'])==1,'actual authored assert shape')
  eq=e[x['children'][0]];need(eq['kind']=='binary'and eq['text']=='=='and len(eq['children'])==2,'actual authored bool equality')
  y,z=[e[i]for i in eq['children']];need(y['kind']=='call'and len(y['children'])in (3,4)and y['id']not in calls,'unexpected authored call')
  calls.add(y['id']);head=e[y['children'][0]];need(head['kind']=='path','unreviewed authored call target')
  n='switchblade.'+head['name'];need(n in (ROOT,HELPER)and len(y['children'])==(4 if n==ROOT else 3),'actual authored call arity/target differs')
  args=[enumarg(e[i])for i in y['children'][1:-1]]+[boolarg(e[y['children'][-1]])];want=boolarg(z)
  actual.append({'caller':TEST_NAME,'callee':n,'actual_surface_call_id':y['id'],'actual_call_span':[y['start'],y['end']],'actual_call_arg_ids':y['children'][1:],'actual_assert_surface_id':x['id'],'actual_assert_span':[x['start'],x['end']],'expected_args':args,'asserted_bool':want})
 need(len(actual)==180 and [(x['callee'],x['expected_args'],x['asserted_bool'])for x in actual]==expected and calls=={x['id']for x in e.values()if x['kind']=='call'},'actual authored source grid or call coverage differs')
 return actual
def main():
 p=argparse.ArgumentParser()
 for n in ('prepared','root','switchblade','blood','git','syntax','syntax-reader','cases','out'):p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--git-sha',required=True);a=p.parse_args()
 prep=b.decode(b.pinned(a.prepared,PREPARED));need(prep['source_only'] is True and prep['host_executed'] is prep['original_test_executed'] is False and prep['workspace_sha256']==WORKSPACE==b.workspace_digest(a.root)and len(prep['all_source_files'])==686 and prep['assertions']==180,'exact prepared startup source identity differs')
 files=prep['all_source_files'];need(all(b.sha_file(a.root/f)==h for f,h in files.items()),'startup source bytes changed')
 need(git(a,a.switchblade,'rev-parse','HEAD').decode().strip()==SW and git(a,a.blood,'rev-parse','HEAD').decode().strip()==b.COMPILER,'source Git revision differs')
 original={}
 for f,(of,prefix,rs)in SPECS.items():
  row=prep['source_file_proofs'][f];st=git(a,a.switchblade,'cat-file','blob',SW+':'+of)
  need(row['source']==of and row['source_sha256']==b.sha(st)and [(v[0],v[1],v[2])for v in row['exact_ranges']]==rs and st[:prefix].endswith(b'namespace switchblade\n'),'original exact source declaration coordinates differ')
  m=bytearray(c if c in (10,13)else 32 for c in st);m[:prefix]=st[:prefix]
  for n,l,z,h in row['exact_ranges']:need(b.sha(st[l:z])==h,'original source declaration bytes differ');m[l:z]=st[l:z]
  need(bytes(m)==b.pinned(a.root/f,row['masked_sha256']),'startup coordinate-preserving mask differs');original[f]=row
 std={}
 for v in git(a,a.blood,'ls-tree','-r','--full-tree','-z',b.COMPILER,'--','std').split(b'\0'):
  if not v:continue
  meta,n=v.split(b'\t',1);mode,kind,oid=meta.split(b' ');name=n.decode()
  if not name.endswith('.blood'):continue
  need(mode in (b'100644',b'100755')and kind==b'blob'and name in files,'original std source blob identity differs')
  raw=b.pinned(a.root/name,files[name]);need(hashlib.sha1(b'blob '+str(len(raw)).encode()+b'\0'+raw).hexdigest().encode()==oid,'original std source Git blob bytes differ');std[name]=files[name]
 need(len(std)==681 and set(std)=={f for f in files if f.startswith('std/')},'exact std source set differs')
 need(set(files)-set(std)=={*FILES,'workspace.blood','app/package.blood'}and b.pinned(a.root/'app/package.blood',files['app/package.blood'])==b'Package { name: "switchblade", version: "0.1.0" }\n' and b.pinned(a.root/'workspace.blood',files['workspace.blood'])==b'Workspace { toolchain: "0.0.28", members: ["std", "app"] }\n','synthetic source manifest differs')
 summary=b.decode(b.pinned(a.syntax/'summary.json',SUMMARY));need(summary['source_unchanged']is True and summary['actual_syntax_only']is True and summary['compiler_semantic_or_test_execution']is summary['host_executed']is False and b.sha_file(a.syntax_reader)==READER and [z['path']for z in summary['rows']]==list(FILES),'actual startup syntax-only receipt differs')
 sf={}
 for z in summary['rows']:
  f=z['path'];D=a.syntax/Path(f).stem;cmd=b.decode((D/'command.json').read_bytes());rr=b.decode((D/'result.json').read_bytes())
  need(cmd['argv']==['/usr/bin/prlimit','--as=402653184','--','/usr/bin/nice','-n','19',str(a.syntax_reader),str(a.root/f),f]and cmd['cwd']==str(a.root)and cmd['env']=={'PATH':'/usr/bin:/bin','LC_ALL':'C','BLOOD_OFFLINE':'1','BLOOD_JOBS':'1','BLOOD_THREADS':'1','HOME':str(D/'home'),'TMPDIR':str(D/'tmp')} and rr['exit_code']==z['exit']==0 and rr['guard']is z['guard']is None,'actual pure parser command/response differs')
  x=b.decode(b.pinned(D/'stdout.json',z['syntax_sha256']));need(x['file']==f and x['source_sha256']==z['source_sha256']==files[f]and x['source_bytes']==(a.root/f).stat().st_size and not any(e['kind']=='unsupported'for e in x['expressions']),'actual exact syntax source differs');sf[f]=x
 en=declaration(sf[FILES[1]],ENUM);need(en['kind']=='enum'and en['visibility']=='public'and en['derives']==['Eq','Copy'],'actual original nominal identity differs')
 ty=sf[FILES[1]]['types'];fields={v['name']:[f['name']for f in v['fields']]for v in en['variants']}
 need(len(fields)==7 and all(ty[f['ty']]['name']=='u32'and not f['private_field']for v in en['variants']for f in v['fields']),'actual nominal fields type/scope differs')
 rm,rr=reviewed_match(sf[FILES[0]],(a.root/FILES[0]).read_bytes(),ROOT,fields);hm,hr=reviewed_match(sf[FILES[1]],(a.root/FILES[1]).read_bytes(),HELPER,fields)
 cases=b.decode(b.pinned(a.cases,CASE_SHA));sites=test_sites(sf[TEST],b.pinned(a.root/TEST,prep['synthetic_test_sha256']),fields,rm,hm,cases)
 receipt={'schema':'r3b-startup-source-only-independent-v1','workspace_sha256':WORKSPACE,'prepared_sha256':PREPARED,'actual_source_count':686,'actual_original_std_sha_count':681,'actual_original_source_revisions':{'Switchblade':SW,'Blood':b.COMPILER},'exact_selected_original_masks':original,'actual_syntax_summary_sha256':SUMMARY,'actual_exact_budgets':[rr,hr],'actual_enum_fields':fields,'expected_actual_authored_call_sites':sites,'actual_assertion_count':len(sites),'actual_call_counts':dict(collections.Counter(x['callee']for x in sites)),'exact_shared_case_sha256':CASE_SHA,'test_expected_runtime_results_proven':False,'native_or_compiler_executed_by_gate':False,'host_executed':False}
 print('independent startup source/actual syntax proof',b.write(a.out,receipt),receipt['actual_call_counts'])
if __name__=='__main__':main()
