"""Read-only gate: selection-only stock receipt plus exact actual checked source facts."""
from pathlib import Path
from collections import Counter
import argparse,hashlib,json
from prepare_cli_probe import tree,canonical,sha,WORKSPACE_SHA
ap=argparse.ArgumentParser(description=__doc__)
for arg in ("workspace","blood-source","list-dir","static-dir","out"):ap.add_argument("--"+arg,required=True)
a=ap.parse_args()
W=Path(a.workspace);B=Path(a.blood_source);l=Path(a.list_dir);s=Path(a.static_dir);dest=Path(a.out)
if not all(x.is_absolute() and x.resolve(strict=True)==x and x.is_dir() for x in (W,B,l,s)):
    raise ValueError("noncanonical exact input directory")
if not (dest.is_absolute() and dest.parent.resolve(strict=True)==dest.parent and not dest.exists() and not dest.is_symlink()
        and all(not dest.is_relative_to(x) for x in (W,B,l,s))):
    raise ValueError("fresh separate output required")
def need(x,s):
 if not x:raise ValueError(s)
def dig(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
need(len(tree(W))==685 and sha(canonical(tree(W)))==WORKSPACE_SHA,"exact full original pure source workspace")
lp=l/'stdout.json';sr=s/'stdout.json'
need(dig(lp)=='a5062caecce9ed189f773f5cd0e332d4a8f958c5a55c8cad23102f968affb081','prior exact selection-only listing')
need(dig(sr)=='0c5224c5939f3ac14621d916bd4823b5c38d38a83894d2118393fed389999648','actual checked static facts')
for d,raw in ((l,lp),(s,sr)):
 rr=json.loads((d/'result.json').read_bytes())
 need(rr['exit_code']==0 and rr['guard'] is None and rr['source_exact'] is True and rr['raw_sha256']==dig(raw),'actual clean receipt')
names={'switchblade.origin CLI diagnostic text exact paired inputs':('7:4','switchblade.cli_problem_text',6),
       'switchblade.origin CLI value flag exact paired inputs':('7:5','switchblade.cli_takes_value',40)}
listing=json.loads(lp.read_bytes())
need(listing['ok'] is True and listing['exit_code']==0 and listing['listing'] is True
     and listing['listed']==listing['picked']==2 and listing['executed']==listing['cached']==listing['refused']==0
     and set(x['name'] for x in listing['choices'])==set(names),'exact selection and no execution')
for x in listing['choices']:
 need(x['id']==names[x['name']][0] and x['path']=='app/cli_origin_probe_tests.blood' and x['tier']==x['engine']==x['refusal']==''
      and x['process'] is False and x['observation'] is None,'listing selection only, not a reported tier')
pins={'compiler/drive/test_run/exec/core.blood':'1cea37c650c367024e8009cc8248615c2b588f70052d85d2fa71ae3f6e6e1d32',
      'compiler/drive/test_run/exec/run.blood':'0c466983a1813666c0d0b83a487e785b9d63ef877ff52d0dfdbc27feb7c77df9',
      'compiler/drive/test_run/receipt.blood':'8ea259d4e27bd5ee8415bfd314a574e2ddddaa0c1a4f0b2a0f4d4ccc0d291444'}
need(all(dig(B/f)==v for f,v in pins.items()),'pinned compiler listing semantics')
need('tier: Option<blood.query.TestTier> = .None' in (B/'compiler/drive/test_run/exec/core.blood').read_text(),'tier absent until resolved')
records=[json.loads(x) for x in sr.read_bytes().splitlines()]
facts={r['report']['source_file']:r['report'] for r in records if r['kind']=='facts'}
need(len(records)==4 and set(facts)=={'app/cli_args.blood','app/cli_origin_probe_tests.blood'},'exact actual static source files')
funcs=facts['app/cli_args.blood'];tests=facts['app/cli_origin_probe_tests.blood']
expected_funcs={'switchblade.cli_problem_text','switchblade.cli_takes_value'}
for d in facts.values():
 need(d['source_sha256']==dig(W/d['source_file']) and d['compiler_sha']=='c3b7430d145ebedb7248e0b92a86780d14c8c211','actual source identity')
 need(all(not d[k] for k in ('fallible_terms','closure_graphs','closure_makes','provide_checks','open_template_proofs','spliced_call_sites')),'no fallible/closure/provider path')
 for c in d['contracts']:
  need(c['needs']==c['fails']==c['state']==c['from_rows']==[] and c['foreign'] is c['capability'] is c['ambient_caps'] is c['intrinsic'] is c['export_name'] is None and c['generic_count']==0,'effect-free source contracts')
 for b in d['access_body_kinds']:
  need(b['kind']=='solved_concrete' and b['identity_match'] is b['facts_complete'] is True,'actual exact checked Access')
need(set(c['caller'] for c in funcs['contracts'])==expected_funcs|{'switchblade.CliProblem'} and set(c['caller'] for c in tests['contracts'])==set(names),'exact original/test declarations')
need({c['caller']:(c['kind'],str(c['id_hi'])+':'+str(c['id_lo'])) for c in tests['contracts']}=={n:('test',v[0]) for n,v in names.items()},'actual test ids')
for d,selected in ((funcs,expected_funcs),(tests,set(names))):
 need(set(b['caller'] for b in d['access_body_kinds'])==selected and
      {(b['caller'],b['phase']) for b in d['place_graphs']}=={(n,p) for n in selected for p in ('typed','checked')},
      'actual checked graph coverage')
need(not funcs['calls'] and set(r['name'] for r in funcs['references'])=={'switchblade.CliProblem','std.Show','std.text.push','std.Show_for_str'},'exact original pure refs')
need(set(r['name'] for r in tests['references'])==expected_funcs|{'switchblade.CliProblem','std.test.Asserts'},'exact test refs: only originals + assertion service')
need(Counter((r['caller'],r['callee']) for r in tests['calls'])==Counter({(n,v[1]):v[2] for n,v in names.items()}) and all(not r['fails'] for r in tests['calls']),'exact 46 selected call observations')
for phase in ('typed','checked'):
 e=[x for x in tests['expressions'] if x['phase']==phase]
 need(Counter((x['caller'],x['callee']) for x in e if x['kind']=='call')==Counter({(n,v[1]):v[2] for n,v in names.items()}),'actual typed/checked 46 test calls')
 need(Counter(x['caller'] for x in e if x['kind']=='assert')==Counter({n:v[2] for n,v in names.items()}),'actual typed/checked 46 assert operations')
 need(set(x['kind'] for x in e)<= {'expression_value','text','call','assert','literal','unary','make_enum','binary'} and all(x['intrinsic'] is None for x in e),'no other test operation kind/intrinsic')
 e=[x for x in funcs['expressions'] if x['phase']==phase]
 need(Counter((x['callee'],x['callee_kind']) for x in e if x['kind']=='call')==Counter({('std.Show.show','trait_op'):3}),'exact original trait call')
 for x in e:
  if x['kind']=='call':need(len(x['evidence'])==1 and x['evidence'][0]['definition']=='std.Show_for_str' and x['evidence'][0]['kind']=='impl','exact pure Show witness')
  if x['kind']=='intrinsic':need(x['intrinsic']=='str_push' and x['intrinsic_total'] is x['intrinsic_deterministic'] is True,'exact total deterministic string intrinsic')
 need(Counter(x['intrinsic'] for x in e if x['kind']=='intrinsic')==Counter({'str_push':2}),'exact original intrinsic count')
# The std definitions referred to by actual checked facts are the official pinned source,
# already byte-bound by every file in the original prepared-source manifest.
receipt={'schema':'actual-cli-selection-and-static-purity-v2','selection_raw_sha256':dig(lp),'static_raw_sha256':dig(sr),
'selection_result_sha256':dig(l/'result.json'),'static_result_sha256':dig(s/'result.json'),
'workspace_sha256':WORKSPACE_SHA,'selected_exactly_two_no_process':True,'listing_actual_tier_blank':True,
'actual_checked_static_source_effect_free':True,'actual_test_calls':46,'actual_test_asserts':46,
'actual_test_ids':{n:v[0] for n,v in names.items()},'compiler_source_hashes':pins,
'original_target_executed':False,'host_executed':False,'gate_scope':'exact synthetic test source, actual checked original pure bodies and expected std Show/assert refs; runner tier must be observed and verified after native execution'}
with dest.open('x') as f:json.dump(receipt,f,sort_keys=True,indent=2);f.write('\n')
print(json.dumps(receipt,sort_keys=True))
