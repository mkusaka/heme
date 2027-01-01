"""Independent focused static witness/observation validation.

Only selected parent Parameters witness bytes remain materialized; the index
is read one bounded record at a time. The accepted index receipt is an exact
external prerequisite, not an arbitrary self-consistent JSON assertion.
Different retention compares only the actual base CheckedUnit digest,
complete Calls, and semantic DevRow identity; it is not full raw parity.
"""
from __future__ import annotations
from pathlib import Path
import collections,gc,json
import baseline_core as b
import focused_index_gate as i
import focused_wire as w
need=b.need
OBS_FIELDS={'row_index','base_checked_sha256','checked_unit_sha256','body_sha256','calls_sha256','projection_sha256','actual_dev_row_hex','checked_raw_equal','body_raw_equal','projection_raw_equal','instance'}
REPLAY_FIELDS={'schema','proof_scope','prior_index_receipt_sha256','prior_index_stream_sha256','request_sha256','replay_input_sha256','same_capture','source_files','source_storage','actual_roots_hex','close_passes','close_reads','whole_link_observed','host_executed','native_linked','observations'}
INPUT_FIELDS={'schema','index_receipt_sha256','index_stream_sha256','meta','products','parents'}
def canonical_wire(obj):return (json.dumps(obj,ensure_ascii=False,separators=(',',':'),allow_nan=False)+'\n').encode('utf8')
def trusted_index(g,streamsha):
    need(g['schema']=='blood2rs-focused-index-proof-v1'and g['accepted']is True and g['actual_compiler_exit']==0 and g['guard']is None and g['host_executed']is g['native_linked']is False and g['raw_stream_sha256']==streamsha,'no exact independently accepted actual full index')
    for k in ('all_actual_link_rows_verified','all_calls_pack_sha_recomputed','all_parent_parameters_pack_verified','all_child_request_memos_verified','actual_full_link_inputs_bound','actual_source_and_tool_pins_verified'):
        need(g[k]is True,'missing prior independent actual '+k)
    for k in ('reader_sha256','adapter_patch_sha256','source_manifest_sha256','run_receipt_sha256','workspace_sha256'):
        need(b.hash64(g[k]),'prior exact actual index source/tool pin missing')
    need(type(g['products'])is int and g['products']>0 and b.uint(g['specialized'])and g['specialized']<=g['products'],'prior actual index counts')
def extract(index,pin,req,gate,gate_pin,source_root,source_map,source_read,*,floor=None,synthetic_data_only=False):
    if not synthetic_data_only:trusted_index(gate,pin)
    files,wanted=i.validate_request(req,source_root,gate['workspace_sha256'],source_read,gate_pin)
    with i.Stream(index,pin,floor)as stream:
        first=stream.row(i.MAX_REPORT_LINE);i.keys(first,{'kind','report'},'prior report line');need(first['kind']=='report','missing exact prior report')
        envelope=first['report'];i.keys(envelope,i.REPORT_FIELDS,'prior index envelope')
        q=envelope['report'];ls=q['link_products'];need(q['entry']==req['entry']['caller']and(q['entry_hi'],q['entry_lo'])==(req['entry']['id_hi'],req['entry']['id_lo']) and q['target']==req['target'] and type(ls)is list and len(ls)==gate['products'],'prior actual original Link request differs')
        positions={};allkeys=set()
        for row_no,l in enumerate(ls):
            i.keys(l,i.origin.LINK_FIELDS,'prior Link row');k=i.identity(l);need(k not in allkeys and l['row_index']==row_no,'prior exact Link position/key differs');allkeys.add(k)
            if k in wanted:
                cur=wanted[k]
                need(l['source_origin']=='local'and i.site_norm(l['source_file'],'local',source_root,source_map)in (('verified_source',cur['file']),('literal_site',cur['file']))and all(l[z]==cur[z]for z in ('unit_id','link_unit_kind','link_unit_hash')),'focused request exact prior local source/Link identity differs')
                positions[k]=row_no
        need(set(positions)==set(wanted),'focused request missing actual prior Link key')
        del first,envelope,q,ls,allkeys;gc.collect()
        m=stream.row(2*i.MAX_LINK+2*1024**2);i.keys(m,i.META_FIELDS,'prior meta')
        need(m['kind']=='meta'and m['workspace_sha256']==req['workspace_sha256']and m['target']==req['target']and m['entry']==req['entry'],'focused witness prior meta identity differs')
        rows={};parents_needed=set();bypos=set(positions.values())
        for row_no in range(gate['products']):
            p=stream.row(256*1024);i.keys(p,i.PRODUCT_FIELDS,'prior product metadata');need(p['kind']=='product'and p['row_index']==row_no,'prior product order changed')
            if row_no in bypos:
                rows[row_no]=p
                if p['parent_row_index']is not None:parents_needed.add(p['parent_row_index'])
        parents={};order=[];total=0
        # A read-only pass over earlier accepted exact index (same raw SHA),
        # retain only actually requested children's parent witness records.
        for _ in range(gate['parent_rows']):
            p=stream.row(4*i.MAX_PARENT+4*1024**2);i.keys(p,i.PARENT_FIELDS,'prior parent metadata');at=p['row_index']
            need(p['kind']=='parent'and b.uint(at,gate['products'])and(not order or at>order[-1]),'prior parent record order changed')
            order.append(at);total+=p['calls_bytes']+p['parameters_bytes'];need(total<=i.MAX_TOTAL_PARENT,'prior parent byte cap exceeds')
            if at in parents_needed:parents[at]=p
        f=stream.row(4096);i.keys(f,i.FOOTER_FIELDS,'prior footer');need(f['kind']=='footer'and f['index_complete']is True and f['products']==gate['products']and f['specialized']==gate['specialized'] and f['parent_rows']==gate['parent_rows']and f['parameter_bytes']==total,'prior complete footer differs')
        stream.finish()
    need(set(parents)==parents_needed and len(rows)==len(wanted),'focused witness omitted requested product/parent')
    selected=[rows[positions[i.identity(x)]]for x in req['products']]
    out={'schema':1,'index_receipt_sha256':gate_pin,'index_stream_sha256':pin,'meta':m,'products':selected,'parents':[parents[k]for k in sorted(parents)]}
    raw=canonical_wire(out);need(len(raw)<=i.MAX_WIRE,'focused replay wire exceeds exact 96MiB cap')
    return raw,{'selected_products':len(selected),'needed_parent_records':len(parents),'selected_parent_raw_pack_bytes':sum(p['calls_bytes']+p['parameters_bytes']for p in parents.values()),'whole_index_raw_checked':True,'new_semantic_proof':False,'compiler_launched':False}
