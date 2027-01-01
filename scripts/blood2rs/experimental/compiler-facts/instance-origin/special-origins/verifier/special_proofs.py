"""Separate exact source- and wire-bound special proof validators.
Proof-only: no authored execution, generated source inference, or Rust readiness.
"""
from __future__ import annotations
import collections,json,re
from exact_facts_offsets import need,sha
import r3b_wire as wire
import proof_pack as pack
import graph_projection as graph
import baseline_core as b

def uint(x,n=2**64):return type(x) is int and 0<=x<n
def digest(h):return b.hash64(h)
def exact_raw(row,stem,cap,v):
    raw=v.rawhex(row[stem+'_hex']);size=row[stem+'_bytes'];got=row[stem+'_sha256']
    need(type(size) is int and 0<size<=cap and len(raw)==size and digest(got) and sha(raw)==got,'raw special '+stem+' size/digest differs')
    return raw
def path_shape(x,kind=None):
    need(type(x) is dict and set(x)=={'slots','forwarded','status','hops'} and type(x['forwarded']) is bool and x['status']=='exact' and not x['forwarded'] and type(x['slots']) is list and type(x['hops']) is list and len(x['slots'])==len(x['hops']) and bool(x['hops']) and all(uint(i,65536) for i in x['slots']),'exact contract path not proven')
    for h in x['hops']:
        need(type(h) is dict and set(h)=={'id_hi','id_lo','name','kind','sig_hash','takes_evidence','foreign','capability'} and uint(h['id_hi']) and uint(h['id_lo']) and digest(h['sig_hash']) and h['name'] is not None,'actual contract path hop identity incomplete')
    target=x['hops'][-1]
    if kind:need(target['kind']==kind,'actual contract target kind mismatch')
    return target
def contract_owner(row,contracts,kind,signature,definition):
    key=(row['id_hi'],row['id_lo']);c=contracts.get(key)
    need(c is not None,'exact prior actual ordinary Contract owner unavailable')
    need(c['kind']==kind and c['file']==row['file'] and c['caller']==row['caller'] and c['sig_hash']==signature and c['def_hash']==definition,'prior actual ordinary Contract owner mismatch')
    return c
def source_layer(row,p,src,q):
    ds=[d for d in q['declarations'] if d.get('canonical')==row['caller'] and d['kind']=='layer']
    need(len(ds)==1,'exact actual authored layer owner missing')
    d=ds[0];need(d['layer_forward'] is None,'forwarded layer lacks written body')
    mem={z['id']:z for z in q['members']};need(len(mem)==len(q['members']) and all(i in mem for i in d['member_ids']),'layer actual member arena differs')
    # Only exact actual member ids, skip source layer-let/cleanup as pinned
    # producer does, retain original names and byte offsets.
    methods=[mem[i] for i in d['member_ids'] if mem[i]['kind'] not in ('layer_let','layer-let','cleanup')]
    methods.sort(key=lambda x:x['name'])
    need(len(methods)==len({m['name'] for m in methods}) and uint(p['source_member'],len(methods)),'actual source layer member order/index differs')
    m=methods[p['source_member']]
    need(m['kind']=='fn' and m['name']==p['source_member_name']==p['service_op_name'] and m['start']==p['source_start'] and m['end']==p['source_end'],'actual authored member identity/span differs')
    es={z['id']:z for z in q['expressions']};need(len(es)==len(q['expressions']) and m['root'] in es,'actual layer source body missing')
    root=es[m['root']]
    need(root['start']==p['source_body_start'] and root['end']==p['source_body_end'] and d['start']<=m['start']<m['end']<=d['end']<=len(src) and m['start']<=root['start']<root['end']<=m['end'],'actual written source body span differs')
    return {'actual_layer_id':d['id'],'actual_member_id':m['id'],'actual_surface_body_id':m['root'],'method_span':[m['start'],m['end']],'body_span':[root['start'],root['end']],'original_member_sha256':sha(src[m['start']:m['end']]),'compiler_route_body_is_not_surface_expr_id':True}

