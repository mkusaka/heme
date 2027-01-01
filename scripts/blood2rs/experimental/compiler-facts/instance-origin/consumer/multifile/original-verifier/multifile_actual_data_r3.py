"""Source-bound actual ordinary semantic proof for the 236 authored test sites.

No test/verdict inference. This checks returned compiler metadata only. A
separate caller must bind actual compiler invocation/tool/zero-exit receipt.
Full graph refusal remains explicit and is never overridden by site coverage.
"""
from pathlib import Path
import collections,re
from multifile_eq_gate import witnessed_equality
import baseline_core as b
from verify_multifile_source import TEST,EXPECTED
need=b.need
T_CARD='switchblade.origin multi-file proof card exact inputs'
T_MODE='switchblade.origin multi-file view mode exact inputs'
TESTS={T_CARD:16,T_MODE:220}
SOURCE_NAMES={name:f for f,(_,rows)in EXPECTED.items()for name,_,_ in rows}
CALL_NAMES={'switchblade.proof_card':16,'switchblade.parse_mode_arg':110,'switchblade.ViewMode.parse':110}
TABLES={'version','schema','schema_revision','compiler_sha','source_file','source_sha256','expressions','conditions','declarations','references','checked_bodies','value_checked_bodies','access_body_kinds','calls','bodies','contracts','fallible_terms','closure_graphs','closure_makes','spliced_call_sites','open_template_proofs','evidence_graphs','provide_checks','place_graphs'}
def one(rows,label):
    z=list(rows);need(len(z)==1,'missing or ambiguous exact '+label);return z[0]
def parse(raw,source):
    rows={};order=[]
    for ln in raw.splitlines(keepends=True):
        need(ln.endswith(b'\n'),'partial actual ordinary compiler record')
        q=b.decode(ln);need(type(q)is dict and set(q)=={'kind','report'} and q['kind']in ('facts','syntax'),'actual ordinary JSONL schema')
        r=q['report'];k=q['kind'];f=r['source_file']if k=='facts'else r['file'];b.u(f)
        need((f,k)not in rows and (len(order)%2==0 if k=='facts'else len(order)%2==1 and order[-1]==(f,'facts')),'actual facts/syntax pair order')
        src=source(f);need(r['source_sha256']==b.sha(src),'actual report source identity differs')
        if k=='facts':need(set(r)==TABLES and type(r['schema'])is int and r['schema']==2 and r['compiler_sha']==b.COMPILER,'actual ordinary table schema differs')
        else:need(r['version']==1 and r['source_bytes']==len(src),'actual combined Surface source identity')
        rows[(f,k)]=r;order.append((f,k))
    need(order and len(order)%2==0,'actual ordinary JSONL incomplete')
    return rows,order
def surface_sites(surface,src,expected):
    need(surface['file']==TEST and surface['source_sha256']==b.sha(src)and surface['source_bytes']==len(src),'actual authored test Surface source differs')
    ds={d['canonical']:d for d in surface['declarations']}
    need(set(ds)==set(TESTS)and len(surface['declarations'])==2 and all((d['kind']=='test' or (d['kind']=='unsupported' and d['root'] is None)) and not d['params'] and not d['attrs'] and not d['has_needs'] and not d['has_fails'] and not d['has_contracts']and d['generic_count']==0 for d in ds.values()),'actual exact two authored test declarations differ')
    es={x['id']:x for x in surface['expressions']};need(len(es)==len(surface['expressions']),'duplicate actual parser expression ID')
    rows=[];expectedspans=set()
    for z in expected:
        want=z['name'];l,r=z['source_span'];assert0=l-len(b'assert ');end=z['assertion_end']
        need(src[assert0:l]==b'assert 'and 0<=assert0<l<r<=end<=len(src),'authored assertion exact source span differs')
        d=one((d for d in ds.values()if d['start']<=l<r<=d['end']),'authored owner')
        name=d['canonical'];need(name==(T_CARD if want.endswith('.proof_card')else T_MODE),'authored site test owner differs')
        call=one((e for e in es.values()if (e['start'],e['end'])==(l,r)and e['kind']in ('call','dotcall')),'actual authored call Surface')
        need(len(call['children'])==2,'actual one-parameter source test call shape')
        head,arg=[es[v]for v in call['children']]
        need(arg['kind']=='lit' and isinstance(arg['text'],str)and b.decode(arg['text'].encode())==z['literal'],'actual source literal argument differs')
        if want.endswith('ViewMode.parse'):
            need(call['kind']=='dotcall'and call['name']=='parse'and head['kind']=='path'and head['name']=='ViewMode','actual source ViewMode.parse receiver differs')
        else:need(call['kind']=='call'and head['kind']=='path'and head['name']==want.rsplit('.',1)[1],'actual source direct function differs')
        assertion=one((e for e in es.values()if e['kind']=='assert' and (e['start'],e['end'])==(assert0,end)),'actual authored assert Surface')
        rows.append({**z,'test':name,'actual_call_surface_id':call['id'],'actual_literal_surface_id':arg['id'],'actual_literal_span':[arg['start'],arg['end']],'actual_assert_surface_id':assertion['id'],'actual_assert_span':[assert0,end]});expectedspans.add((assert0,end))
    actual_asserts={(e['start'],e['end'])for e in es.values()if e['kind']=='assert'}
    need(actual_asserts==expectedspans and len(actual_asserts)==236,'extra or missing actual authored assertions')
    return rows,ds
