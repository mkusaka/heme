"""Immutable old→new exact Facts proof receipt ancestry, data-only."""
import collections,json,hashlib
import exact_facts_offsets as offsets
def need(ok,msg):
    if not ok:raise ValueError(msg)
def canonical(obj):return json.dumps(obj,sort_keys=True,ensure_ascii=False,separators=(',',':'),allow_nan=False).encode('utf8')
def eq(x,y):return canonical(x)==canonical(y)
def key(r):return (r['id_hi'],r['id_lo'],r['specialization'],r['unit_id'])
def validate(original,revalidated,report,*,original_sha,raw_sha,compiler_source):
    # Trust no new count merely because a later receipt says accepted.
    source=offsets.source_pin(compiler_source)
    need(original['schema']==revalidated['schema']=='origin-proof-independent-actual-v1' and original['scope']==revalidated['scope']=='full' and original['actual']['stdout_sha256']==revalidated['actual']['stdout_sha256']==raw_sha and all(eq(original[k],revalidated[k]) for k in ('source','build','actual')) and not original['host_executed'] and not revalidated['host_executed'] and not original['native_linked'] and not revalidated['native_linked'] and not original['complete_application_conversion_claim'] and not revalidated['complete_application_conversion_claim'],'old/new actual proof receipt identity differs')
    note=revalidated['revalidation'];a=original['data_gate'];z=revalidated['data_gate'];need(note['schema']=='exact-Facts-ownership-offset-revalidation-v1' and note['prior_independent_gate_sha256']==original_sha and note['prior_refusal_preserved'] is True and note['old_instance_gate_unchanged'] is True and note['no_parent_or_proof_relabel'] is True and note['compiler_invoked'] is False and eq(note['facts_source_evidence'],source),'exact field revalidation provenance differs')
    need(note['prior_counts']=={'checked_instance':a['checked_instance_independent_count'],'checked_plain':a['checked_plain_independent_count']},'old exact counts differ')
    src={key(r):r for r in report['instances']};need(len(src)==len(report['instances'])==len(a['rows'])==len(z['rows']),'old/new actual receipt rows incomplete')
    allowed_change={'rows','checked_plain_independent_count','checked_plain_analysis_kind_counts','checked_plain_producer_only_or_refused','old_unavailable_now_independently_checked','old_unavailable_remaining'}
    need(set(a)==set(z) and all(eq(a[k],z[k]) for k in set(a)-allowed_change),'unrelated old/new proof aggregates changed')
    checked=[];resolved=[];kinds=collections.Counter();seen=set()
    for arow,zrow in zip(a['rows'],z['rows']):
        k=key(arow);need(k==key(zrow) and k in src and k not in seen,'actual proof identity/order differs');seen.add(k);raw=src[k]
        keep=set(arow)-{'independent_plain_proof','independent_plain_refusal'};need(set(arow)==set(zrow) and all(eq(arow[f],zrow[f]) for f in keep),'old actual status/instance proof differs')
        proof=zrow['independent_plain_proof'];previous=arow['independent_plain_proof']
        if proof is None:need(previous is None and eq(arow['independent_plain_refusal'],zrow['independent_plain_refusal']),'previous accepted proof lost/refusal changed');continue
        need(raw['status']=='checked_plain' and zrow['independent_plain_refusal'] is None,'new independent Plain status differs');p=raw['plain_proof'];g=proof['graph'];fact=offsets.verify_facts(p['place_graph'],p['ownership'],bytes.fromhex(p['facts_hex']))
        need(eq(fact,g['exact_facts_pack_fields']) and fact['facts_sha256']==p['facts_sha256'],'exact actual packed Facts field receipt differs')
        checked.append(k);kinds[proof['actual_plain_analysis_kind']]+=1
        if previous is not None:
            other=dict(proof);other['graph']=dict(g);other['graph'].pop('exact_facts_pack_fields')
            need(eq(other,previous),'prior accepted Plain proof changed beyond exact field decode')
        else:
            need(arow['independent_plain_refusal']=='projected release/loan/drop tables not unique exact packed Facts span','new Plain not previously refused solely due ambiguous fragment')
            resolved.append({'caller':zrow['caller'],'id_hi':zrow['id_hi'],'id_lo':zrow['id_lo'],'unit_id':zrow['unit_id'],'prior_independent_refusal':arow['independent_plain_refusal'],'exact_field_receipt':fact})
    need(eq(resolved,note['newly_accepted_rows']) and len(checked)==z['checked_plain_independent_count']==a['checked_plain_independent_count']+len(resolved) and dict(kinds)==z['checked_plain_analysis_kind_counts'] and z['checked_instance_independent_count']==a['checked_instance_independent_count'],'exact Facts acceptance count differs')
    need(z['checked_plain_producer_only_or_refused']==z['producer_status_counts']['checked_plain']-len(checked) and z['old_unavailable_remaining']==a['old_unavailable_remaining']-len(resolved),'proof refusal counts drift')
    return {'prior_first_independent_gate_sha256':original_sha,'checked_plain_exact_decoded':len(checked),'newly_accepted':len(resolved),'old_checked_instance_unchanged':a['checked_instance_independent_count'],'actual_raw_sha256':raw_sha,'proof_relabel':False,'parent_semantics_inferred':False}
