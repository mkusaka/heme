"""Independent exact original preset fixture static receipts and authored tests.
Source-only until real compiler outputs supplied; fail closed on unknown
semantic operations/calls, no runtime or whole-app claim.
"""
from pathlib import Path
import argparse,collections,sys
import baseline_core as b
import run_preset_actual as run
import normal8_data_gate as normal
from scope_util import owned,source_anchor,one
from scope_util import parse
from scope_fn import function
from preset_header import header
need=b.need
HISTORICAL_RUNNER='d9e6e4a6b267ced6a0afd1a8f4aa359bbafdc0a1e86c05f881885f9fb56842b8'
TARGETS={
 'glass':{'enum':'switchblade.GlassPreset','headers':{'switchblade.glass_preset_id':('fn',[('p','view','switchblade.GlassPreset')],'u64',True),'switchblade.glass_preset_from_cli':('fn',[('v','view','str')],'std.Option<switchblade.GlassPreset>',False)}},
 'accent':{'enum':'switchblade.AccentPreset','headers':{'switchblade.ACCENT_PRESET_COUNT':('const',[],'u64',False),'switchblade.AccentPreset.from_ix':('fn',[('i','view','u64')],'switchblade.AccentPreset',True),'switchblade.AccentPreset.name':('fn',[('a','view','switchblade.AccentPreset')],'str',False),'switchblade.accent_preset_from_cli':('fn',[('v','view','str')],'std.Option<switchblade.AccentPreset>',False)}}}
def phase(a,sp,m,name,csha,rsha,actual_native=False):
    D=a.out;W=D/'workspace';cmd=b.decode(b.pinned(D/(name+'.command.json'),csha));rr=b.decode(b.pinned(D/(name+'.receipt.json'),rsha))
    need(cmd['schema']==rr['schema']==1 and cmd['phase']==rr['phase']==name and cmd['kind']==rr['kind']==a.kind and cmd['cwd']==str(W)and cmd['workspace_sha256']==rr['workspace_sha256']==sp['workspace'] and cmd['source_plan_sha256']==sp['plan_sha']and cmd['cases_sha256']==sp['cases_sha']and cmd['fresh_db_absent']is True and cmd['runner_sha256']==a.runner_sha and cmd['argv']==run.args(a,sp,name) and cmd['env']==run.env_for(a,name) and cmd['tool_pins']==run.tools(a) and cmd['guards']==run.GUARDS,'actual exact static tool/argv/source/guard receipt differs')
    need(rr['actual_compiler_started']is True and rr['exit_code']==0 and rr['guard']is None and 0<rr['wall_s']<=run.GUARDS['wall_s'] and rr['command_sha256']==csha and rr['source_and_tools_unchanged']is True and rr['drift'] is None and cmd['host_application_executed']is rr['host_application_executed']is False and rr['selected_fixture_tests_executed'] is actual_native,'actual static phase not clean')
    need(b.sha_file(D/(name+'.stdout'))==rr['stdout_sha256']and b.sha_file(D/(name+'.stderr'))==rr['stderr_sha256']and b.sha_file(D/(name+'.progress'))==rr['progress_sha256']and (D/(name+'.stdout')).stat().st_size==rr['stdout_bytes'],'actual static stdout/stderr/progress receipt differs')
    run.verify_source(a,m,W);return rr
