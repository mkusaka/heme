"""Exact selected normal function parity; caller must pin the source rule for call-free legacy body absence."""
import baseline_core as b
from scope_util import owned,one,project_args
need=b.need
def function(q,name,src,source_read):
    q=owned(q,name);h=one(q['contracts'],'actual target Contract')
    ac=one(q['access_body_kinds'],'actual target Access');need(ac['id_hi']==h['id_hi']and ac['id_lo']==h['id_lo']and ac['kind']in ('solved_concrete','value')and ac['identity_match']is ac['facts_complete']is True,'actual exact target Access not complete')
    ss={x['phase']:x for x in q['declarations']};gs={x['phase']:x for x in q['place_graphs']}
    need(set(ss)==set(gs)=={'typed','checked'} and len(q['declarations'])==len(q['place_graphs'])==2,'actual typed/checked root graph coverage differs')
    t,c=gs['typed'],gs['checked'];dt,dc=ss['typed'],ss['checked']
    need(t['facts_complete'] is None and c['facts_complete']is True and all(b.eq(dt[k],dc[k])for k in dt if k!='phase')and dt['op_count']==t['op_count']==c['op_count'] and dt['missing_span_ops']==0,'actual declaration/checked graph differs')
    need((dt['file'],dt['caller'],dt['body'],dt['start'],dt['end'])==(h['file'],name,name+'#cfg',h['start'],h['end']),'actual source anchor/CFG root differs')
    need(all(b.eq(t[k],c[k]) for k in t if k not in ('phase','facts_complete','uses'))and len(t['uses'])==len(c['uses']) and all(all(b.eq(x[k],y[k])for k in x if k!='release')for x,y in zip(t['uses'],c['uses'])),'actual typed/checked graph coordinates differ')
    op={};typedvalues=[];no_graph=[];typed_ids=set()
    for ph,g in gs.items():
        rows={}
        for x in q['expressions']:
            if x['phase']!=ph:continue
            need((x['file'],x['caller'],x['body'])==(h['file'],name,name+'#cfg') and h['start']<=x['start']<x['end']<=h['end'] and b.uint(x['expr_id']),'actual target op source span differs')
            src[x['start']:x['end']].decode('utf8')
            if ph=='typed':typed_ids.add(x['expr_id'])
            if x['op']is None:
                need(ph=='typed','unexpected non-op checked row')
                if x['kind']=='expression_value':
                    need(b.uint(x['value_id']) and b.uint(x['value_body']) and x['status']=='exact'and x['ty']is not None,'actual typed value identity differs');typedvalues.append(x)
                else:
                    need(x['kind']=='source_expression'and x['status']=='no_graph_op'and all(x[k]is None for k in x if k not in ('file','caller','body','expr_id','start','end','phase','kind','status')),'unreviewed non-op source row')
                    no_graph.append(x)
                continue
            i=x['op'];need(b.uint(i,g['op_count'])and i not in rows,'actual op id absent/duplicate')
            rows[i]=x;need(x['result_temp'] is None or b.uint(x['result_temp'],g['temp_count']),'actual result temp outside graph')
            for a in (x['args'] or []):
                for k,count in (('use_id','use_count'),('temp','temp_count'),('local','local_count'),('place','place_count')):
                    need(a[k]is None or b.uint(a[k],g[count]),'actual arg coordinate outside graph '+k)
                if a['use_id']is not None:
                    use=g['uses'][a['use_id']]
                    need(use['place']==a['place']and use['release']==a['release'],'actual argument place/release differs')
        need(set(rows)==set(range(g['op_count'])),'actual target op coverage incomplete')
        op[ph]=rows
    # Pinned producer expression_count is source-map ExprId arena length,
    # exporter_source_values may have multiple rows per original ID.
    # Every actual row stays in original order, no invented type for no_graph_op.
    need(typed_ids==set(range(dt['expression_count'])),'actual source ExprId arena coverage incomplete')
    ngids={x['expr_id']for x in no_graph}
    need(len(ngids)==len(no_graph)and not ngids&({x['expr_id']for x in typedvalues}|{x['expr_id']for x in op['typed'].values()}),'actual no_graph_op not disjoint source-only rows')
    need(all(all(b.eq(x[k],op['checked'][i][k])for k in x if k not in ('phase','args'))and b.eq(project_args(x['args']or[]),project_args(op['checked'][i]['args']or[]))for i,x in op['typed'].items()),'actual normal semantic op/argument identity drift')
    refs={};bytyped={};records=[]
    for x in q['references']:
        need(x['status']=='item_anchor'and x['provenance']in ('typed_slot','contract_slot','types_walk','witness_impl','folded') and (x['provenance'] in ('types_walk','witness_impl','folded'))==(x['slot']is None),'actual target has unresolved/nonexact source reference')
        key=(x['name'],x['kind'],x['file'],x['start'],x['end'],x['provenance'],x['slot'])
        need(key not in refs,'duplicate actual target ref');refs[key]=x
        raw=source_read(x['file']);need(0<=x['start']<x['end']<=len(raw),'actual dependency anchor outside pinned source')
        if x['provenance']=='typed_slot':
            need(b.uint(x['slot'])and x['slot'] not in bytyped,'actual typed slot ambiguous');bytyped[x['slot']]=x
        records.append({**x,'actual_source_sha256':b.sha(raw),'actual_source_item_sha256':b.sha(raw[x['start']:x['end']])})
    calls=[x for x in op['checked'].values()if x['kind']=='call'];need(len(calls)==len(q['calls']),'actual target call count mismatch')
    bound=[]
    for x in q['calls']:
        p=one((z for z in calls if z['op']==x['op']),'actual individual call operation')
        need((x['file'],x['caller'],x['start'],x['end'],x['callee'],x['result'],x['fails'])==(p['file'],p['caller'],p['start'],p['end'],p['callee'],p['ty'],p['fails'])and p['callee_kind']=='slot'and p['slot']in bytyped and bytyped[p['slot']]['name']==p['callee']==p['definition'],'actual checked direct call not exact typed slot')
        need(b.eq(x['args'],[{k:z[k]for k in ('ty','mode','release','place','changes','transient','lent')}for z in p['args']]),'actual call ownership args mismatch')
        bound.append({'actual_cfg_op':p['op'],'actual_expr_id':p['expr_id'],'actual_source_span':[p['start'],p['end']],'actual_slot':p['slot'],'actual_callee':p['callee'],'actual_source_anchor':bytyped[p['slot']]})
    intr=[{k:x[k]for k in ('op','expr_id','start','end','intrinsic','intrinsic_total','intrinsic_deterministic','ty','status')}for x in op['checked'].values()if x['kind']=='intrinsic']
    own=one(q['checked_bodies'],'actual checked ownership')
    if ac['kind']=='value':
        need(q['value_checked_bodies']==[name] and not q['bodies'] and not q['calls'],'actual Access.Value source-specific legacy absence differs')
    elif not calls:
        need(not q['value_checked_bodies'] and not q['bodies'] and not q['calls'],'actual call-free Solved.Concrete legacy absence differs')
    else:
        need(not q['value_checked_bodies']and b.eq(own,one(q['bodies'],'legacy exact ownership')),'actual legacy/checked body ownership differs')
    return {'actual_access':ac,'actual_typed_ops':len(op['typed']),'actual_checked_ops':len(op['checked']),'actual_typed_values':len(typedvalues),'actual_unique_source_expr_ids':len(typed_ids),'actual_source_only_no_graph_op_rows':no_graph,'duplicate_value_rows_preserved':len(typedvalues)-len({(x['expr_id'],x['value_body'],x['value_id'])for x in typedvalues}),'actual_legacy_owner_rows_absent_by_source_rule':not q['bodies'],'value_checked_body_has_no_legacy_bodies':ac['kind']=='value','actual_typed_checked_graph_coord_equal':True,'actual_all_op_source_spans':True,'actual_direct_calls':bound,'actual_intrinsics':intr,'actual_source_refs':records,'actual_uses':c['use_count'],'actual_loans':len(own['loans']),'actual_drops':len(own['drops']),'all_scope_source_dependency_bodies_proved':False,'source_private_or_runtime_eligibility_not_promoted':True}