def env(p,gate):
    rows=p['env_rows'];need(type(rows) is list and all(type(r['index']) is int and r['index']==i for i,r in enumerate(rows)),'special retained env rows not dense')
    for r in rows:
        need(set(r)=={'index','subject','def_hash','sig_hash','edges'} and digest(r['def_hash']) and digest(r['sig_hash']) and all(x is None or uint(x,len(rows)) for x in r['edges']),'special retained env row malformed');gate.subject(r['subject'])
    need(type(p['slots']) is list and all(type(s) is int and (s==2**32-1 or uint(s,len(rows))) for s in p['slots']),'special slot outside retained env')
def common(row,p,src,gate,link,kind,body,generated):
    cap=row['capture_observation'];o=row['observed_origin'];slot=(row['id_hi'],row['id_lo'])
    need(p['facts_complete'] is True and digest(p['source_def_hash']) and (p['source_hi'],p['source_lo'])==slot==(cap['source_hi'],cap['source_lo']) and p['source_def_hash']==cap['source_def_hash'],'special actual retained source owner/hash differs')
    need(type(row['specialization']) is str and digest(row['specialization']) and p['request_key']['is_plain'] is False and p['request_key']['canonical_id']==row['unit_id'],'special actual nonplain request identity differs')
    gate.key_diag(p['request_key']);env(p,gate)
    need(p['calls']==link['calls'] and link['calls_status']=='ready' and gate.calls_hash(p['calls'])==link['calls_sha256'],'special actual Link Calls differ')
    if kind in ('layer','derived'):
        need(not cap['lifted'] and cap['ordinary_fn'] is False and cap['access_kind']=='solved_impl_ops' and cap['reason']=='capture_op' and cap['request_op'] is not None and o['kind']=='instance' and p['origin_key'] is not None and b.eq(o['key'],p['origin_key']) and b.eq(p['request_key'],p['origin_key']) and p['request_key']['def']['kind']=='definition' and (p['request_key']['def']['hi'],p['request_key']['def']['lo'])==slot and p['request_key']['op']==cap['request_op'],'special operation key/origin mismatch')
        need(pack.request_memo_from_nonlifted(p,gate)==row['specialization'],'actual op request memo not exact')
    else:
        need(kind=='lifted' and cap['lifted'] is True and cap['reason']=='capture_lifted' and cap['access_kind']=='missing' and cap['request_op'] is None and o['kind']=='lifted' and p['origin_key'] is None and p['request_key']['op'] is None and p['request_key']['def']['kind']=='lifted' and p['request_key']['def']['parent']==o['parent'] and p['request_key']['def']['ordinal']==o['ordinal'],'actual lifted request/origin mismatch')
    cfg,g=graph.verify_projection(p,row,src,gate,phase=kind+'_checked',body=body,generated=generated,authored_span=(p['source_start'],p['source_end']) if not generated else None)
    return cfg,g

def access(row,p,gate,dense,expected_written):
    raw=exact_raw(p,'access_checked_unit',8*1024**2,gate.v)
    cap=row['capture_observation'];need(p['access_checked_unit_sha256']==cap['access_checked_unit_sha256'],'actual sealed Access digest not capture receipt')
    a=wire.Wire(raw).impl_access()
    need(a['lineage']==(row['id_hi'],row['id_lo']) and a['def_hash']==cap['source_def_hash'] and a['written_ops']==expected_written and uint(dense,len(a['ops'])),'decoded Access exact owner/dense operation route differs')
    op=a['ops'][dense];need(op['sha256']==p['access_cfg_sha256'],'exact dense Access CFG bytes digest differs')
    cfg=wire.cfg_decode(op['raw'])
    return {'actual_access_bytes':len(raw),'actual_access_sha256':sha(raw),'actual_decoded_owner':[row['id_hi'],row['id_lo']],'actual_def_hash':a['def_hash'],'all_derived_access_fields_consumed':True,'actual_dense_op_count':len(a['ops']),'actual_written_ops':a['written_ops'],'selected_dense_op':dense,'selected_input_cfg_sha256':op['sha256'],'selected_input_cfg_bytes':op['payload_bytes'],'selected_input_cfg_length_delimited_span':op['length_delimited_span'],'selected_input_cfg_complete_decode':True,'actual_access_slot_lineages':a['slot_lineages'],'actual_input_cfg_op_count':len(cfg['ops'])}