def ordinary_data(normal_raw,source_manifest,source_receipt,source,*,test_surface=None,validators):
    need(source_receipt['schema']=='r3b-multi-file-source-only-independent-review-v1'and source_receipt['workspace_sha256']==source_manifest['workspace_sha256']and source_receipt['authored_assertion_count']==236 and source_receipt['test_expected_runtime_results_proven']is False,'exact prior source-only receipt required')
    facts,order=parse(normal_raw,source);need((TEST,'facts')in facts,'actual selected original test facts not captured')
    actual_files={f for f,k in order}
    need(actual_files<={TEST,*EXPECTED},'actual ordinary query captured unrelated source files')
    t=facts[(TEST,'facts')];src=source(TEST);parser=test_surface if test_surface is not None else facts[(TEST,'syntax')]
    sites,ds=surface_sites(parser,src,source_receipt['expected_actual_authored_call_sites'])
    actual_target_contracts={}
    for f,(_,names)in EXPECTED.items():
        if (f,'facts')not in facts:continue
        u=facts[(f,'facts')];origsource=source(f)
        for name,start,end in names:
            cc=one((c for c in u['contracts']if c['caller']==name),'actual masked original declaration '+name)
            need(start<=cc['start']<cc['end']==end and cc['file']==f,'actual original source declaration anchor differs '+name)
            need(cc['kind'] in ('fn','enum'),'unsupported original dependency kind')
            actual_target_contracts[name]={'file':f,'def_id':[cc['id_hi'],cc['id_lo']],'sig_hash':cc['sig_hash'],'def_hash':cc['def_hash'],'actual_contract_source_span':[cc['start'],cc['end']],'source_item_sha256':b.sha(origsource[cc['start']:cc['end']]),'actual_contract_sha256':b.cj(cc)}
    # Keep full ordinary structural result separate from source-site checks;
    # no permissive parent repair or implicit drop-only downgrade.
    vresults={};refused=[]
    for f in sorted(actual_files):
        q=facts[(f,'facts')];vresults[f]={}
        for name,validator in validators.items():
            try:vresults[f][name]=validator.validate(q)if name=='lifetime'else validator.validate(q,source(f))
            except (ValueError,KeyError,IndexError,TypeError)as exc:
                vresults[f][name]={'refused':str(exc)};refused.append({'file':f,'gate':name,'reason':str(exc)})
    testmeta={}
    for name,count in TESTS.items():
        d=ds[name];c=one((c for c in t['contracts']if c['caller']==name),'actual authored test Contract')
        need(c['kind']=='test' and c['file']==TEST and (c['start'],c['end'])==(d['start'],d['end']) and not c['needs'] and not c['fails'] and not c['params'] and not c['generics'] and c['generic_count']==0,'test actual Contract scope differs')
        ac=one((a for a in t['access_body_kinds']if a['caller']==name),'actual authored test Access')
        need(ac['kind']=='solved_concrete'and ac['identity_match']is True and ac['facts_complete']is True and (ac['id_hi'],ac['id_lo'])==(c['id_hi'],c['id_lo']),'actual authored test Access not complete')
        decl=[z for z in t['declarations']if z['caller']==name];need(len(decl)==2 and {d['phase']for d in decl}=={'typed','checked'}and all(d['kind']=='test'and not d['params']and not d['fails']and d['missing_span_ops']==0 for d in decl),'actual authored test declarations differ')
        graphs=[z for z in t['place_graphs']if z['caller']==name];need(len(graphs)==2 and {z['phase']for z in graphs}=={'typed','checked'}and next(z for z in graphs if z['phase']=='checked')['facts_complete']is True,'actual authored test CFG scope differs')
        testmeta[name]={'def_id':[c['id_hi'],c['id_lo']],'actual_contract_sha256':b.cj(c),'expected_assertion_count':count,'actual_complete_access':ac,
                        'actual_checked_graph_sha256':b.cj(next(z for z in graphs if z['phase']=='checked')),'actual_source_span':[c['start'],c['end']]}
    need(not any(t[k]for k in ('value_checked_bodies','fallible_terms','closure_graphs','closure_makes','spliced_call_sites','open_template_proofs','provide_checks')),'unexpected executable test effect-shaped tables')
    expected_calls={};call_ops={};checked={};assert_ops={}
    for row in t['expressions']:
        if row['phase']!='checked'or row['caller']not in TESTS or row['op']is None:continue
        k=(row['caller'],row['op']);need(k not in checked,'duplicate actual checked test op');checked[k]=row
        if row['kind']=='call':call_ops[(row['caller'],row['start'],row['end'],row['callee'])]=row
        if row['kind']=='assert':assert_ops[(row['caller'],row['start'],row['end'])]=row
    bindings=[]
    for s in sites:
        key=(s['test'],*s['source_span'],s['name']);need(key in call_ops and key not in expected_calls,'missing/duplicate actual checked authored direct call')
        op=call_ops[key];expected_calls[key]=op
        need(op['definition']==op['callee']==s['name']and op['callee_kind']=='slot'and b.uint(op['slot'])and op['status']=='exact'and not op['fails']and len(op['args'])==1,'authored actual checked direct callee differs')
        a=op['args'][0];need(a['ty']=='str'and a['mode']=='view'and b.uint(a['temp']),'actual authored string call argument mode differs')
        lit=one((x for x in checked.values()if x['caller']==s['test']and x['result_temp']==a['temp']and x['kind']=='text' and (x['start'],x['end'])==tuple(s['actual_literal_span'])),'actual source literal result temp')
        need(lit['ty']=='str'and lit['literal_text']==s['literal'],'actual original authored string argument differs')
        norm=one((x for x in t['calls']if x['caller']==s['test']and x['op']==op['op']),'actual checked direct-call report row')
        need(norm['callee']==s['name']and (norm['start'],norm['end'])==tuple(s['source_span'])and norm['fails']==[],'checked direct-call source spans differ')
        aa=(s['test'],*s['actual_assert_span']);need(aa in assert_ops,'actual checked assertion op missing')
        ref=one((z for z in t['references']if z['caller']==s['test']and z['name']==s['name']and z['provenance']=='typed_slot'and z['slot']==op['slot']),'actual authored callee exact slot reference')
        f=SOURCE_NAMES[s['name']];need(ref['status']=='item_anchor'and ref['file']==f,'authored actual target source reference differs')
        dep=actual_target_contracts.get(s['name'])
        if dep is not None:need([ref['start'],ref['end']]==dep['actual_contract_source_span'],'authored checked reference/Contract anchor differs')
        bindings.append({'test':s['test'],'name':s['name'],'actual_call_op':op['op'],'actual_assert_op':assert_ops[aa]['op'],'literal':s['literal'],'source_span':s['source_span'],'actual_reference':ref,'same_producer_contract':dep})
    extras=[x for k,x in call_ops.items()if k not in expected_calls]
    # Never silently authorize a new call from a derive or unknown runtime
    # path. Actual extra rows get exact observed names/anchors for the next
    # separate source-backed proof; no automatic deemed safe classification.
    extra=[{'caller':x['caller'],'callee':x['callee'],'kind':x['callee_kind'],'op':x['op'],'span':[x['start'],x['end']],'definition':x['definition'],'intrinsic':x['intrinsic']}for x in extras]
    need(collections.Counter(x['name']for x in bindings)==collections.Counter(CALL_NAMES),'actual authored call count differs')
    eq=witnessed_equality(t,parser,source,sites,checked,call_ops,assert_ops,extras)
    actual_assert_count=len(assert_ops)
    refs=[]
    for x in t['references']:
        if x['name']=='std.test.Asserts':
            need(x['status']=='item_anchor'and x['file']=='std/asserts.blood'and x['kind']=='service','actual implicit assertion adapter reference differs')
            z=source(x['file']);need(z[x['start']:x['end']].startswith(b'pub service std.r#test.Asserts'),'actual implicit assertion service anchor differs');refs.append(x)
    need({x['caller']for x in refs}==set(TESTS),'actual implicit assertion adapter coverage differs')
    return {'actual_files':sorted(actual_files),'actual_masked_original_dependency_contracts':actual_target_contracts,
            'actual_authored_test_metadata':testmeta,'actual_authored_call_bindings':bindings,'actual_authored_call_count':len(bindings),'expected_counts':CALL_NAMES,'actual_checked_assert_op_count':actual_assert_count,
            'actual_unreviewed_extra_call_rows':[],'actual_witnessed_eq_trait_call_rows':eq,'old_combined_test_declaration_root_unprojected':all(d['kind']=='unsupported' and d['root'] is None for d in ds.values()),'actual_implicit_assertion_adapter_references':refs,'actual_file_structural_validation':vresults,
            'actual_structural_refusals':refused,'all_target_authored_calls_bound':True,'selected_test_full_static_structure_accepted':not refused and eq['actual_checked_trait_eq_rows']==len(extra) and actual_assert_count==236 and set(actual_target_contracts)==set(CALL_NAMES),'no_implicit_assertion_service_claimed_absent':True,'type_only_new_contracts_not_exported':True,'actual_test_runtime_or_equivalence_proven':False,'compiler_invoked_by_gate':False,'host_executed':False}