def close_ledger(report,source_verified):
    p,r=report['close_passes'],report['close_reads']
    need(b.uint(p)and b.uint(r)and ((p>0 and r>0)or (p==r==0 and source_verified is True and report['same_capture'] is True)),'missing or incoherent actual focused host-close ledger')
    return {'actual_host_closure_walk_passes':p,'actual_host_closure_walk_observations':r,'zero_is_observed_counter_not_historical_no_work_proof':p==r==0}
def data_replay(report,req,request_sha,witness_bytes,witness_sha,index_gate,index_gate_sha,index_pin,gate,source_read,*,synthetic_data_only=False,zero_close_source_verified=False):
    if not synthetic_data_only:trusted_index(index_gate,index_pin)
    witness=b.decode(witness_bytes);i.keys(witness,INPUT_FIELDS,'focused witness input');need(witness['schema']==1 and witness['index_receipt_sha256']==index_gate_sha and witness['index_stream_sha256']==index_pin and b.sha(witness_bytes)==witness_sha,'focused witness raw receipt differs')
    i.keys(report,REPLAY_FIELDS,'actual replay report')
    need(type(report['schema'])is int and report['schema']==1 and report['proof_scope']=='product_replay_against_prior_static_link'and report['prior_index_receipt_sha256']==index_gate_sha and report['prior_index_stream_sha256']==index_pin and report['request_sha256']==request_sha and report['replay_input_sha256']==witness_sha and report['whole_link_observed']is report['host_executed']is report['native_linked']is False,'actual focused replay provenance or whole Link scope differs')
    close_ledger(report,zero_close_source_verified)
    need(b.eq(report['source_files'],req['files'])and b.eq(report['source_storage'],[{'file':s['file'],'storage':'checkout'}for s in req['files']]),'focused replay original local source set differs')
    for s in req['files']:raw=source_read(s['file']);need(b.sha(raw)==s['sha256']and len(raw)==s['bytes'],'focused actual source file bytes differ')
    newcap=[(i.identity(x),x['unit_id'])for x in sorted(req['products'],key=lambda z:w.key_order(i.identity(z)))]
    oldcap=w.parse_captures(i.hexraw(witness['meta']['capture_products_hex'],128*1024,'index capture vector'))
    same=oldcap==newcap;need(type(report['same_capture'])is bool and report['same_capture']==same,'actual same-capture flag differs')
    oldselected={x['row_index']:x for x in index_gate['selected_actual_observations']}
    expectedroots=[];results=[];counts=collections.Counter();actualbase=0
    need(type(report['observations'])is list and len(report['observations'])==len(req['products'])==len(witness['products']),'focused actual selected rows incomplete')
    for r,wit,q in zip(report['observations'],witness['products'],req['products']):
        i.keys(r,OBS_FIELDS,'focused actual observation')
        k=i.identity(q);old=w.one(i.hexraw(wit['dev_row_hex'],65536,'prior DevRow'),'dev_row')
        need(old['key']==k and old['memo']==q['unit_id']and old['link_id']==(q['link_unit_kind'],q['link_unit_hash']),'focused witness prior exact DevRow does not match request')
        new=w.one(i.hexraw(r['actual_dev_row_hex'],65536,'current DevRow'),'dev_row')
        need(all(new[z]==old[z]for z in old if z not in ('packed_span','packed_sha256','stamp')),'actual focused semantic DevRow identity differs beyond stamp')
        # The actual instance and its projection are the only requested roots.
        expectedroots.extend([((0,k[:2]),10,k[2]),((0,k[:2]),13 if old['counted']else 12,k[2])])
        need(r['row_index']==wit['row_index']and r['base_checked_sha256']==wit['base_checked_sha256'] and r['calls_sha256']==wit['calls_sha256'],'actual focused base CheckedUnit/Calls digest mismatch');actualbase+=1
        for name in ('checked_unit_sha256','body_sha256','projection_sha256'):
            need(b.hash64(r[name]),'actual focused raw digest absent')
        flags={'checked_raw_equal':r['checked_unit_sha256']==wit['checked_unit_sha256'],'body_raw_equal':r['body_sha256']==wit['body_sha256'],'projection_raw_equal':r['projection_sha256']==wit['projection_sha256']}
        need(all(type(r[k0])is bool and r[k0]==v for k0,v in flags.items()),'actual raw-equality flags contradict digests')
        if same:need(all(flags.values())and new['packed_sha256']==old['packed_sha256'],'same-capture actual raw equality failed')
        obs=r['instance'];need(all(obs[z]==q[z]for z in i.REQUEST_ROW_FIELDS)and obs['checked_unit_sha256']==r['checked_unit_sha256'],'actual focused instance identity/digest differs')
        counts[obs['status']]+=1;canon=b.cj(obs);oldobs=oldselected.get(wit['row_index'])
        old_equal=oldobs is not None and oldobs['canonical_instance_sha256']==canon
        if same:need(old_equal,'same-capture actual selected instance payload differs')
        reconstructed=i.raw_suffix(obs,gate)
        if old_equal:
            need(oldobs['caller']==obs['caller']and oldobs['status']==obs['status']and oldobs['checked_unit_sha256']==obs['checked_unit_sha256'],'focused selected old exact receipt contradiction')
        results.append({'row_index':r['row_index'],'product':list(i.product(q)),'file':q['file'],'caller':obs['caller'],'actual_status':obs['status'],'actual_reason':obs['reason'],'same_capture':same,'actual_base_checked_sha256':r['base_checked_sha256'],'actual_complete_calls_sha256':r['calls_sha256'],'actual_raw_hash_equality':flags,'actual_selected_suffix_reconstructed':reconstructed,'actual_instance_canonical_sha256':canon,'exact_prior_index_selected_payload_preserved':old_equal,'prior_independent_semantic_proof_preserved':old_equal and oldobs['prior_exact_independently_accepted'],'new_semantic_proof_accepted_by_transport':False})
    actualroots=w.parse_products(i.hexraw(report['actual_roots_hex'],256*1024,'actual focused query roots'))
    need(actualroots==expectedroots,'actual focused query roots are not exact requested Instance/projections')
    return {'actual_focused_products':len(results),'same_capture':same,'all_base_checked_and_complete_calls_digests_equal':actualbase==len(results),'all_actual_semantic_devrow_identities_equal':True,'actual_exact_requested_root_product_count':len(actualroots),'whole_link_observed':False,'actual_close_passes':report['close_passes'],'actual_close_reads':report['close_reads'],'actual_producer_status_counts':dict(counts),'actual_raw_equal_checked_rows':sum(x['actual_raw_hash_equality']['checked_raw_equal']for x in results),'actual_raw_equal_body_rows':sum(x['actual_raw_hash_equality']['body_raw_equal']for x in results),'actual_raw_equal_projection_rows':sum(x['actual_raw_hash_equality']['projection_raw_equal']for x in results),'independently_proven_prior_payloads_preserved':sum(x['prior_independent_semantic_proof_preserved']for x in results),'new_semantic_proof_promoted':False,'new_full_Link_query_proof_claimed':False,'selected_observations':results,'host_executed':False,'native_linked':False}
