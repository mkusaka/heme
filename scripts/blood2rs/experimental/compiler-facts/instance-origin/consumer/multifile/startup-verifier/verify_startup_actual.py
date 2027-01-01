"""Independent pure authored startup fixture static validation (source-only until actual receipts exist)."""
from pathlib import Path
import argparse,collections,sys
import baseline_core as b
import run_startup_actual as run
import verify_startup_source as sp
import normal8_data_gate as normal
from startup_scope_util import owned,one,parse
need=b.need
BUDGET={'copies':None,'allocs':0,'steps':None,'runtime':False}
def phase(a,prep,name,csha,rsha):
 D=a.run_dir;W=D/'workspace';cmd=b.decode(b.pinned(D/(name+'.command.json'),csha));rr=b.decode(b.pinned(D/(name+'.receipt.json'),rsha))
 need(cmd['schema']==1 and cmd['phase']==rr['phase']==name and cmd['cwd']==str(W) and cmd['workspace_sha256']==rr['workspace_sha256']==run.WORKSPACE and cmd['prepared_sha256']==run.PREPARED and cmd['independent_source_review_sha256']==run.SOURCE_PROOF and cmd['fresh_db_absent']is True and cmd['runner_sha256']==a.runner_sha,'exact startup run proof metadata differs')
 need(cmd['argv']==run.args_for(a.root,D,name,1638,a.reader) and cmd['env']==run.env_for(a.root,D,name) and cmd['tool_pins']==run.toolpins(a.root,a.reader) and len(cmd['tool_pins'])==len(run.PINS)+1,'exact startup offline argv/tools differ')
 need(cmd['guards']=={'as_mib':1638,'start_mem_bytes':int(6.5*2**30),'stop_mem_bytes':int(5.5*2**30),'start_disk_bytes':6*2**30,'stop_disk_bytes':5*2**30,'wall_s':180},'actual startup guards differ')
 need(rr['actual_compiler_started']is True and rr['exit_code']==0 and rr['guard']is None and 0<rr['wall_s']<=180 and rr['command_sha256']==csha and rr['source_and_tools_unchanged']is True and rr['drift'] is None and cmd['host_application_executed']is rr['host_application_executed']is rr['selected_fixture_tests_executed']is False,'actual startup static phase not clean')
 need(b.sha_file(D/(name+'.stdout'))==rr['stdout_sha256']and b.sha_file(D/(name+'.stderr'))==rr['stderr_sha256'] and b.sha_file(D/(name+'.progress'))==rr['progress_sha256'] and (D/(name+'.stdout')).stat().st_size==rr['stdout_bytes'],'actual startup static receipt payload differs')
 run.verify_source(a.original,prep);run.verify_source(W,prep)
 return rr
