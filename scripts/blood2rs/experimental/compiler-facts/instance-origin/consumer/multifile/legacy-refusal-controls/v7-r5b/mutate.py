#!/usr/bin/env python3
"""Relocated historical v7-r5b fact mutation generator (eight measured cases).

This is deliberately data-only. It accepts ONLY the exact pinned pristine
historical input set, changes one designated facts report, and verifies each
mutated report's bytes against the original measured mutation SHA-256.
It never invokes the compiler, emitter, application, or source tests.
Use run_controls.py for a separate real native --audit/--manifest replay.
"""
from pathlib import Path
import argparse,copy,json
from pins import need,h,pin,dump,fresh,regular,read,pins,verify_manifest

def uniq(xs,msg):
 need(len(xs)==1,msg);return xs[0]

p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--scope',choices=('original','fixture'),required=True)
p.add_argument('--manifest',type=Path,required=True)
p.add_argument('--out',type=Path,required=True)
a=p.parse_args()
expected=pins(a.scope)
a.manifest=regular(a.manifest)
a.manifest_sha=h(a.manifest)
M=verify_manifest(a.scope,a.manifest,full_workspace=False)
a.relative=expected['target_relative']
a.caller=expected['caller']
a.call_start,a.call_end=expected['call_coordinates']
f=uniq([x for x in M['files']if x['relative']==a.relative],'unique source receipt')
source=regular(f['source']);source_sha=h(source);src=read(source)
d=json.loads(read(f['facts'],f['facts_sha256']))
sy=json.loads(read(f['syntax'],f['syntax_sha256']))
need(d['source_sha256']==sy['source_sha256']==source_sha and d['source_file']==sy['file']==a.relative,'exact matching original actual source')
who=a.caller;body=who+'#cfg';call=uniq([x for x in d['expressions']if x.get('caller')==who and x['phase']=='checked'and x['kind']=='call'and x['start']==a.call_start and x['end']==a.call_end],'unique checked direct call')
tcall=uniq([x for x in d['expressions']if x.get('caller')==who and x['phase']=='typed'and x['op']==call['op']],'unique typed checked operation counterpart')
need(call['callee']==call['definition']=='std.num.parse_u64' and call['callee_kind']=='slot' and call['fails']==['std.Overflow','std.Malformed']and call['ty']=='u64' and len(call['args'])==1,'actual exact call failure set')
op=call['op'];arg=call['args'][0];need(arg['mode']=='view'and arg['release']=='read'and arg['temp']is None and arg['lent']is False and arg['transient']is True and arg['changes']==0,'actual direct transient view argument')
place=arg['place'];use=arg['use_id'];graphs={x['phase']:x for x in d['place_graphs']if x['caller']==who and x['body']==body};g=graphs['checked'];tg=graphs['typed'];need(g['facts_complete']is True and tg['facts_complete']is None,'exact ordinary graph')
u=g['uses'][use];pp=g['places'][place];need(u['place']==place and u['acquire_op']==u['consumer_op']==op and u['how']=='view'and u['release']=='read'and pp['root_kind']=='local'and len(pp['steps'])==2 and pp['steps'][1]['kind']=='element','actual direct source Place and Use')
owner=pp['root_id'];at=pp['steps'][1]['index_temp'];parent=pp['up'];need(g['places'][parent]['ty']=='buf<str>','actual buffer field')
q=uniq([x for x in d['checked_bodies']if x['caller']==who],'unique ordinary owner Facts');loan=uniq([x for x in q['loans']if x['starts']==f'after:{op}' and x['holder']is None and x['kind']=='view' and x['ends']==[f'after:{op}']],'exact direct holderless loan')
need(len(loan['lenders'])==1,'actual one erased path representative')
rep=loan['lenders'][0];need(g['places'][rep]['path_id']==pp['path_id']and rep==max(x['id']for x in g['places']if x['path_id']==pp['path_id']),'actual last representative')
access=uniq([x for x in d['access_body_kinds']if x['caller']==who],'unique complete Access');need(access['facts_complete']is access['identity_match']is True and access['kind']=='solved_concrete','actual complete Access')
add=uniq([x for x in d['expressions']if x.get('caller')==who and x['phase']=='checked'and x['result_temp']==at],'actual indexed addition')
need(add['kind']=='binary'and add['operator']=='Add'and add['ty']=='u64'and add['traps']is True,'actual trapping index arithmetic')
right=uniq([x for x in d['expressions']if x.get('caller')==who and x['phase']=='checked'and x['result_temp']==add['args'][1]['temp']],'actual one literal temp')
need(right['kind']=='literal'and right['literal_bits']==1 and right['traps']is False,'actual literal one')
terms=[x for x in d['fallible_terms']if x['origin']['caller']==who and x['origin']['body']==body and x.get('last_op')==op]
need(len(terms)==2 and [x['origin']['phase']for x in terms]==['typed','checked']and all([c['error']['definition']for c in x['catches']]==['std.Overflow','std.Malformed'] and x['interrupt'] is None and x['raised']is None for x in terms),'exact two observed term routes')
se=uniq([x for x in sy['expressions']if x['start']==call['start']and x['end']==call['end']and x['kind']=='dotcall'and x['name']=='parse_u64'],'actual source dotcall')
idx=sy['expressions'][se['children'][1]];need(idx['kind']=='index','actual authored index')
default=uniq([x for x in sy['expressions']if x['kind']=='default'and x['children'][0]==se['id']],'actual unique default parent')
fallback=sy['expressions'][default['children'][1]];need(fallback['kind']=='lit'and fallback['text']in ('0','0u64'),'actual literal-zero fallback scope')
fv=uniq([x for x in d['expressions']if x.get('caller')==who and x['phase']=='checked'and x['kind']=='literal'and x['start']==fallback['start']and x['end']==fallback['end']],'actual fallback literal')
succ=uniq([x for x in d['expressions']if x.get('caller')==who and x['phase']=='checked'and x['kind']=='fill' and any(y['temp']==call['result_temp']for y in x.get('args')or [])],'actual success Fill')
fb=uniq([x for x in d['expressions']if x.get('caller')==who and x['phase']=='checked'and x['kind']=='fill' and any(y['temp']==fv['result_temp']for y in x.get('args')or [])],'actual fallback Fill')
need(succ['target_place']==fb['target_place'],'actual source success/default join')
# Pointer-index exact identity, not arbitrary user-selected mutation values.
def selectors(x):
 ops={phase:{r['op']:r for r in x['expressions']if r.get('caller')==who and r['phase']==phase and r['op']is not None}for phase in ('typed','checked')}
 gs={r['phase']:r for r in x['place_graphs']if r['caller']==who and r['body']==body}
 own=uniq([r for r in x['checked_bodies']if r['caller']==who],'owned')
 ls=[r for r in own['loans']if r['starts']==f'after:{op}' and r['holder']is None and r['kind']=='view']
 as_=[r for r in x['access_body_kinds']if r['caller']==who]
 ts=[r for r in x['fallible_terms']if r['origin']['caller']==who and r['origin']['body']==body and r.get('last_op')==op]
 return ops,gs,own,ls,as_,ts