def inputs(a,sp,m):
    need(b.sha_file(a.runner)==a.runner_sha and (a.runner.resolve()==Path(run.__file__).resolve()or a.runner_sha==HISTORICAL_RUNNER),'exact runner source differs')
    D=a.out;W=D/'workspace';material=b.decode(b.pinned(D/'source-materialized.json',a.materialized_sha));need(material['schema']=='preset-exact-source-materialized-v1' and material['source_plan_sha256']==sp['plan_sha']and material['workspace_sha256']==sp['workspace']and material['actual_files']==685 and material['git_init_argv']==[str(a.git),'-C',str(W),'init','--quiet','--object-format=sha1']and material['git_init_tool_sha256']==run.GIT and material['compiler_or_test_executed']is material['host_executed']is False,'actual source materialization receipt differs')
    run.verify_source(a,m,W);source=lambda f:b.pinned(W/b.u(f),m['all_source_files'][f])
    need(all(source(f)==run.planned_bytes(a,m,f)for f in m['all_source_files']),'staged source differs previously reviewed source hashes')
    pins={row[0]:(row[1],row[2])for row in a.phase_pin};need(len(a.phase_pin)==len(pins)==len(run.PHASES)and set(pins)==set(run.PHASES),'explicit actual all phase command/receipt pins required')
    rr={ph:phase(a,sp,m,ph,*pins[ph])for ph in run.PHASES};files=sp['files']
    listed=run.selected_list(b.decode(b.pinned(D/'blood-list.stdout',rr['blood-list']['stdout_sha256'])),sp)
    surfaces={}
    for n,f in zip(('syntax-original','syntax-tests'),files):
        s=b.decode(b.pinned(D/(n+'.stdout'),rr[n]['stdout_sha256']));need(s['file']==f and s['source_sha256']==b.sha(source(f)) and s['source_bytes']==len(source(f)) and not any(x['kind']=='unsupported'for x in s['expressions']) and not s['members'],'actual exact syntax-only source shape differs');surfaces[f]=s
    rows,order=parse(b.pinned(D/'normal.stdout',rr['normal']['stdout_sha256']),source);need(order==[(f,k)for f in files for k in ('facts','syntax')],'actual normal2 source order differs')
    return source,surfaces,rows,listed,rr
def generated_derive_gate(q,s,src,source,nom,en,extra):
    # The pinned compiler records a generated Eq implementation as an
    # extra Contract, but Surface contains only the authored enum + its
    # derive list. It is metadata, not a separately accepted method body.
    expected='switchblade.Eq_for_'+nom
    need(set(extra)=={expected} and en['derives']==['Eq','Copy'] and src[en['start']:en['start']+17]==b'@derive(Eq, Copy)','actual generated derive scope differs')
    c=extra[expected]
    need(c['kind']=='impl' and c['file']==q['source_file'] and c['start']==en['start'] and c['end']<en['end'] and en['head']<=c['end'] and c['generic_count']==0 and not c['ops'] and not c['needs'] and not c['fails'] and not c['foreign'] and c['type_count']==1,'actual derived Eq stub Contract differs')
    own=owned(q,expected)
    ac=one(own['access_body_kinds'],'actual derived impl Access');need(ac['kind']=='solved_impl_ops' and ac['identity_match'] is True and ac['facts_complete'] is None and [ac['id_hi'],ac['id_lo']]==[c['id_hi'],c['id_lo']],'actual derived impl Access differs')
    ds={r['body']:r for r in own['declarations']};gs={r['body']:r for r in own['place_graphs']}
    need(set(ds)==set(gs)=={expected+'#cfg',expected+'#op:0'}and len(ds)==len(own['declarations'])==len(own['place_graphs'])==2 and all(r['phase']=='typed'and r['expression_count']==0 and r['missing_span_ops']==r['op_count'] for r in ds.values())and all(r['phase']=='typed'and r['facts_complete']is None and r['op_count']==ds[name]['op_count']and all(z['start'] is z['end'] is None for z in r['transfers'])for name,r in gs.items()),'actual derived typed-only missing-span graph shape differs')
    need(ds[expected+'#cfg']['op_count']==0 and ds[expected+'#op:0']['op_count']>0 and [z['ty']for z in ds[expected+'#op:0']['params']]==[en['canonical']]*2 and all(z['mode']=='view'for z in ds[expected+'#op:0']['params'])and ds[expected+'#op:0']['result']=='bool'and not any(own[k]for k in ('expressions','calls','fallible_terms','closure_graphs','closure_makes','spliced_call_sites','open_template_proofs','provide_checks','checked_bodies')),'actual generated derive typed graph shape differs; no checked proof allowed')

    refs={(z['provenance'],z['slot']):z for z in own['references']};need(set(refs)=={(p,i)for p in ('contract_slot','typed_slot')for i in (0,1)}and len(own['references'])==4,'actual generated derive refs differ')
    for p in ('contract_slot','typed_slot'):
        a,z=refs[p,0],refs[p,1]
        need(a['name']=='std.Eq'and a['kind']=='trait'and a['file']=='std/num.blood'and a['status']=='item_anchor' and b'@deriver(std.meta.derive_eq)\n@prelude\npub trait Eq {' in source(a['file'])[a['start']:a['end']] and z['name']==en['canonical']and z['kind']=='enum' and (z['file'],z['start'],z['end'],z['status'])==(q['source_file'],en['start'],en['end'],'item_anchor'),'actual generated trait or enum source ref differs')
    return {'actual_generated_stub_Contract_sha256':b.cj(c),'actual_stub_span':[c['start'],c['end']],'actual_ref_rows':own['references'],'actual_typed_unanchored_method_graph_present':True,'actual_unanchored_method_ops':ds[expected+'#op:0']['op_count'],'actual_derived_method_checks_or_semantics_claimed':False,'accepted_only_derived_metadata_not_execution':True}
