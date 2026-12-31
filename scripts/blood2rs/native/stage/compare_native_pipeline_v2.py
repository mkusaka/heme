#!/usr/bin/env python3
"""Independent proof of direct Blood pipeline parity, never part of conversion."""
import argparse,copy,hashlib,importlib.util,io,json,subprocess,sys,tarfile
from collections import Counter
from pathlib import Path,PurePosixPath
p=argparse.ArgumentParser();p.add_argument('--heme',type=Path,required=True);p.add_argument('--direct',type=Path,required=True);p.add_argument('--legacy-scope',type=Path,required=True);p.add_argument('--spec',type=Path,required=True);p.add_argument('--stage-exe',type=Path,required=True);p.add_argument('--out',type=Path,required=True);p.add_argument('--switchblade',type=Path,required=True);p.add_argument('--blood-source',type=Path,required=True);a=p.parse_args()
t=a.heme.resolve()/'scripts/blood2rs';sys.path.insert(0,str(t))
from checked_facts import workspace_digest
from target import validate_report,validate_surface,verify_native,verify_rust
from target_closure import wire
from native_stage_import import validate_preparation
from target_native import audit_roots,allocation_projection,validate_budget_audit
def sha(data):return hashlib.sha256(data).hexdigest()
def read(path):return wire(path.read_bytes())
def fs(p):return sha(p.read_bytes())
def module(name,path):
 s=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(s);assert s and s.loader;s.loader.exec_module(m);return m
adapter=module('direct_semantic',t/'experimental/compiler-facts/run-v2.3-value-batch.py')
projection=module('direct_projection',t/'native/compiler/reproject_syntax.py')
root=a.direct.resolve();old=a.legacy_scope.resolve();dr=read(root/'receipt.json');or_=read(old/'verified/receipt.json');oe=read(old/'export/receipt.json')
assert dr['status']=='translated' and not dr['rust_checked'] and not dr['tests_executed'] and not dr['host_executed']
assert dr['origin']=='blood-native-conversion' and or_['cargo_check'] and or_['status'] in ('translated','tested')
assert dr['compiler_sha256']==oe['compiler_sha256']==or_['compiler_sha256'] and dr['revision']==oe['revision']
assert dr['semantic_exporter_sha256']==oe['exporter_sha256'] and dr['syntax_exporter_sha256']==or_['syntax_exporter_sha256']
assert dr['native_emitter_sha256']==or_['native_emitter_sha256'] and dr['adapter_patch_sha256']==oe['adapter_patch_sha256']
assert dr['spec_sha256']==fs(a.spec) and dr['workspace_sha256']==oe['workspace_sha256']==workspace_digest(root/'pinned')
stage,files,tree=validate_preparation(root,a.spec.read_bytes(),{'indexer':dr['syntax_exporter_sha256'],'compiler':dr['compiler_sha256'],'git':dr['git_sha256'],'stage':fs(a.stage_exe)})
assert all(oe.get(k)==v for k,v in stage.items() if k!='native_stage')
assert dr['stage_receipt_sha256']==fs(root/'stage/receipt.json')
assert dr['stage_checks']==stage['native_stage']['actual_check_rounds']
assert dr['sources']==[{'path':n,'sha256':sha(b)}for n,b in sorted(files.items())]
assert dr['original_sources']==[{'path':n,'sha256':oe['files'][n]['original_sha256']} for n in sorted(files)]
assert all((root/'pinned'/n).read_bytes()==(old/'export/pinned'/n).read_bytes()==b for n,b in files.items())
rawdm=read(root/'manifest.json');rawom=read(old/'verified/syntax/manifest.json');assert dr['manifest_sha256']==fs(root/'manifest.json')
assert rawdm['workspace_sha256']==dr['workspace_sha256']
assert rawom['workspace_sha256']==dr['workspace_sha256'] and fs(old/'verified/syntax/manifest.json')==or_['manifest_sha256']
# Preserve original manifests; resolve only exact archive-relative suffixes in a
# validation copy. This permits independent rechecking after relocation.
def posix(value):
 q=PurePosixPath(value);assert not q.is_absolute() and q.as_posix()==value and '..' not in q.parts and '.' not in q.parts;return q
def suffix(raw,base,rel):
 assert type(raw) is str and Path(raw).is_absolute() and Path(raw).parts[-len(rel.parts):]==rel.parts,(raw,rel)
 p=base/rel
 assert p.is_file() and not p.is_symlink() and p.resolve()==p
 return str(p)
