#!/usr/bin/env python3
"""Independent static audit of exactly one original authored pure fixture test.

The assertion adapter reference is reported, not hidden. No test execution,
no assertion-verdict inference, no host-effect claim for the whole runner.
"""
from pathlib import Path
import argparse,sys
import verify_r3b_report as r
b=r.b;need=b.need
TEST='app.explicit stateless local provider returns scalar'
FILE='app/provide_tests.blood'
def verify(a):
    prior=b.decode(b.pinned(a.prior,a.prior_sha));run=b.decode(b.pinned(a.run_receipt,a.run_sha));man=b.decode(b.pinned(a.manifest,a.manifest_sha));prep=b.decode(b.pinned(a.prepared,a.prepared_sha));root=a.root
    need(prior['schema']=='r3b-new-additive-source-independent-actual-v1' and prior['actual']['actual_result_sha256']==a.run_sha and prior['actual']['actual_manifest_sha256']==a.manifest_sha and prior['actual']['actual_prepared_source_receipt_sha256']==a.prepared_sha and prior['host_executed'] is prior['native_linked'] is False,'prior exact new scope receipt differs')
    data=prior['data_gate'];need(data['independently_checked_counts']=={'checked_plain':1,'checked_layer_op':1} and data['all_selected_cone_proofs_independently_checked'] is True and len(data['actual_exact_root_direct_call_cone']['actual_ready_direct_call_closure'])==2 and data['new_independent_proof_refusals']==[],'actual pure root direct-call proof unavailable')
    need(man['workspace_root']==str(root) and man['workspace_sha256']==prep['workspace_sha256']==b.workspace_digest(root)==run['workspace_sha256'],'actual exact additive source workspace differs')
    for f in (FILE,'app/provide.blood','std/asserts.blood'):b.pinned(root/f,prep['workspace_files'][f])
    m=next(z for z in man['files'] if z['relative']==FILE);sr=b.decode(b.pinned(Path(m['syntax']),m['syntax_sha256']));q=b.decode(b.pinned(Path(m['facts']),m['facts_sha256']))
    raw=b.pinned(a.normal,a.normal_sha);need(a.normal_sha==run['normal_sha256']==prior['actual']['actual_normal_sha256'],'actual normal batch pin differs')
    inner=[ln[len(b'{"kind":"facts","report":'):-1] for ln in raw.splitlines() if b.decode(ln)['kind']=='facts' and b.decode(ln)['report']['source_file']==FILE]
    need(len(inner)==1 and b.sha(inner[0])==m['facts_sha256'] and b.eq(b.decode(inner[0]),q),'test report not exact actual inner bytes')
    src=b.pinned(root/FILE,prep['workspace_files'][FILE]);need(sr['file']==q['source_file']==FILE and sr['source_sha256']==q['source_sha256']==b.sha(src),'actual test source mismatch')
    need(len(sr['declarations'])==1 and not sr['members'],'exact single authored test expected')
    d=sr['declarations'][0];need(d['kind']=='test' and d['canonical']==TEST and not d['has_needs'] and not d['has_fails'] and not d['has_contracts'] and not d['params'] and not d['attrs'] and d['generic_count']==0 and not d['generic_params'],'authored test needs/attrs/effects shape differs')
    e={x['id']:x for x in sr['expressions']};need(list(e)==list(range(6)) and d['root']==5,'unexpected authored test expression graph')
    need(e[5]['kind']=='block' and e[5]['children']==[] and e[5]['tail']==4 and e[4]['kind']=='assert' and e[4]['children']==[3] and e[3]['kind']=='binary' and e[3]['text']=='==' and e[3]['children']==[1,2] and e[1]['kind']=='call' and e[1]['children']==[0] and e[0]['kind']=='path' and e[0]['name']=='main' and e[2]['kind']=='lit' and e[2]['text']=='1u64','actual test not exact single assertion root call')
    need(src[e[1]['start']:e[1]['end']]==b'main()' and src[e[2]['start']:e[2]['end']]==b'1u64' and src[e[3]['start']:e[3]['end']]==b'main() == 1u64','authored original test source spans differ')
    need(len(q['contracts'])==1,'actual test checked Contract absent')
    c=q['contracts'][0];need(c['kind']=='test' and c['caller']==TEST and c['file']==FILE and (c['start'],c['end'])==(d['start'],d['end']) and not c['params'] and not c['needs'] and not c['fails'] and not c['fields'] and c['generic_count']==0 and not c['generics'],'actual test Contract not exact pure authored signature')
    bdy=TEST+'#cfg';access=q['access_body_kinds'];need(len(access)==1 and access[0]=={'file':FILE,'caller':TEST,'body':bdy,'id_hi':c['id_hi'],'id_lo':c['id_lo'],'kind':'solved_concrete','identity_match':True,'facts_complete':True},'actual test complete Access receipt missing')
    decl=q['declarations'];need(len(decl)==2 and [z['phase'] for z in decl]==['typed','checked'] and all(z['caller']==TEST and z['body']==bdy and z['kind']=='test' and z['file']==FILE and not z['params'] and not z['locals'] and z['result']=='()' and not z['fails'] and z['op_count']==5 and z['expression_count']==4 and z['missing_span_ops']==0 and (z['start'],z['end'])==(d['start'],d['end'])for z in decl),'actual test typed/checked declaration differs')
    op_by={}
    for ph in ('typed','checked'):
        x=[z for z in q['expressions'] if z['phase']==ph and z['op'] is not None];need([z['op']for z in x]==list(range(5)) and all(z['caller']==TEST and z['body']==bdy and z['file']==FILE for z in x),'actual test operations not exact dense')
        op_by[ph]=x
    need(b.eq([{k:v for k,v in z.items() if k!='phase'}for z in op_by['typed']],[{k:v for k,v in z.items() if k!='phase'}for z in op_by['checked']]),'test typed/checked operation rows differ')
    call,lit,eq,assertion,unit=op_by['checked']
    need(call['kind']=='call' and call['callee']=='app.main' and call['definition']=='app.main' and call['callee_kind']=='slot' and call['slot']==1 and call['ty']=='u64' and call['status']=='exact' and call['result_temp']==0 and call['args']==call['fails']==call['evidence']==call['type_args']==[] and (call['start'],call['end'])==(e[1]['start'],e[1]['end']),'actual test call differs')
    need(lit['kind']=='literal' and lit['ty']=='u64' and lit['status']=='exact' and lit['literal_bits']==1 and lit['result_temp']==1 and lit['traps'] is False and lit['args']==[] and (lit['start'],lit['end'])==(e[2]['start'],e[2]['end']),'actual test literal differs')
    need(eq['kind']=='binary' and eq['operator']=='Eq' and eq['ty']=='bool' and eq['status']=='exact' and eq['result_temp']==2 and eq['traps'] is False and (eq['start'],eq['end'])==(e[3]['start'],e[3]['end']) and [(a['ty'],a['temp'])for a in eq['args']]==[('u64',0),('u64',1)],'actual test equality dependencies differ')
    need(assertion['kind']=='assert' and assertion['status']=='non_value' and assertion['result_temp'] is None and [(a['ty'],a['temp'])for a in assertion['args']]==[('bool',2)] and (assertion['start'],assertion['end'])==(e[4]['start'],e[4]['end']),'actual test assertion dependency differs')
    need(unit['kind']=='literal' and unit['ty']=='()' and unit['literal_bits']==0 and unit['result_temp']==3 and unit['traps'] is False and unit['expr_id']==assertion['expr_id'] and (unit['start'],unit['end'])==(e[4]['start'],e[4]['end']),'actual compiler unit result differs')
    for z in [lit,eq,assertion,unit]:need(z['callee'] is None and z['intrinsic'] is None and z['definition'] is None,'unexpected other actual caller/intrinsic')
    need(q['calls']==[{'file':FILE,'caller':TEST,'start':call['start'],'end':call['end'],'op':0,'callee':'app.main','args':[],'result':'u64','fails':[]}],'actual original test additional direct call')
    need(q['checked_bodies']==q['bodies']==[{'caller':TEST,'loans':[],'drops':[]}],'actual test ownership unexpectedly active')
    for z in q['place_graphs']:
        need(z['caller']==TEST and z['body']==bdy and z['local_count']==z['path_count']==z['place_count']==z['use_count']==0 and z['block_count']==1 and z['temp_count']==4 and z['op_count']==5 and z['type_count']==3 and all(not z[k] for k in ('locals','paths','places','uses','transfers')),'actual test graph has unexpected source operations')
    need(len(q['place_graphs'])==2 and [z['phase']for z in q['place_graphs']]==['typed','checked'] and q['place_graphs'][1]['facts_complete'] is True and all(not q[k] for k in ('value_checked_bodies','fallible_terms','closure_graphs','closure_makes','spliced_call_sites','open_template_proofs','evidence_graphs','provide_checks')),'unexpected actual test effects/projections')
    refs=q['references'];need(len(refs)==3,'unexpected actual reference count')
    implicit=[z for z in refs if z['name']=='std.test.Asserts'];roots=[z for z in refs if z['name']=='app.main']
    need(len(implicit)==1 and implicit[0]['kind']=='service' and implicit[0]['provenance']=='typed_slot' and implicit[0]['slot']==0 and implicit[0]['file']=='std/asserts.blood' and len(roots)==2 and {z['provenance']for z in roots}=={'typed_slot','types_walk'},'actual assertion adapter/reference identity differs')
    imp=implicit[0];imp_src=b.pinned(root/imp['file'],prep['workspace_files'][imp['file']]);need(imp['status']=='item_anchor' and imp_src[imp['start']:imp['end']].startswith(b'pub service std.r#test.Asserts'), 'actual implicit assertion service anchor differs')
    mp=next(z for z in man['files'] if z['relative']=='app/provide.blood');ms=b.decode(b.pinned(Path(mp['syntax']),mp['syntax_sha256']));owner=next(z for z in ms['declarations'] if z['canonical']=='app.main' and z['kind']=='fn')
    need(all(z['file']=='app/provide.blood' and z['status']=='item_anchor' and (z['start'],z['end'])==(owner['start'],owner['end']) for z in roots),'actual test root source anchor differs')
    op_effects={}
    for row in data['rows']:
        if row['producer_status']=='checked_plain':effects=row['independent_proof']['actual_full_packed_graph']['raw_effects']
        elif row['producer_status']=='checked_layer_op':effects=row['independent_proof']['actual_graph']['raw_effects']
        else:raise ValueError('unexpected root cone proof class')
        need(effects=={'deterministic':True,'host_reach':0,'may_interrupt':False},'actual root cone effects not deterministic/no host')
        op_effects[row['caller']]=effects
    return {'schema':'r3b-actual-additive-original-test-static-audit-v1','actual_prior_closed_proof_sha256':a.prior_sha,'actual_normal_sha256':a.normal_sha,'actual_test_inner_sha256':m['facts_sha256'],'actual_test_surface_sha256':m['syntax_sha256'],'actual_source_sha256':b.sha(src),'actual_test_canonical':TEST,'actual_test_def_id':[c['id_hi'],c['id_lo']],'actual_test_source_span':[d['start'],d['end']],'actual_source_assertion_span':[assertion['start'],assertion['end']],'actual_checked_call':q['calls'][0],'actual_checked_literal_bits':1,'actual_checked_scalar_equality_assertion':True,'complete_ordinary_access_receipt':access[0],'typed_and_checked_ops_exact':True,'actual_test_additional_direct_calls':0,'authored_declared_needs_fails_empty':True,'actual_contract_needs_fails_empty':True,'actual_test_ownership_loans_drops_empty':True,'implicit_assertion_adapter_reference':imp,'implicit_assertion_service_source_sha256':b.sha(imp_src[imp['start']:imp['end']]),'implicit_test_assertion_service_absence_claimed':False,'actual_root_cone_effects':op_effects,'test_full_packed_factssig_exposed':False,'whole_test_runner_effects_or_capabilities_proven':False,'assertion_verdict_claimed':False,'compiler_executed_by_gate':False,'test_executed':False,'host_executed':False}
def main():
    p=argparse.ArgumentParser()
    for n in ('root','prior','run-receipt','manifest','prepared','normal','out'):p.add_argument('--'+n,type=Path,required=True)
    for n in ('prior-sha','run-sha','manifest-sha','prepared-sha','normal-sha'):p.add_argument('--'+n,required=True)
    a=p.parse_args();print('actual test static audit',b.write(a.out,verify(a)))
if __name__=='__main__':
    try:main()
    except (ValueError,TypeError,KeyError,IndexError,AssertionError,OSError,StopIteration)as e:print('REFUSED:',e,file=sys.stderr);raise SystemExit(2)