def original_gate(a,sp,m,source,surfaces,rows):
    f=sp['files'][0];s=surfaces[f];q=rows[(f,'facts')];src=source(f);decs={d['canonical']:d for d in s['declarations']};cts={c['caller']:c for c in q['contracts']};exp=TARGETS[a.kind];en=exp['enum'];names={en,*exp['headers']}
    need(set(decs)==names and set(cts)>=names and len(decs)==len(s['declarations']) and len(cts)==len(q['contracts']),'actual exact selected original declaration set differs')
    extra={n:r for n,r in cts.items() if n not in names};derived=generated_derive_gate(q,s,src,source,en.split('.')[-1],decs[en],extra);cts={n:r for n,r in cts.items()if n in names}
    if a.kind=='glass':
        rp={r['name']:(r['start'],r['end'],r['sha256'])for r in m['exact_source_ranges']}
    else:rp={r['caller']:(*r['actual_anchor'],r['sha256'])for r in m['exact_original_declarations']}
    need(set(rp)==names,'prior exact original byte slice set differs')
    d=decs[en];c=cts[en];variants=[v['name']for v in d['variants']];need(c['kind']==d['kind']=='enum' and c['ownership']=='copy'and d['derives']==['Eq','Copy']and c['generic_count']==d['generic_count']==0 and c['private_binding']is False and d['visibility']=='public'and not c['fields']and [v['name']for v in c['variants']]==variants and len(variants)==(12 if a.kind=='glass'else 4) and all(not v['fields']and not v['private_variant']for v in c['variants'])and all(not v['fields']and not v['private_variant']for v in d['variants']),'actual selected original enum layout differs')
    proof={}
    for name,ct in cts.items():
        sd=decs[name];lo,hi,h=rp[name];need(ct['file']==f and ct['start']==lo and ct['end']==hi and b.sha(src[lo:hi])==h,'actual new source item/Contract span differs '+name);anchor=source_anchor(src,sd,lo,hi)
        d0=owned(q,name);p={'actual_Contract_sha256':b.cj(ct),'actual_source_anchor':anchor,'actual_def_id':[ct['id_hi'],ct['id_lo']],'actual_visibility':sd['visibility'],'actual_compiler_private_binding':ct['private_binding']}
        if name!=en:
            p['actual_header']=header(ct,sd,s,src,d0['references'],cts,*exp['headers'][name]);p['actual_graph']=function(q,name,src,source)
            for r in p['actual_graph']['actual_source_refs']:
                dest=cts.get(r['name'])
                if dest is not None:need((dest['file'],dest['start'],dest['end'],dest['kind'])==(r['file'],r['start'],r['end'],r['kind']),'actual target local dependency source membership differs')
                else:need(r['file'].startswith('std/')and r['name'] in ('std.Option','std.text.lower','std.text.trim'),'unreviewed original root dependency')
            need(not any(d0[k]for k in ('fallible_terms','closure_graphs','closure_makes','spliced_call_sites','open_template_proofs','provide_checks')),'actual original root effects unsupported')
            if ct['kind']=='const':
                er=one((r for r in d0['expressions']if r['phase']=='checked'and r['op']is not None),'actual constant literal root');need(er['kind']=='literal'and er['ty']=='u64'and er['literal_bits']==4 and er['traps']is False,'actual closed preset count differs')
        proof[name]=p
    proof[en]['actual_generated_derive_stub']=derived
    return cts,variants,proof