def rebase(m,base,direct):
 m=copy.deepcopy(m); suffix_root=Path('pinned') if direct else Path('export/pinned')
 assert Path(m['workspace_root']).is_absolute() and Path(m['workspace_root']).parts[-len(suffix_root.parts):]==suffix_root.parts
 m['workspace_root']=str(base/suffix_root)
 for i,q in enumerate(m['files']):
  rel=posix(q['relative']);directory=Path('reports')/f'file-{i}' if direct else Path('verified/syntax')/rel
  facts=directory/'facts.json' if direct else Path('export/native')/rel/'facts.json'
  q['source']=suffix(q['source'],base,suffix_root/rel)
  q['facts']=suffix(q['facts'],base,facts)
  q['syntax']=suffix(q['syntax'],base,directory/'syntax.json')
 return m
dm=rebase(rawdm,root,True);om=rebase(rawom,old,False)
raw=root/'batch.stdout.jsonl';assert fs(raw)==dr['batch_raw_sha256'] and (root/'batch.exit').read_text().strip()=='0'
actual={q['relative']:q for q in dm['files']};prior={q['relative']:q for q in om['files']}
# Verify selected exact upstream blobs independently of the runtime report.
def git(repo,*args):return subprocess.check_output(['git','--no-replace-objects','--no-pager','-C',str(repo),*args])
assert git(a.switchblade,'rev-parse','--verify','HEAD').decode().strip()==dr['revision']
assert git(a.blood_source,'rev-parse','--verify','HEAD').decode().strip()==dr['compiler_sha']
for name in files:assert sha(git(a.switchblade,'cat-file','blob',dr['revision']+':'+name))==oe['files'][name]['original_sha256']
# The native command snapshots every committed std .blood from this exact
# Blood pin. Verify the full byte set independently through git archive.
std_files={}
with tarfile.open(fileobj=io.BytesIO(git(a.blood_source,'archive','--format=tar',dr['compiler_sha'],'std')),mode='r:') as archive:
 for entry in archive:
  if entry.isfile() and entry.name.endswith('.blood'):
   p=posix(entry.name);std_files[p.as_posix()]=archive.extractfile(entry).read()
assert std_files and set(std_files)=={p.relative_to(root/'pinned').as_posix() for p in (root/'pinned/std').rglob('*.blood') if p.is_file()}
for name,data in std_files.items():assert (root/'pinned'/name).read_bytes()==data

assert set(actual)==set(prior)==set(files)
facts={};syntax={};comparisons=[]
with raw.open('rb') as stream:
 for name,kind,report in adapter.decode_stream(stream,sorted(files)):
  data=files[name];q=actual[name]
  if kind=='facts':
   adapter.validate_facts(report,root/'pinned',name,data,dr['workspace_sha256'],dr['semantic_exporter_sha256'],dr['adapter_patch_sha256'])
   validate_report(report,name,data,new_value_body=True)
   direct=read(Path(q['facts']))
   adapter.validate_facts(direct,root/'pinned',name,data,dr['workspace_sha256'],dr['semantic_exporter_sha256'],dr['adapter_patch_sha256'])
   assert direct==report==read(Path(prior[name]['facts'])),name
   assert fs(Path(q['facts']))==q['facts_sha256']
   facts[name]=report
  else:
   adapter.validate_syntax(report,name,data)
   new=read(Path(q['syntax']));validate_surface(new,name,data)
   projection.verified_projection(report,new,facts[name],name,data)
   assert new==read(Path(prior[name]['syntax'])) and fs(Path(q['syntax']))==q['syntax_sha256']==prior[name]['syntax_sha256']
   comparisons.append({'file':name,'source_sha256':sha(data),'semantic_rows_exact':True,'syntax_byte_identical':True,
      'direct_semantic_sha256':q['facts_sha256'],'prior_semantic_sha256':prior[name]['facts_sha256'],'syntax_sha256':q['syntax_sha256']})