def literal(row,p,cfg,contract,q,src):
    x=p['literal_return']
    if x is None:return {'actual_literal_witness_available':False}
    need(set(x)=={'block','op','expr_id','start','end','bits','ty','ty_id','result_temp','return_temp','traps'},'actual literal witness schema')
    h=cfg['header'];eff=p['effects'];k=p['request_key']
    need(contract['layer_self_ty'] is None and not contract['params'] and not contract['needs'] and not contract['fails'] and not contract['state'] and not contract['cleanups'] and p['ambient_caps']==0 and not k['args'] and not k['defs'] and not k['impls'] and not k['bounds'] and eff=={'deterministic':True,'host_reach':0,'may_interrupt':False},'literal witness not strictly pure layer contract')
    need(h['param_count']==0 and not h['needs'] and not h['fails'] and not cfg['locals'] and len(cfg['temps'])==1 and not cfg['uses'] and not cfg['closures'] and len(cfg['blocks'])==len(cfg['ops'])==len(cfg['spans'])==1 and cfg['entry']==0,'literal witness actual CFG shape differs')
    block=cfg['blocks'][0];op=cfg['ops'][0];ty=cfg['temps'][0]
    need(block['ops']==[0] and not block['params'] and not block['edge_args'] and block['term']=={'kind':'return','value':0} and op=={'kind':'pure','dst':0,'scalar':{'kind':'lit','bits':x['bits']},'args':[],'traps':False} and ty==h['ret'] and cfg['types'][ty]=={'kind':'int','signed':False,'bits':64},'literal witness not exact actual packed value return')
    need(x['block']==0 and x['op']==0 and x['expr_id']==cfg['spans'][0] and x['ty']=='u64' and x['ty_id']==ty and x['result_temp']==x['return_temp']==0 and x['traps'] is False and p['source_body_start']<=x['start']<x['end']<=p['source_body_end'],'literal witness projected coordinate differs')
    candidates=[e for e in q['expressions'] if e['start']==x['start'] and e['end']==x['end'] and e['kind']=='lit'];need(len(candidates)==1,'literal witness exact authored source expression missing')
    t=src[x['start']:x['end']].decode('utf8');need(t==candidates[0]['text'] and re.fullmatch(r'[0-9]+(?:_[0-9]+)*(?:u64)?',t) is not None and int(t.removesuffix('u64').replace('_',''))==x['bits'],'actual authored u64 literal text/value differs or unreviewed spelling')
    return {'actual_literal_witness_available':True,'literal_u64_bits':x['bits'],'actual_surface_literal_id':candidates[0]['id'],'literal_source_sha256':sha(src[x['start']:x['end']]),'effect_free_witness_not_execution':True}