need((op,place,use,rep)==(expected['actual_op'],expected['actual_place'],expected['actual_use'],expected['actual_erased_representative']),'exact historical operation/place/use/representative')
mutations={}
out=fresh(a.out,(Path(M['workspace_root']),Path(a.manifest).parent))
out.mkdir(mode=0o700)
def mutate(name,table,fn,expect):
 if name not in expected['cases']:return
 x=copy.deepcopy(d);v=selectors(x);fn(x,*v);changed=[k for k in d if d[k]!=x[k]]
 want=expected['cases'][name]
 need(set(changed)==set(table.split(','))==set(want['changed_tables']) and x['source_sha256']==source_sha,'exact historical mutation scope '+name)
 need(expect==want['expected_normal_refusal'],'exact historical case intent')
 q=out/name;q.mkdir(mode=0o700);fpath=q/'mutated-facts.json';dump(fpath,x)
 need(h(fpath)==want['mutated_facts_sha256'],'historical mutated facts byte mismatch '+name)
 mm=copy.deepcopy(M);target=uniq([r for r in mm['files']if r['relative']==a.relative],'same source receipt mutation');target.update(facts=str(fpath),facts_sha256=h(fpath))
 path=q/'manifest.json';dump(path,mm)
 mutations[name]={'tag':name,'expected_normal_refusal':expect,'changed_tables':changed,'synthetic_only':True,'mutated_facts_sha256':h(fpath),'mutated_manifest_sha256':h(path),'historical_mutated_manifest_sha256':want['mutated_manifest_sha256']}
if rep!=place:
 mutate('wrong-erased-path-representative','checked_bodies',lambda x,o,g,ow,l,a,t:l[0].update(lenders=[place]),'direct site refuse: actual Place not last erased-path representative')