def test_gate(a,sp,m,source,surfaces,rows,cts,variants,listed):
    f=sp['files'][1];s=surfaces[f];q=rows[(f,'facts')];src=source(f);ds={d['canonical']:d for d in s['declarations']};contracts={c['caller']:c for c in q['contracts']};es={x['id']:x for x in s['expressions']};pats={x['id']:x for x in s['patterns']}
    need(set(ds)==set(contracts)==set(sp['tests'])and all(d['kind']=='test'and d['root']is not None and not d['params']and not d['attrs']and not d['has_needs']and not d['has_fails'] and not d['has_contracts'] and d['generic_count']==0 for d in ds.values()),'actual exact two authored test shape differs')
    origin=TARGETS[a.kind]['enum'];short=origin.split('.')[-1];cases=m.get('expected_authored_sites',m.get('expected_authored_call_sites'));test_info={}
    checked={};calls={};asserts={};all_refs={}
    for n,c in contracts.items():
        d=ds[n];own=owned(q,n);need(c['kind']=='test' and c['file']==f and not c['params']and not c['needs']and not c['fails']and not c['generics'] and c['generic_count']==0 and (c['start'],c['end'])==(d['start'],d['end']) and ':'.join(map(str,(c['id_hi'],c['id_lo'])))==listed[n]['id'],'actual authored test Contract/list identity differs')
        ac=one(own['access_body_kinds'],'actual test Access');need(ac['kind']=='solved_concrete'and ac['identity_match']is ac['facts_complete']is True and [ac['id_hi'],ac['id_lo']]==[c['id_hi'],c['id_lo']],'actual complete authored test Access missing')
        need(not any(own[k]for k in ('fallible_terms','closure_graphs','closure_makes','spliced_call_sites','open_template_proofs','provide_checks','value_checked_bodies')),'unexpected actual authored test effects')
        g=one((z for z in own['place_graphs']if z['phase']=='checked'),'actual test root graph');need(g['facts_complete']is True,'actual complete checked graph missing')
        ops={x['op']:x for x in own['expressions']if x['phase']=='checked'and x['op']is not None};need(set(ops)==set(range(g['op_count'])) and {x['kind']for x in ops.values()}<={'text','literal','binary','make_enum','read','fill','bind','scope_end','call','assert'},'actual checked test operation set incomplete or contains unreviewed operation');checked[n]=ops
        fnproof=function(q,n,src,source);need(not fnproof['actual_intrinsics'],'unexpected authored test intrinsic')
        for x in ops.values():
            if x['kind']=='call':
                k=(n,x['callee'],x['start'],x['end']);need(k not in calls,'ambiguous actual selected test call');calls[k]=x
            if x['kind']=='assert':
                k=(n,x['start'],x['end']);need(k not in asserts,'ambiguous actual test assertion op');asserts[k]=x
        tr=[z for z in own['references']if z['provenance']=='typed_slot'];refs={z['slot']:z for z in tr};need(len(refs)==len(tr),'actual test typed reference slot ambiguous')
        for z in own['references']:
            raw=source(z['file']);need(z['status']=='item_anchor'and 0<=z['start']<z['end']<=len(raw),'actual selected test reference source unresolved')
            if z['name'] in cts:
                r=cts[z['name']];need((z['file'],z['start'],z['end'],z['kind'])==(r['file'],r['start'],r['end'],r['kind']),'actual authored test callee/nominal exact source anchor differs')
            elif z['name']=='std.test.Asserts':need(z['file']=='std/asserts.blood'and z['kind']=='service' and raw[z['start']:z['end']].startswith(b'pub service std.r#test.Asserts'),'actual assertion service anchor differs')
            else:need(z['file'].startswith('std/')and z['name']=='std.Option','unexpected actual selected test reference')
        need(any(z['name']=='std.test.Asserts'for z in own['references']),'actual implicit assertion service not observed')
        all_refs[n]=refs;test_info[n]={'actual_def_id':[c['id_hi'],c['id_lo']],'actual_Contract_sha256':b.cj(c),'actual_complete_Access':ac,'actual_graph_sha256':b.cj(g),'actual_typed_checked_graph_validation':fnproof,'actual_refs':own['references']}
    usedcall=set();usedassert=set();sites=[];count=collections.Counter()
    def coord(x):return x['start'],x['end']
    def children(e):return [es[x]for x in e['children']]
    def nominal(node,name):
        need(node['kind']=='field'and len(node['children'])==1 and es[node['children'][0]]['kind']=='path'and es[node['children'][0]]['name']==short and node['name']==name and name in variants and src[node['start']:node['end']].decode()==short+'.'+name,'actual authored explicit nominal input differs')
    for v in cases:
        l,h=v['actual_source_call_span'];a,z=v['assert_span'];need(src[a:l]==b'assert 'and 0<=a<l<h<=z<=len(src),'actual authored assert/call source range differs')
        owner=one((d for d in ds.values()if d['start']<=a<z<=d['end']),'actual authored test owner')['canonical'];name=v['callee'];key=(owner,name,l,h);ak=(owner,a,z);need(key in calls and key not in usedcall and ak in asserts and ak not in usedassert,'actual authored selected call/assert op missing/duplicate');usedcall.add(key);usedassert.add(ak);count[owner]+=1
        op=calls[key];ass=asserts[ak];need(op['callee_kind']=='slot'and op['definition']==name and op['status']=='exact'and name in cts and op['ty']==cts[name]['result']['spell']and op['fails'] in ([],None)and op['slot'] in all_refs[owner] and all_refs[owner][op['slot']]['name']==name and len(op['args'])==1,'actual exact call argument/source/type/slot differs')
        call=one((x for x in es.values()if x['kind']in ('call','dotcall')and coord(x)==(l,h)),'actual pure parser call node');asurf=one((x for x in es.values()if x['kind']=='assert'and coord(x)==(a,z)),'actual pure parser assert node')
        need(len(asurf['children'])==1 and ass['kind']=='assert' and ass['status']=='non_value' and ass['result_temp'] is None and len(ass['args'])==1 and ass['args'][0]['ty']=='bool' and b.uint(ass['args'][0]['temp']),'actual checked assertion op shape differs')
        expr=children(asurf)[0];arg=op['args'][0];expected=v['expected'];origops=checked[owner].values()
        need(arg['mode']=='view'and b.uint(arg['temp'])and arg['use_id']is None,'actual selected argument not fresh exact viewed value')
        if 'input'in expected:
            need(call['kind']=='call' and len(call['children'])==2 and es[call['children'][0]]['kind']=='path' and es[call['children'][0]]['name']==name.split('.')[-1],'actual source direct parser call shape differs')
            x=children(call)[1];need(x['kind']=='lit'and b.decode(src[x['start']:x['end']].replace(br'\x0c',br'\f'))==expected['input'],'actual explicit string input differs')
            r=one((o for o in origops if o['kind']=='text'and coord(o)==coord(x)and o['result_temp']==arg['temp']),'actual literal string argument op');need(r['ty']==arg['ty']=='str'and r['literal_text']==expected['input'],'actual direct literal string argument mismatch')
            # Exact authored predicate source is derived from the original
            # source AST case map and checked via the actual parser.
            if expected['variant'] is None:
                need(expr['kind']=='is'and expr['children']==[call['id']] and pats[expr['pat']]['kind']=='variant' and pats[expr['pat']]['name']=='.None' and not pats[expr['pat']]['children'] and not pats[expr['pat']]['fields'] and not pats[expr['pat']]['rest'] and not pats[expr['pat']]['braced'],'actual absent Option assertion differs')
            else:
                need(expr['kind']=='binary'and expr['text']=='&&'and len(expr['children'])==2,'actual positive short-circuit assertion differs')
                left,right=children(expr);need(left['kind']==right['kind']=='is'and left['children']==[call['id']]and pats[left['pat']]['kind']=='variant' and pats[left['pat']]['name']=='.Some'and len(right['children'])==1 and pats[right['pat']]['kind']=='variant'and pats[right['pat']]['name']==short+'.'+expected['variant'],'actual positive Option and expected variant matcher differs')
                # The exact binder identity must be in the compiler parser
                # pattern, not guessed from source spelling.
                pp=pats[left['pat']];need(not pp['children'] and not pp['rest'] and not pp['braced'] and len(pp['fields'])==1 and pp['fields'][0]['name']=='0','actual Option positional pattern payload differs');children_p=[pats[pp['fields'][0]['pat']]];need(len(children_p)==1 and children_p[0]['kind']=='name'and es[right['children'][0]]['kind']=='path'and es[right['children'][0]]['name']==children_p[0]['name'],'actual positive payload binder differs')
        else:
            xs=children(call)
            if 'index'in expected:
                need(call['kind']=='dotcall'and call['name']=='from_ix'and len(xs)==2 and xs[0]['kind']=='path'and xs[0]['name']==short and xs[1]['kind']=='lit' and int(xs[1]['text'].removesuffix('u64'))==expected['index'],'actual direct source index argument differs');x=xs[1]
                r=one((o for o in origops if o['kind']=='literal'and coord(o)==coord(x)and o['result_temp']==arg['temp']),'actual exact u64 index argument op');need(r['ty']==arg['ty']=='u64'and r['literal_bits']==expected['index'],'actual checked direct index argument mismatch')
                need(expr['kind']=='is'and expr['children']==[call['id']] and pats[expr['pat']]['name']==short+'.'+expected['variant'],'actual expected direct nominal index result differs')
            else:
                x=xs[0]if 'name'in expected else xs[1];nominal(x,expected['variant']);r=one((o for o in origops if o['kind']=='make_enum'and coord(o)==coord(x)and o['result_temp']==arg['temp']),'actual fresh explicit nominal argument');need(r['ty']==arg['ty']==origin and r['member']==variants.index(expected['variant'])and not r['args'],'actual checked nominal argument ordinal differs')
                need(expr['kind']=='binary'and expr['text']=='=='and expr['children'][0]==call['id']and len(expr['children'])==2,'actual scalar equality assertion differs');z2=children(expr)[1]
                if 'name'in expected:
                    need(b.decode(src[z2['start']:z2['end']])==expected['name'],'actual display name expected source differs')
                    literal=one((x for x in origops if x['kind']=='text' and coord(x)==coord(z2)),'actual expected display literal');need(literal['ty']=='str' and literal['literal_text']==expected['name'],'actual expected checked name differs')
                else:
                    need(int(z2['text'].removesuffix('u64'))==expected['id'],'actual numeric preset expected source differs')
                    literal=one((x for x in origops if x['kind']=='literal' and coord(x)==coord(z2)),'actual expected numeric literal');need(literal['ty']=='u64' and literal['literal_bits']==expected['id'],'actual expected checked id differs')
                eq=one((x for x in origops if x['kind']=='binary'and coord(x)==coord(expr)),'actual checked scalar predicate');need(eq['ty']=='bool' and eq['operator']=='Eq' and not eq['traps']and [w['temp']for w in eq['args']]==[op['result_temp'],literal['result_temp']] and eq['result_temp']==ass['args'][0]['temp'],'actual checked scalar predicate/Assert temp wiring differs')
        leg=one((x for x in q['calls']if x['caller']==owner and x['op']==op['op']),'actual authored legacy checked call')
        need(leg['callee']==name and leg['result']==op['ty']and coord(leg)==(l,h)and not leg['fails'],'actual checked legacy authored call identity differs')
        sites.append({'source':v,'actual_test':owner,'actual_call_expr_id':op['expr_id'],'actual_call_op':op['op'],'actual_assert_op':ass['op'],'actual_argument_op_sha256':b.cj(r),'actual_source_assertion_id':asurf['id'],'actual_predicate_surface_id':expr['id'],'actual_typed_slot_ref':all_refs[owner][op['slot']]})
    need(usedcall==set(calls)and usedassert==set(asserts) and len(sites)==len(q['calls'])==sp['assertions'] and count==collections.Counter(sp['tests']),'actual authored test extra/missing checked calls/assertions')
    need({coord(x)for x in es.values()if x['kind']=='assert'}=={tuple(x['assert_span'])for x in cases},'actual source assertion cover differs')
    return {'actual_test_metadata':test_info,'actual_source_and_checked_call_argument_assertion_sites':sites,'actual_checked_call_count':len(calls),'actual_checked_assertion_count':len(asserts),'actual_source_predicate_binding_not_a_test_verdict':True,'actual_implicit_Asserts_not_claimed_absent':True,'whole_runner_effects_not_proven':True,'runtime_test_not_executed':True}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('kind',choices=run.SPECS)
    run.add_paths(p)
    for n in ('runner','gate-out'):p.add_argument('--'+n,type=Path,required=True)
    for n in ('runner-sha','materialized-sha'):p.add_argument('--'+n,required=True)
    p.add_argument('--phase-pin',nargs=3,action='append',required=True);a=p.parse_args();sp,m,cases=run.inputs(a)
    src,sf,rows,listed,rr=inputs(a,sp,m)
    validators={k:normal.validator(n)for k,n in (('contract_effects','validate-template-contract-effects-draft.py'),('place','validate-place-contract-supplement.py'),('lifetime','validate-lifetime-contract-supplement.py'))};validated={}
    for f in sp['files']:
        q=rows[(f,'facts')];validated[f]={}
        for k,g in validators.items():validated[f][k]=g.validate(q,src(f)) if k!='lifetime'else g.validate(q)
    ct,variants,orig=original_gate(a,sp,m,src,sf,rows);test=test_gate(a,sp,m,src,sf,rows,ct,variants,listed)
    out={'schema':'r3b-exact-preset-original-static-test-gate-v1','accepted':True,'kind':a.kind,'source_plan_sha256':sp['plan_sha'],'workspace_sha256':sp['workspace'],'actual_assertion_count':sp['assertions'],'actual_static_output_sha256':{ph:r['stdout_sha256']for ph,r in rr.items()},'actual_list_test_ids':{k:v['id']for k,v in listed.items()},'actual_original_source_and_Contract':orig,'actual_strict_normal2_validators':validated,'actual_authored_test_gate':test,'compiler_or_test_executed_by_gate':False,'host_executed':False,'runtime_budget_or_equivalence_claimed':False}
    print('independent exact actual preset static gate',b.write(a.gate_out,out),sp['assertions'])
if __name__=='__main__':
    try:main()
    except (ValueError,KeyError,IndexError,AssertionError,TypeError,OSError)as exc:print('REFUSED:',exc,file=sys.stderr);raise SystemExit(2)
