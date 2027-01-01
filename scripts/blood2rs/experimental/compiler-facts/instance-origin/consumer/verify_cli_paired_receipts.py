"""Separate post-run validation of actual tier Pure from the unchanged native receipt."""
from pathlib import Path
import argparse,hashlib,json
from prepare_cli_probe import test_source,CASES_SHA,WORKSPACE_SHA,tree,canonical,sha
from generate_cli_probe_rust_tests import harness,PINS
ap=argparse.ArgumentParser(description=__doc__)
for arg in ("workspace","blood-source","static-receipt","list-dir","native-dir","rust-dir","generation-parent","out"):ap.add_argument("--"+arg,required=True)
a=ap.parse_args()
W=Path(a.workspace);B=Path(a.blood_source);L=Path(a.list_dir);N=Path(a.native_dir);RD=Path(a.rust_dir);G=Path(a.generation_parent);S=Path(a.static_receipt);dest=Path(a.out)
if not all(x.is_absolute() and x.resolve(strict=True)==x and x.is_dir() for x in (W,B,L,N,RD,G)):
    raise ValueError("noncanonical exact input directory")
if not (S.is_absolute() and S.resolve(strict=True)==S and S.is_file()):
    raise ValueError("noncanonical static receipt")
if not (dest.is_absolute() and dest.parent.resolve(strict=True)==dest.parent and not dest.exists() and not dest.is_symlink()
        and all(not dest.is_relative_to(x) for x in (W,B,L,N,RD)) and dest!=S):
    raise ValueError("fresh separate output required")
def need(x,s):
 if not x:raise ValueError(s)
def dig(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def pinned(p,h):
 need(dig(p)==h,'pinned actual evidence differs: '+p.name);return json.loads(p.read_bytes())
static=pinned(S,'e3de255b15c63795669e3be13eb3ec2a66d49b384fc2b29e9f3bf48b1ab229df')
selection=pinned(L/'stdout.json','a5062caecce9ed189f773f5cd0e332d4a8f958c5a55c8cad23102f968affb081')
execution=pinned(N/'stdout.json','9d8d26d369bfb50f5daa4e0904eb600c6603167014f85ce40d92322fb9bdbcb1')
rr=json.loads((N/'result.json').read_bytes())
need(rr['exit_code']==0 and rr['guard'] is None and rr['source_exact'] is rr['tools_exact'] is True
 and rr['raw_sha256']==dig(N/'stdout.json'),'actual clean uncached process')
p=B/'compiler/query/close/test_schema.blood'
need(dig(p)=='9e280e9687f16a3f17caee5bab757777e2969c3d234d68a507bc05eaf2654d60'
 and 'Tier 0: deterministic, no capability, no target read.' in p.read_text(),'actual official Pure tier semantics')
need(execution['ok'] is True and execution['listing'] is False and execution['requested_engine']=='native'
 and execution['picked']==execution['executed']==execution['passed']==2 and execution['cached']==execution['failed']==execution['skipped']==execution['refused']==execution['omitted']==0,'actual native pair pass counts')
need(all(execution[k]==selection[k] for k in ('head','generation','evaluated','target','compiler_hash','scope','route','source')),'actual list/run identity differs')
names=static['actual_test_ids'];need(set(x['name'] for x in execution['choices'])==set(names) and len(execution['choices'])==2,'exact tests')
for c in execution['choices']:
 o=c['observation']
 need(c['id']==names[c['name']] and c['path']=='app/cli_origin_probe_tests.blood' and c['tier']=='Pure'
  and c['engine']==o['engine']=='native' and c['cached'] is c['process'] is False and c['refusal']==''
  and c['cases']==o['ran']==1 and o['stop']=='Complete' and o['stdout']==o['stderr']=='' and len(c['cone'])==64,'actual deterministic pure test completion')
need(len(tree(W))==685 and sha(canonical(tree(W)))==WORKSPACE_SHA,"exact original verification source manifest")
cases=pinned(RD/'cases.json',CASES_SHA)
need(test_source(cases)==(W/'app/cli_origin_probe_tests.blood').read_bytes(),'actual Blood test input bytes')
rs=pinned(RD/'summary.json','7a8e0a7a00074819133458d191cb3716306109afd89c45d0190381059ce0db23')
for row in rs['rows']:
 n=row['root'];out=RD/n;generated=(G/f'expanded-cli-generate-{n}'/'generated.rs').read_bytes()
 need(hashlib.sha256(generated).hexdigest()==PINS[n][0]==row['generated_sha256'],'actual generated Rust source')
 need(generated+harness(n,cases)==(out/'test-crate.rs').read_bytes() and dig(out/'test-crate.rs')==PINS[n][1]==row['test_crate_sha256'],'exact same-case test source and generated prefix')
 tests=json.loads((out/'tests/result.json').read_bytes());build=json.loads((out/'build/result.json').read_bytes())
 need(all(x['exit_code']==0 and x['guard'] is None for x in (tests,build)) and row['rust_test_pass'] is True
  and '1 passed; 0 failed' in (out/'tests/stdout.json').read_text(),'actual Rust test pass')
receipt={'schema':'actual-paired-pure-cli-synthetic-inputs-v1','original_switchblade_revision':'2398cb866bc79787ecbebb255540b96c3591e1c4',
  'original_declaration_bytes_preserved':True,'source_workspace_sha256':WORKSPACE_SHA,'same_synthetic_cases_sha256':CASES_SHA,
  'actual_blood_native_tests':2,'actual_rust_native_tests':2,'same_input_assertions':46,'actual_blood_tier':'Pure','actual_blood_cached':0,'actual_process_tests':0,
  'list_raw_sha256':dig(L/'stdout.json'),'native_raw_sha256':dig(N/'stdout.json'),'native_result_sha256':dig(N/'result.json'),
  'static_purity_receipt_sha256':dig(S),'rust_summary_sha256':dig(RD/'summary.json'),
  'stock_tier_source_sha256':dig(p),'prior_strict_list_and_targetpure_only_postcheck_refusals_preserved':True,
  'paired_synthetic_inputs_passed':True,'authored_original_test_claim':False,'full_application_conversion_claim':False,'host_executed':False}
with dest.open('x') as f:json.dump(receipt,f,sort_keys=True,indent=2);f.write('\n')
print(json.dumps(receipt,sort_keys=True))