def layer(row,p,src,gate,link,contracts,surfaces):
    need(row['status']=='checked_layer_op' and row['reason']==row['layer_reason']=='checked_layer_op' and row['special_reason'] is None and p['analysis_kind']=='layer_written_op' and p['conversion_eligibility']=='proof_only','layer proof class/status differs')
    need(p['flat_op']==p['request_key']['op'] and uint(p['source_member'],2**32) and uint(p['source_body'],2**32),'layer raw operation route coordinates differ')
    c=contract_owner(row,contracts,'layer',p['layer_contract_sig_hash'],p['source_def_hash'])
    need(len(c['services'])==1 and b.eq(p['service_path'],c['services'][0]) and b.eq(p['layer_needs'],c['needs']) and b.eq(p['layer_fails'],c['fails']) and p['ambient_caps']==c['ambient_caps'] and uint(p['flat_op'],len(c['routes'])),'layer actual prior Contract services/needs/fails mismatch')
    route=c['routes'][p['flat_op']];need(route['kind']=='written' and route['member']==p['source_member'] and route['body']==p['source_body'],'actual prior written source route mismatch')
    target=path_shape(p['service_path'],'service')
    need(target['foreign'] is False and target['capability']==0 and target['takes_evidence'] is True,'layer provided service not actual local ordinary service')
    svc=contracts.get((target['id_hi'],target['id_lo']))
    if svc is not None:need(svc['sig_hash']==target['sig_hash'] and svc['kind']=='service' and uint(p['flat_op'],len(svc['ops'])) and svc['ops'][p['flat_op']]['name']==p['service_op_name'],'actual provided service operation mismatch')
    q=surfaces[row['file']];anchor=source_layer(row,p,src,q)
    ar=access(row,p,gate,p['flat_op'],None)
    cfg,g=common(row,p,src,gate,link,'layer',row['caller']+'#layer_op:'+str(p['flat_op'])+':'+row['unit_id'],False)
    lit=literal(row,p,cfg,c,q,src)
    return {'proof_class':'checked_layer_op','source_anchor':anchor,'prior_actual_contract_owner_exact':True,'actual_access_route':ar,'actual_graph':g,'actual_literal':lit,'provided_service_actual_contract_row_crosswalk':svc is not None,'conversion_eligibility':'proof_only','host_execution_claimed':False}
def form_targets(sf):
    cursor=0;uses=[]
    for i,(original,slot) in enumerate(sf['slot_form']['uses']):
        pos=original-i*30;canon=sf['slot_form']['canon']
        need(pos>=cursor and pos+2<=len(canon) and int.from_bytes(canon[pos:pos+2],'little')==slot and uint(slot,len(sf['targets'])),'actual compressed SlotForm use position differs')
        uses.append({'compact_offset':pos,'slot':slot,'target':sf['targets'][slot]});cursor=pos+2
    return uses