def data(rows,source,sr,full_surface):
 result={};refusals=[]
 validators={k:normal.validator(n)for k,n in (('contract_effects','validate-template-contract-effects-draft.py'),('place','validate-place-contract-supplement.py'),('lifetime','validate-lifetime-contract-supplement.py'))}
 for f in sp.FILES:
  q=rows[(f,'facts')];result[f]={}
  for k,m in validators.items():
   try:result[f][k]=m.validate(q,source(f))if k!='lifetime'else m.validate(q)
   except (ValueError,KeyError,TypeError,IndexError,AssertionError)as e:refusals.append({'file':f,'gate':k,'reason':str(e)})
 cts={}
 for f,(_,_,names) in sp.SPECS.items():
  q=rows[(f,'facts')]
  for name,l,z in names:
   c=one((x for x in q['contracts']if x['caller']==name),'actual selected original Contract');need((c['file'],c['start'],c['end'])==(f,l,z),'exact masked original Contract coordinates differ');cts[name]=c
 en=cts[sp.ENUM];need(en['kind']=='enum'and en['private_binding']is False and en['ownership']=='copy' and en['generic_count']==0 and [v['name'] for v in en['variants']]==['Auto','CmdSpace','OptSpace','CtrlSpace','Copilot','DoubleTap','Custom'] and b.eq({v['name']:[x['name']for x in v['fields']]for v in en['variants']},sr['actual_enum_fields'])and all(not v['private_variant']and all(not x['private_field']and x['ty']['spell']=='u32'for x in v['fields'])for v in en['variants']),'actual original nominal layout identity differs')
 need(len(en['values'])==1 and en['values'][0]['kind']=='int'and en['values'][0]['bits']==en['values'][0]['high']==0 and one((x for v in en['variants']for x in v['fields']if x['has_default']),'actual enum default key_ascii')['default_value']==0,'actual original nominal default differs')
 budget=[];app={}
 for name in (sp.ROOT,sp.HELPER):
  c=cts[name];f=c['file'];q=rows[(f,'facts')];x=owned(q,name)
  need(c['kind']=='fn'and c['budget']==BUDGET and c['generic_count']==0 and c['needs']==c['fails']==[] and c['result']['spell']=='bool'and [z['ty']['spell']for z in c['params']]==(['switchblade.SummonHotkey','switchblade.SummonHotkey','bool']if name==sp.ROOT else ['switchblade.SummonHotkey','bool']) and all(z['mode']=='view'for z in c['params']),'actual exact original budget/effect/type signature differs')
  ac=one(x['access_body_kinds'],'actual target complete Access');need(ac['kind']in ('value','solved_concrete')and ac['identity_match']is ac['facts_complete']is True and [ac['id_hi'],ac['id_lo']]==[c['id_hi'],c['id_lo']],'actual target complete Access mismatch')
  need([r['callee']for r in x['calls']]==([sp.HELPER]if name==sp.ROOT else [])and not any(r['callee']!=sp.HELPER for r in x['calls']) and not any(z.get('caller')==name for z in q['provide_checks']+q['open_template_proofs']) and not any(r['origin']['caller']==name for k in ('fallible_terms','closure_graphs','closure_makes','spliced_call_sites')for r in q[k]),'unexpected target side effects or calls')
  refs=[]
  for r in x['references']:
   need(r['status']=='item_anchor'and r['name']in (sp.ENUM,sp.HELPER),'unexpected target source dep')
   t=cts[r['name']];need((r['file'],r['start'],r['end'])==(t['file'],t['start'],t['end']),'actual direct source dependency reference differs')
   refs.append(r)
  need(any(r['name']==sp.ENUM for r in refs),'actual enum reference absent')
  app[name]={'contract_sha256':b.cj(c),'def_id':[c['id_hi'],c['id_lo']],'actual_complete_access':ac,'actual_direct_calls':x['calls'],'actual_refs':refs,'source_private':True,'compiler_private_binding':c['private_binding'],'visibility_contradiction_not_fixed':c['private_binding']is False}
  budget.append({'name':name,'source_receipt':one((d for d in sr['actual_exact_budgets']if d['name']==name),'source budget literal'),'actual_compiler_budget':c['budget'],'actual_contract_sha256':b.cj(c),'dynamic_allocator_measurement_claimed':False})
 t=rows[(sp.TEST,'facts')];q=owned(t,sp.TEST_NAME);src=source(sp.TEST)
 test=one(q['contracts'],'actual authored test Contract');d=one(full_surface['declarations'],'separately actual source test')
 need(test['kind']=='test'and test['file']==sp.TEST and (test['start'],test['end'])==(d['start'],d['end'])and not test['needs']and not test['fails']and not test['params']and not test['generics'],'actual authored test contract differs')
 a=one(q['access_body_kinds'],'actual test complete Access');need(a['kind']=='solved_concrete'and a['identity_match']is a['facts_complete']is True and [a['id_hi'],a['id_lo']]==[test['id_hi'],test['id_lo']],'actual test complete Access differs')
 g=one((x for x in q['place_graphs']if x['phase']=='checked'),'actual test checked graph')
 need(g['facts_complete']is True and not any(q[k]for k in ('open_template_proofs','fallible_terms','closure_graphs','closure_makes','spliced_call_sites','provide_checks','value_checked_bodies')),'actual test additional unsupported effects')
 actual_ops={x['op']:x for x in q['expressions']if x['phase']=='checked'and x['op']is not None};need(set(actual_ops)==set(range(g['op_count'])),'actual test checked op coverage differs')
 actual_calls={};assertops={}
 for x in actual_ops.values():
  if x['kind']=='call':
   key=(x['callee'],x['start'],x['end']);need(key not in actual_calls,'ambiguous authored checked direct call');actual_calls[key]=x
  if x['kind']=='assert':
   key=(x['start'],x['end']);need(key not in assertops,'ambiguous authored assertion');assertops[key]=x
 es={x['id']:x for x in full_surface['expressions']};refs={x['slot']:x for x in q['references']if x['provenance']=='typed_slot'}
 need(len(refs)==len([x for x in q['references']if x['provenance']=='typed_slot']),'ambiguous typed reference slot')
 def span(x):return x['start'],x['end']
 def temp_arg(actual,surface,expect):
  need(actual['mode']=='view'and b.uint(actual['temp']) and actual['use_id'] is None,'actual direct literal argument not fresh viewed temp')
  if type(expect)is bool:
   lit=one((x for x in actual_ops.values()if x['kind']=='literal'and x['result_temp']==actual['temp']and span(x)==span(surface)),'actual exact bool arg temp')
   need(actual['ty']==lit['ty']=='bool'and lit['literal_bits']==int(expect),'actual bool literal payload differs');return {'expr_id':lit['expr_id'],'actual_bits':lit['literal_bits'],'temp':actual['temp']}
  need(actual['ty']=='switchblade.SummonHotkey','actual nominal argument type differs')
  mk=one((x for x in actual_ops.values()if x['kind']=='make_enum'and x['result_temp']==actual['temp']and span(x)==span(surface)),'actual source nominal argument temp')
  ordinal=[x['name']for x in en['variants']].index(expect['variant']);need(mk['member']==ordinal and mk['ty']==actual['ty'],'actual nominal variant member index differs')
  variant=en['variants'][ordinal];need(len(mk['args'])==len(variant['fields'])==len(expect['fields']),'actual nominal explicit payload arity differs')
  field_sources={x['name']:es[x['value']]for x in surface['fields']}
  fields={}
  for z,x in zip(variant['fields'],mk['args']):
   name=z['name'];need(name in field_sources and name in expect['fields']and b.uint(x['temp']),'actual nominal field argument coordinates differ')
   lit=one((p for p in actual_ops.values()if p['kind']=='literal'and p['result_temp']==x['temp']and span(p)==span(field_sources[name])),'exact named payload literal temp')
   need(lit['ty']=='u32' and lit['literal_bits']==expect['fields'][name],'actual nominal payload literal differs')
   fields[name]={'actual_bits':lit['literal_bits'],'actual_expr_id':lit['expr_id'],'actual_temp':x['temp']}
  return {'actual_enum_member':ordinal,'actual_variant':expect['variant'],'actual_fields':fields,'actual_temp':actual['temp']}
 sites=[];usedcalls=set();usedasserts=set()
 for z in sr['expected_actual_authored_call_sites']:
  name=z['callee'];key=(name,*z['actual_call_span']);need(key in actual_calls and key not in usedcalls,'actual test direct call occurrence missing')
  op=actual_calls[key];usedcalls.add(key);need(op['callee_kind']=='slot'and op['definition']==name and op['status']=='exact'and op['ty']=='bool'and op['fails'] in ([],None)and op['slot']in refs and refs[op['slot']]['name']==name,'actual test callee/type/slot identity differs')
  rr=refs[op['slot']];h=cts[name];need(rr['status']=='item_anchor'and (rr['file'],rr['start'],rr['end'])==(h['file'],h['start'],h['end']),'actual exact authored callee reference/Contract anchor differs')
  args=[es[i]for i in z['actual_call_arg_ids']];need(len(args)==len(op['args'])==len(z['expected_args']),'actual authored arg arity differs')
  ar=[temp_arg(x,sy,ex)for x,sy,ex in zip(op['args'],args,z['expected_args'])]
  ak=tuple(z['actual_assert_span']);need(ak in assertops and ak not in usedasserts,'actual source assertion op missing/duplicate');ass=assertops[ak];usedasserts.add(ak)
  eq=es[es[z['actual_assert_surface_id']]['children'][0]];literal=es[eq['children'][1]]
  expected_lit=one((x for x in actual_ops.values()if x['kind']=='literal'and span(x)==span(literal)and x['literal_bits']==int(z['asserted_bool'])and x['ty']=='bool'),'actual authored expected bool literal')
  cmp=one((x for x in actual_ops.values()if x['kind']=='binary'and span(x)==span(eq)and x['operator']=='Eq'),'actual authored scalar bool equality')
  need([x['temp']for x in cmp['args']]==[op['result_temp'],expected_lit['result_temp']] and [x['temp']for x in ass['args']]==[cmp['result_temp']],'actual authored assertion connected to wrong bool result')
  legacy=one((x for x in q['calls']if x['op']==op['op']),'actual checked direct-call legacy row')
  need(legacy['callee']==name and span(legacy)==tuple(z['actual_call_span'])and legacy['result']=='bool'and not legacy['fails'],'actual authored legacy call source differs')
  sites.append({'source':z,'actual_call_op':op['op'],'actual_call_expr_id':op['expr_id'],'actual_assert_op':ass['op'],'actual_ref':rr,'actual_args':ar})
 need(set(actual_calls)==usedcalls and set(assertops)==usedasserts and len(q['calls'])==len(sites)==180,'actual extra/missing authored test calls/assertions')
 allrefs=[]
 for x in q['references']:
  need(x['status']=='item_anchor'and x['name'] in (sp.ROOT,sp.HELPER,sp.ENUM,'std.test.Asserts'),'unexpected original test source dependency')
  s=source(x['file']);need(0<=x['start']<x['end']<=len(s),'actual test reference source span differs')
  if x['name']=='std.test.Asserts':need(x['kind']=='service'and x['file']=='std/asserts.blood'and s[x['start']:x['end']].startswith(b'pub service std.r#test.Asserts'),'actual implicit Asserts source anchor differs')
  allrefs.append(x)
 need(any(x['name']=='std.test.Asserts'for x in allrefs),'actual implicit assertion service receipt absent')
 return {'file_validations':result,'actual_structural_refusals':refusals,'actual_static_budget_contracts':budget,'actual_original_functions':app,'actual_test_def_id':[test['id_hi'],test['id_lo']],'actual_test_contract_sha256':b.cj(test),'actual_checked_graph_sha256':b.cj(g),'actual_test_source_references':allrefs,'actual_source_argument_and_assertion_bindings':sites,'actual_test_direct_call_count':len(sites),'actual_test_assertion_op_count':len(assertops),'actual_old_combined_test_root_unprojected':any(x['canonical']==sp.TEST_NAME and x['kind']=='unsupported'for x in rows[(sp.TEST,'syntax')]['declarations']),'accepted':not refusals,'runtime_allocator_measurement_claimed':False,'whole_application_or_host_claim':False}