audit=read(root/'audit.json');assert dr['audit_sha256']==fs(root/'audit.json')
rq,rt=audit_roots(audit,dm);assert len(rq)==dr['declarations']==or_['all_declarations'] and rt==dr['runtime_crates']
# Independent authored Surface root identity; compiler-generated derive
# implementation semantic rows are not themselves additional authored roots.
authored=[(q['relative'],d['canonical'],d['kind'],d['start'],d['end']) for q in dm['files'] for d in read(Path(q['syntax']))['declarations']]
assert len(authored)==len(rq) and all(x[1] for x in authored)
pairs=[(x[0],x[1]) for x in authored];assert len(set(pairs))==len(pairs)
counts=Counter(x[1] for x in authored)
labels={name if counts[name]==1 else path+'::'+name for path,name in pairs}
assert len(labels)==len(rq) and labels==set(rq)
expected_alloc=allocation_projection(dm,files)
guards=validate_budget_audit(audit,expected_alloc)
orig_guard=[]
for name,row in expected_alloc:
 actual_arg=row['actual_arena_rows']
 assert len(actual_arg)==1 and len(row['projected_args'])==1 and actual_arg[0]['id']==row['projected_args'][0]['value']
 orig_guard.append({'source':name,'canonical':row['canonical'],'arg_expr_id':actual_arg[0]['id'],'arg_start':actual_arg[0]['start'],'arg_end':actual_arg[0]['end'],'max_heap_allocs':row['max_heap_allocs']})
assert dr['allocation_guard_identities']==orig_guard
assert guards==or_['verified_allocation_budget_guards']
assert or_['status']=='tested' and or_['rust_verified'] is True and or_['verify_profile']=='dev' and or_['all_cargo_dependencies_pinned'] is True
assert (root/'generated.rs').read_bytes()==(old/'verified/crate/src/lib.rs').read_bytes() and fs(root/'generated.rs')==dr['generated_rust_sha256']==or_['generated_rust_sha256']
# Re-read the original verified paired test result and exact source
# identities. This is an archived-log validation, not a fresh run.
v=old/'verified';ids=read(v/'test-identities.json');budget=read(v/'budget-identities.json')
assert ids['generated_rust_sha256']==dr['generated_rust_sha256'] and ids['checked_workspace_sha256']==dr['workspace_sha256']
original_tests={(x[0],x[1],x[3],x[4]) for x in authored if x[2]=='test'}
prior_tests={(x['source_file'],x['canonical_test_name'],*x['source_span_utf8']) for x in ids['tests']}
assert original_tests==prior_tests and len(prior_tests)==or_['verified_tests']==len(ids['tests'])
tests=[dict(source=t['source_file'],blood=t['canonical_test_name'],rust=t['rust_test_id']) for t in ids['tests']]
assert verify_native(tests,read(v/'blood-test.stdout'),release=False)==or_['native_counts']
verify_rust(tests,(v/'rust-test.stdout').read_text())
assert fs(v/'budget-identities.json')==or_['allocation_budget_audit_sha256']
assert budget['generated_sha256']==dr['generated_rust_sha256'] and budget['workspace_sha256']==dr['workspace_sha256']
assert budget['projected_budget_guards']==guards and budget['actual_original_rust_tests_passed']==len(tests)
prior_guards={(x['source_file'],*x['arg_span_utf8'],x['max_heap_allocs']) for x in budget['guards']}
assert prior_guards=={(x['source'],x['arg_start'],x['arg_end'],x['max_heap_allocs']) for x in orig_guard}
assert fs(v/'cargo-lock-provenance.json')==or_['cargo_lock_provenance_sha256'] and fs(v/'crate/Cargo.lock')==or_['cargo_lock_sha256'] and fs(v/'crate/Cargo.toml')==or_['cargo_manifest_sha256']
res={'status':'verified-direct-native-parity','direct_conversion_origin':dr['origin'],'direct_run_rust_checked':dr['rust_checked'],'prior_rust_cargo_checked':or_['cargo_check'],'original_selected_sources':len(files),
     'stage_checks':dr['stage_checks'],'declarations':dr['declarations'],'exact_source_stage':True,'selected_original_git_blobs_exact':True,'authored_root_identities_exact':True,'prior_paired_test_logs_revalidated':True,'pinned_std_git_blobs_exact':len(std_files),'prior_original_paired_tests':or_['verified_tests'],'direct_allocation_projection_exact':True,'all_actual_semantic_rows_canonical_equal':True,'all_syntax_rows_byte_identical':True,
     'generated_rust_byte_identical':True,'generated_rust_sha256':dr['generated_rust_sha256'],'workspace_sha256':dr['workspace_sha256'],'direct_receipt_sha256':fs(root/'receipt.json'),
     'prior_receipt_sha256':fs(old/'verified/receipt.json'),'budget_guard_count':guards,'files':comparisons}
a.out.write_text(json.dumps(res,sort_keys=True,indent=2)+'\n')
print(json.dumps(res,sort_keys=True))
