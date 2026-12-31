#!/usr/bin/env python3
"""Independent proof of direct Blood pipeline parity, never part of conversion."""
import argparse,hashlib,importlib.util,json,sys
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--heme',type=Path,required=True);p.add_argument('--direct',type=Path,required=True);p.add_argument('--legacy-scope',type=Path,required=True);p.add_argument('--spec',type=Path,required=True);p.add_argument('--stage-exe',type=Path,required=True);p.add_argument('--out',type=Path,required=True);a=p.parse_args()
t=a.heme.resolve()/'scripts/blood2rs';sys.path.insert(0,str(t))
from checked_facts import workspace_digest
from target import validate_report,validate_surface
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
dm=read(root/'manifest.json');om=read(old/'verified/syntax/manifest.json');assert dr['manifest_sha256']==fs(root/'manifest.json')
assert dm['workspace_root']==str(root/'pinned') and dm['workspace_sha256']==dr['workspace_sha256']
raw=root/'batch.stdout.jsonl';assert fs(raw)==dr['batch_raw_sha256'] and (root/'batch.exit').read_text().strip()=='0'
actual={q['relative']:q for q in dm['files']};prior={q['relative']:q for q in om['files']}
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
guards=validate_budget_audit(audit,allocation_projection(dm,files))
assert (root/'generated.rs').read_bytes()==(old/'verified/crate/src/lib.rs').read_bytes() and fs(root/'generated.rs')==dr['generated_rust_sha256']==or_['generated_rust_sha256']
res={'status':'verified-direct-native-parity','direct_conversion_origin':dr['origin'],'direct_run_rust_checked':dr['rust_checked'],'prior_rust_cargo_checked':or_['cargo_check'],'original_selected_sources':len(files),
     'stage_checks':dr['stage_checks'],'declarations':dr['declarations'],'exact_source_stage':True,'all_actual_semantic_rows_canonical_equal':True,'all_syntax_rows_byte_identical':True,
     'generated_rust_byte_identical':True,'generated_rust_sha256':dr['generated_rust_sha256'],'workspace_sha256':dr['workspace_sha256'],'direct_receipt_sha256':fs(root/'receipt.json'),
     'prior_receipt_sha256':fs(old/'verified/receipt.json'),'budget_guard_count':guards,'files':comparisons}
a.out.write_text(json.dumps(res,sort_keys=True,indent=2)+'\n')
print(json.dumps(res,sort_keys=True))