def derived(row,p,src,gate,link,contracts,surfaces):
    need(row['status']=='checked_derived_op' and row['reason']==row['special_reason']=='checked_derived_op' and row['layer_reason'] is None and p['analysis_kind']=='derived_impl_op' and p['conversion_eligibility']=='proof_only' and p['source_start'] is p['source_end'] is None,'derived proof class/generated span differs')
    q=p['graph'];need(q['source_coordinate_kind']=='generated_or_lifted_graph_ids' and p['trait_op']==q['request_key']['op'],'actual derived trait op key differs')
    c=contract_owner(row,contracts,'impl',p['contract_sig_hash'],q['source_def_hash'])
    w=p['written_ops'];need(w is None or (type(w) is list and all(uint(i,2**32) for i in w) and len(set(w))==len(w)),'derived actual written op vector malformed')
    dense=p['trait_op'] if w is None else w.index(p['trait_op']) if p['trait_op'] in w else None;need(dense is not None and dense==p['dense_op'],'derived dense route not explicit written trait index')
    target=path_shape(p['trait_path'],'trait');gate.subject(p['derive_trait']);gate.subject(p['attached_target'])
    tr=p['derive_trait'];ta=p['attached_target'];need(tr['kind']==ta['kind']=='definition' and (target['id_hi'],target['id_lo'])==(tr['hi'],tr['lo']),'derived trait exact actual target mismatch')
    raw=exact_raw(p,'stub_form',2*1024**2,gate.v);stub=wire.form_envelope(wire.decode_content(raw))
    need(stub['sidecar']['owner']==1 and stub['slot_form']['def_tag']==9,'actual derive stub is not marker Impl Form')
    uses=form_targets(stub)
    need(('follow',(tr['hi'],tr['lo'])) in [x['target'] for x in uses] and ('follow',(ta['hi'],ta['lo'])) in [x['target'] for x in uses],'actual derive marker canonical slot references do not contain trait and attached target')
    attached=contracts.get((ta['hi'],ta['lo']));surface=surfaces[row['file']]
    d=[x for x in surface['declarations'] if x.get('canonical')==ta.get('name')]
    need(attached is not None and attached['caller']==ta['name'] and attached['kind'] in ('struct','enum','refined') and len(d)==1 and bool(d[0]['derives'] or d[0].get('attrs')),'actual attached nominal source/Contract owner unresolved')
    # Canonical DefContent/SlotForm envelope fully decoded. The full Def
    # language body's expr arena is compiler-owned; do not invent authored
    # expression locations for generated method ids.
    genraw=exact_raw(p,'generated_output',8*1024**2,gate.v);gen,geninfo=wire.generated_primary(genraw);genuses=form_targets(gen)
    need(gen['slot_form']['def_tag']==9 and digest(p['generated_def_stem']) and gen['slot_form']['stem']==p['generated_def_stem'],'actual Generated primary Impl stem differs')
    need(type(p['generated_method_name']) is str and bool(p['generated_method_name']) and uint(p['generated_body_expr_id']) and (p['generated_trait_name'] is None or type(p['generated_trait_name']) is str) and (p['generated_schema'] is None or type(p['generated_schema']) is str),'actual generated method metadata malformed')
    ar=access(row,p,gate,dense,w);cfg,g=common(row,q,src,gate,link,'derived',row['caller']+'#special:'+row['unit_id'],True)
    return {'proof_class':'checked_derived_op','prior_actual_contract_owner_exact':True,'actual_access_route':ar,'actual_marker_form':{'raw_sha256':sha(raw),'marker_owner':True,'canonical_def_kind':'impl','exact_trait_target_slots':uses,'actual_attached_nominal_surface_id':d[0]['id'],'actual_attached_nominal_span':[d[0]['start'],d[0]['end']]},'actual_generated_primary':{'raw_sha256':sha(genraw),'canonical_impl_stem':gen['slot_form']['stem'],'batch':geninfo,'canonical_slot_refs':genuses,'actual_method_name':p['generated_method_name'],'actual_body_expr_id':p['generated_body_expr_id'],'method_body_id_compiler_projection_not_independent_def_decoder':True},'actual_graph':g,'conversion_eligibility':'proof_only','authored_body_span_inferred':False}