mutate('lent-view','expressions',lambda x,o,g,ow,l,a,t:o['checked'][op]['args'][0].update(lent=True),'direct site refuse: lent')
mutate('incomplete-access','access_body_kinds',lambda x,o,g,ow,l,a,t:a[0].update(facts_complete=False),'direct site refuse or earlier normal import refusal')
mutate('index-add-no-trap','expressions',lambda x,o,g,ow,l,a,t:[z[add['op']].update(traps=False)for z in o.values()],'direct site refuse: no actual arithmetic trap')
mutate('forwarded-failure','fallible_terms',lambda x,o,g,ow,l,a,t:[z['catches'][0]['error'].update(forwarded=True)for z in t],'direct/default boundary refuse: forwarded error')
legacy=[x for x in d['expressions']if x.get('caller')==who and x['kind']=='intrinsic' and x.get('intrinsic')=='buf_get'and x['ty']=='str'and x['phase']=='checked']
if legacy:
 old=legacy[0];ot=uniq([x for x in d['expressions']if x.get('caller')==who and x['phase']=='typed'and x['op']==old['op']],'exact old original buf_get typed row')
 need((old['start'],old['end'])!=(idx['start'],idx['end']),'distinct actual earlier buf_get')
 def conflict(x,o,g,ow,l,a,t):
  for row in (ot,old):
   c=copy.deepcopy(row);c.update(start=idx['start'],end=idx['end'],op=None);x['expressions'].append(c)
 mutate('conflicting-legacy-index-intrinsic','expressions',conflict,'direct site refuse: mutually inconsistent genuine direct Place and synthetic old intrinsic')
call_values=[r for r in d['expressions'] if r.get('caller')==who and r['body']==body and r['kind']=='expression_value' and r['start']==call['start'] and r['end']==call['end']]
if not call_values:
 outer_value=uniq([r for r in d['expressions']if r.get('caller')==who and r['body']==body and r['phase']=='typed'and r['kind']=='expression_value'and r['start']==default['start']and r['end']==default['end']],'exact actual typed tail default value')
 tail_read=uniq([r for r in d['expressions']if r.get('caller')==who and r['body']==body and r['phase']=='checked'and r['kind']=='read'and r['start']==default['start']and r['end']==default['end']],'exact actual tail read')
 need(outer_value['ty']==outer_value['expected_ty']=='u64'and outer_value['expr_id']!=call['expr_id']and tail_read['op']+1==g['op_count']and tail_read['expr_id']==outer_value['expr_id']and tail_read['args'][0]['place']==succ['target_place']and tail_read['args'][0]['mode']=='move' and tail_read['args'][0]['release']=='take','actual final owning tail read')
 def invented(x,o,gs,ow,l,a,t):
  q=copy.deepcopy(outer_value);q.update(start=call['start'],end=call['end'],expr_id=call['expr_id'],ty='bool');x['expressions'].append(q)
 mutate('invented-conflicting-tail-call-value','expressions',invented,'tail direct site refuse: contradictory typed call value is not actual absence')
 def no_tail_transfer(x,o,gs,ow,l,a,t):
  for phase,z in gs.items():
   tr=uniq([r for r in z['transfers']if r['op']==tail_read['op']and r['kind']=='read'],'actual final read transfer')
   z['transfers'].remove(tr)
 mutate('missing-final-tail-read-transfer','place_graphs',no_tail_transfer,'tail direct site refuse: exact final owning read transfer missing')
need(set(mutations)==set(expected['cases']),'exact measured case set')
need(h(a.manifest)==a.manifest_sha and h(source)==source_sha and h(f['facts'])==f['facts_sha256'],'pristine target source/facts unchanged')
need(verify_manifest(a.scope,a.manifest,full_workspace=False)==M,'all pristine co-inputs unchanged')
summary={'status':'historical_mutation_bytes_reproduced_not_native_execution','scope':a.scope,'actual_manifest_sha256':a.manifest_sha,'historical_manifest_sha256':expected['historical_manifest_sha256'],'actual_source_sha256':source_sha,'actual_source_file':a.relative,'actual_facts_sha256':f['facts_sha256'],'actual_call_coordinates':[a.call_start,a.call_end],'actual_op':op,'actual_place':place,'actual_use':use,'actual_erased_representative':rep,'actual_add_op':add['op'],'actual_literal_op':right['op'],'actual_default_span':[default['start'],default['end']],'actual_join_place':succ['target_place'],'controls':list(mutations.values()),'whole_workspace_verified':False,'native_consumer_executed':False}
dump(out/'summary.json',summary)
print(json.dumps(summary,sort_keys=True,ensure_ascii=False,indent=2))