def main():
 p=argparse.ArgumentParser()
 for x in ('root','reader','original','prepared','source-proof','run-dir','runner','test-surface','out'):p.add_argument('--'+x,type=Path,required=True)
 for x in ('runner-sha','list-command-sha','list-receipt-sha','normal-command-sha','normal-receipt-sha'):p.add_argument('--'+x,required=True)
 a=p.parse_args();need(b.sha_file(a.runner)==a.runner_sha and (a.runner_sha=='21c50a3f9d2e06d2c03bbd811f9d2201c20dbe6559bb4317c719fea3972c3c82' or a.runner.resolve()==Path(run.__file__).resolve()),'exact startup actual runner source differs')
 prep=b.decode(b.pinned(a.prepared,run.PREPARED));sr=b.decode(b.pinned(a.source_proof,run.SOURCE_PROOF));l=phase(a,prep,'blood-list',a.list_command_sha,a.list_receipt_sha);z=phase(a,prep,'normal',a.normal_command_sha,a.normal_receipt_sha)
 listed=run.selected_list(b.decode(b.pinned(a.run_dir/'blood-list.stdout',l['stdout_sha256'])));source=lambda f:b.pinned(a.run_dir/'workspace'/b.u(f),prep['all_source_files'][f])
 rows,order=parse(b.pinned(a.run_dir/'normal.stdout',z['stdout_sha256']),source);need(order==[(f,k)for f in sp.FILES for k in ('facts','syntax')],'actual normal3 source order differs')
 surface=b.decode(b.pinned(a.test_surface,'9b562db1f6992a85b9d5a3a31fd5093d59f4ca1e75ba912417d2c9eae43b8b50'));need(surface['source_sha256']==prep['synthetic_test_sha256'],'actual separate authored test/source drift')
 proof=data(rows,source,sr,surface);expected={sp.TEST_NAME:':'.join(map(str,proof['actual_test_def_id']))};need(expected=={k:v['id']for k,v in listed.items()},'independent actual test DefId differs selection-only list')
 out={'schema':'r3b-startup-actual-static-test-gate-v1','accepted':proof['accepted'],'workspace_sha256':run.WORKSPACE,'source_review_sha256':run.SOURCE_PROOF,'actual_exporter_sha256':run.READER,'actual_selected_list_ids':expected,'list_sha256':l['stdout_sha256'],'normal_raw_sha256':z['stdout_sha256'],'actual_static_budget_contracts':proof['actual_static_budget_contracts'],'data_gate':proof,'compiler_or_test_executed_by_gate':False,'no_new_whole_application_claim':True,'host_executed':False}
 print('actual independent startup static',b.write(a.out,out),proof['accepted'],len(proof['actual_source_argument_and_assertion_bindings']));need(out['accepted'],'actual original static refusal retained')
if __name__=='__main__':
 try:main()
 except (ValueError,KeyError,TypeError,IndexError,OSError,AssertionError)as e:print('REFUSED:',e,file=sys.stderr);raise SystemExit(2)