def lifted(row,p,src,gate,link,all_rows,all_links,surfaces,*,common_gate=None):
    need(row['status']=='checked_lifted' and row['reason']==row['special_reason']=='checked_lifted' and row['layer_reason'] is None and p['analysis_kind']=='lifted_callback' and p['conversion_eligibility']=='proof_only','lifted proof class/status differs')
    q=p['graph'];o=row['observed_origin'];need(q['source_coordinate_kind']=='generated_or_lifted_graph_ids' and p['parent_unit_id']==o['parent'] and p['parent_closure_ordinal']==o['ordinal'] and p['callback_owner_def_hash']==q['source_def_hash'],'actual lifted graph parent/request owner mismatch')
    key=(row['id_hi'],row['id_lo'],p['parent_specialization'],p['parent_unit_id']);parent=all_rows.get(key);plink=all_links.get(key)
    need(parent is not None and plink is not None and parent['status'] in ('checked_instance','checked_plain') and parent['checked_unit_sha256']==p['parent_checked_unit_sha256'] and parent['link_unit_kind']==p['parent_link_kind'] and parent['link_unit_hash']==p['parent_link_hash'],'actual parent checked product identity unavailable/mismatched')
    pp=parent['proof'] or parent['plain_proof'];need(pp['source_def_hash']==q['source_def_hash'] and pp['cfg_sha256']==p['parent_cfg_sha256'],'actual parent graph/source hash differs')
    pcfg=wire.cfg_decode(gate.v.digest_bytes(pp,'cfg'));i=p['parent_closure_ordinal'];need(uint(i,len(pcfg['closures'])),'actual parent closure outside decoded CFG')
    cl=pcfg['closures'][i];need(cl['body_sha256']==p['parent_closure_cfg_sha256'] and cl['params']==p['parent_parameter_local_ids'] and cl['captures']==p['parent_capture_local_ids'] and cl['capture_modes']==p['parent_capture_modes'],'actual parent nested closure packed fields differ')
    matches=[c for c in plink['calls'] if (c['id_hi'],c['id_lo'],c['specialization'],c['unit_id'])==(row['id_hi'],row['id_lo'],row['specialization'],row['unit_id'])]
    need(len(matches)==1 and b.eq(matches[0],p['parent_call']) and gate.calls_hash(plink['calls'])==plink['calls_sha256'],'actual parent Calls child not unique exact')
    params_raw=exact_raw(p,'parent_parameters',16*1024**2,gate.v);request=exact_raw(p,'request_parameter',8*1024**2,gate.v);params,rows=wire.Wire(params_raw).parameters()
    want=(0,(row['id_hi'],row['id_lo']),7,row['specialization'])
    need(params.get(want)==request and gate.v.derive('b2.query.instance.v6',request).hex()==row['specialization'],'actual parent Parameters child request/memo mismatch')
    req=wire.Wire(request).lifted_request_prefix(gate.key_diag(q['request_key']))
    need(req['owner_def']==p['callback_owner_def_hash'] and req['parent_id']==p['parent_unit_id'] and req['parent_source']==p['parent_source_hash'] and req['ordinal']==i and req['target']==row['unit_id'] and req['signature']['hash']==p['callback_sig_hash'] and req['cfg']['packed_sha256']==p['callback_input_cfg_sha256'],'actual callback request decoded prefix identity or CFG mismatch')
    a,z,e=p['source_start'],p['source_end'],p['parent_expr_id'];need((a is None)==(z is None)==(e is None),'partial actual parent closure source witness')
    anchor=None
    if a is not None:
        ops=[j for j,op in enumerate(pcfg['ops']) if op['kind'] in ('intrinsic','closure') and op.get('closure')==i]
        need(len(ops)==1 and ops[0]<len(pcfg['spans']) and pcfg['spans'][ops[0]]==e and pp['source_start']<=a<z<=pp['source_end']<=len(src),'actual parent unique closure-producing op/ExprId span mismatch')
        es=[x for x in surfaces[row['file']]['expressions'] if x['start']==a and x['end']==z]
        need(len(es)==1,'actual parent closure-producing source span ambiguous')
        anchor={'parent_cfg_op':ops[0],'parent_expr_id':e,'actual_surface_expr_id':es[0]['id'],'source_span':[a,z],'actual_parent_expression_sha256':sha(src[a:z]),'no_lifted_authored_span_inference':True}
    cfg,g=(common if common_gate is None else common_gate)(row,q,src,gate,link,'lifted',row['caller']+'#special:'+row['unit_id'],True)
    proof={'proof_class':'checked_lifted','actual_parent_link_identity_exact':True,'parent_full_cfg_decoded':True,'actual_nested_closure_ordinal':i,'actual_nested_closure_body_span':cl['body_span'],'actual_nested_closure_cfg_sha256':cl['body_sha256'],'actual_capture_modes':cl['capture_modes'],'actual_capture_local_ids':cl['captures'],'actual_parameter_local_ids':cl['params'],'actual_parent_call':matches[0],'actual_parent_parameters_sha256':sha(params_raw),'actual_parent_parameters_rows':len(rows),'actual_child_parameter_sha256':sha(request),'actual_child_request_memo_verified':True,'actual_callback_input_cfg_complete_decode':True,'actual_callback_input_cfg_sha256':req['cfg']['packed_sha256'],'actual_callback_sig_hash':req['signature']['hash'],'actual_request_prefix_bytes_decoded':req['decoded_prefix_bytes'],'request_opaque_env_tail_bytes':req['opaque_request_tail_bytes'],'request_opaque_env_tail_sha256':req['opaque_request_tail_sha256'],'request_env_tail_independently_decoded':False,'actual_parent_source_anchor':anchor,'actual_graph':g,'conversion_eligibility':'proof_only'}
    return proof
