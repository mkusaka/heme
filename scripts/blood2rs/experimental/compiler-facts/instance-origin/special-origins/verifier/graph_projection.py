"""Bind the special proof JSON to the exact fully decoded Cfg and Facts Pack.
Generated expressions retain CFG IDs but never acquire authored source spans.
"""
from __future__ import annotations
import collections,json
import r3b_wire as wire
from exact_facts_offsets import Reader,verify_facts,need,sha

def canon(x):return json.dumps(x,sort_keys=True,separators=(',',':'),allow_nan=False).encode()
def eq(x,y):return canon(x)==canon(y)
def bounds(i,n):return type(i) is int and 0<=i<n
def one_arg(cfg,f,op,index,a,mode):
    _,release,loans,drops,changes,transient,lent,complete=f
    x={'ty_id':None,'mode':mode,'use_id':a['use_id'],'temp':a['temp'],'place':None,'release':None,'local':None,'transient':None,'lent':None}
    if a['temp'] is not None:
        need(bounds(a['temp'],len(cfg['temps'])),'raw argument temp outside graph')
        x['ty_id']=cfg['temps'][a['temp']]
    else:
        i=a['use_id'];need(bounds(i,len(cfg['uses'])) and bounds(i,len(release)),'raw argument use outside graph')
        u=cfg['uses'][i];q=u['place'];need(bounds(q,len(cfg['places'])),'raw argument place outside graph')
        p=cfg['places'][q];x.update(ty_id=p['type_id'],place=q,release=release[i])
        if mode is None:x['mode']='mut' if u['how']=='mut' else 'move' if u['how']=='move' else 'view'
        if p['root_kind']=='local':x['local']=p['root_id']
    if mode is not None:x.update(transient=(op,index) in transient,lent=(op,index) in lent)
    return x
def check_span(row,expr,src,span,generated):
    need(row['expr_id']==expr,'actual packed Cfg ExprId differs from projection')
    a,z=row['start'],row['end'];need((a is None)==(z is None),'partial projected source span')
    if generated:need(a is None and z is None,'generated/lifted graph assigned authored source span')
    elif a is not None:
        need(expr is not None and type(a) is int and type(z) is int and span[0]<=a<z<=span[1]<=len(src),'authored method operation span outside exact member');src[a:z].decode('utf8')

def detached_suffix(g,owners,ops):
    # Same exact materializer proof conditions used for prior verified Plain
    # variant-field leaves, but validate this graph's actual special phase.
    found={t:[x for x in g[t] if x['up'] is None and x['steps']] for t in ('paths','places')};n=len(found['paths'])
    need(len(found['places'])==n,'unpaired actual special materialized leaves')
    if not n:return {'actual_pairs':[],'source_parent_inferred':False}
    starts={t:len(g[t])-n for t in found};ids={t:set(range(starts[t],len(g[t]))) for t in found}
    for t in found:
        need([x['id'] for x in found[t]]==list(range(starts[t],len(g[t]))),'materialized special leaves not exact trailing suffix')
        for x in found[t]:
            need(x['root_kind']=='local' and all(s['kind'] in ('field','variant_field') for s in x['steps']),'unreviewed special detached projection kind')
            same=[z['id'] for z in g[t] if (z['root_kind'],z['root_id'],z['steps'])==(x['root_kind'],x['root_id'],x['steps'])]
            pref=[z['id'] for z in g[t] if (z['root_kind'],z['root_id'],z['steps'])==(x['root_kind'],x['root_id'],x['steps'][:-1])]
            need(same==[x['id']] and len(pref)==1 and pref[0]<starts[t],'ambiguous preexisting detached prefix')
        need(all(x['up'] not in ids[t] for x in g[t]),'detached special leaf used as source parent')
    out=[]
    for path,p in zip(found['paths'],found['places']):
        i=p['id'];j=path['id'];need(p['path_id']==j and sum(x['path_id']==j for x in g['places'])==1,'detached path not exact unique pair')
        actual=[x for x in owners['drops'] if x['place']==i]
        if any(s['kind']=='variant_field' for s in p['steps']):need(bool(actual),'detached variant lacks actual drop coordinate')
        need(len(actual)==len({x['at'] for x in actual}),'duplicate detached drop coordinate')
        out.append({'path':j,'place':i,'actual_drops':actual,'source_parent_eligible':False})
    need(not any(u['place'] in ids['places'] for u in g['uses']) and not any(x['target_place'] in ids['places'] for x in g['transfers']) and not any(a['place'] in ids['places'] for o in ops for a in o['args']) and not any(x['holder'] in ids['places'] or any(i in ids['places'] for i in x['lenders']) for x in owners['loans']),'special materialized leaf referenced by source ownership')
    return {'actual_pairs':out,'source_parent_inferred':False}

def verify_projection(proof,row,src,gate,*,phase,body,generated,authored_span=None):
    v=gate.v;cfg_bytes=v.digest_bytes(proof,'cfg');facts_bytes=v.digest_bytes(proof,'facts');cfg=wire.cfg_decode(cfg_bytes);g=proof['place_graph'];owner=proof['ownership']
    need((g['file'],g['caller'],g['body'],g['phase'])==(row['file'],row['caller'],body,phase) and g['facts_complete'] is proof['facts_complete'] is True,'special proof graph scope/completeness differs')
    need(owner['caller']==row['caller'] and set(owner)=={'caller','loans','drops'},'special ownership caller differs')
    facts=Reader(facts_bytes).facts(g);fact_receipt=verify_facts(g,owner,facts_bytes)
    need(facts[-1] is True and len(cfg['uses'])==len(facts[1])==proof['release_count'],'special release/complete count differs')
    for k,field in (('ops','op_count'),('blocks','block_count'),('temps','temp_count'),('types','type_count'),('places','place_count'),('locals','local_count'),('paths','path_count'),('uses','use_count')):
        need(type(g[field]) is int and len(cfg[k])==g[field] and (field not in proof or proof[field]==g[field]),'actual packed graph row count differs '+k)
    need(bounds(cfg['entry'],g['block_count']) and len(cfg['spans'])<=g['op_count'],'invalid root Cfg entry/span count')
    ty_pool=g['type_count'];need(all(bounds(x,ty_pool) for x in cfg['temps']),'raw temp type outside graph')
    for i,(want,actual) in enumerate(zip(cfg['locals'],g['locals'])):
        need(actual['id']==i and all(eq(actual[k],want[k]) for k in want) and bounds(want['type_id'],ty_pool),'raw Cfg local differs')
        if generated:need(actual['name'] is None,'generated local assigned authored name')
    for table in ('paths','places'):
        for i,(w,x) in enumerate(zip(cfg[table],g[table])):
            need(x['id']==i and all(eq(x[k],w[k]) for k in w),'raw Cfg '+table+' projection differs')
            root={'local':g['local_count'],'temp':g['temp_count'],'arena':g['block_count']};need(x['root_kind'] in root and bounds(x['root_id'],root[x['root_kind']]),'raw place/path root outside graph')
            if x['up'] is not None:
                need(bounds(x['up'],len(g[table])) and x['up']!=i,'bad actual projected parent')
                par=g[table][x['up']];need((x['root_kind'],x['root_id'],x['steps'][:-1])==(par['root_kind'],par['root_id'],par['steps']),'actual projected parent not prefix')
            if table=='places':
                need(bounds(x['type_id'],ty_pool) and bounds(x['path_id'],g['path_count']),'actual place type/path outside graph')
                path=g['paths'][x['path_id']];need((path['root_kind'],path['root_id'],path['steps'])==(x['root_kind'],x['root_id'],[{**s,'index_temp':None} for s in x['steps']]),'actual raw Place/Path erasure differs')
    consumers=[u['acquire_op'] for u in cfg['uses']]
    for i,o in enumerate(cfg['ops']):
        if o['kind'] in ('call','intrinsic','pure'):
            for a in o['args']:
                if a['use_id'] is not None:need(bounds(a['use_id'],len(consumers)),'raw Cfg use outside graph');consumers[a['use_id']]=i
    for i,(w,x) in enumerate(zip(cfg['uses'],g['uses'])):
        want={'id':i,**w,'consumer_op':consumers[i],'release':facts[1][i]}
        need(eq(x,want) and bounds(w['place'],g['place_count']) and bounds(w['acquire_op'],g['op_count']) and bounds(consumers[i],g['op_count']),'raw Cfg UseSite or activation projection differs')
    transfers=[];ops=proof['operations'];need(len(ops)==len(cfg['ops']),'actual packed op row count differs')
    for i,o in enumerate(cfg['ops']):
        actual=ops[i];expr=cfg['spans'][i] if i<len(cfg['spans']) else None
        check_span(actual,expr,src,authored_span,generated)
        k=o['kind'];want={'op':i,'kind':k if k in ('call','intrinsic') else 'other','expr_id':expr,'callee_kind':None,'callee_slot':None,'callee_member':None,'callee_local':None,'result_temp':None,'result_ty_id':None,'args':[]}
        if k in ('call','intrinsic'):
            need(bounds(o['dst'],len(cfg['temps'])),'raw result temp outside graph')
            want.update(result_temp=o['dst'],result_ty_id=cfg['temps'][o['dst']])
            if k=='call':want.update(o['callee'])
            for j,arg in enumerate(o['args']):
                mode=o['conventions'][j] if k=='call' and j<len(o['conventions']) else None
                want['args'].append(one_arg(cfg,facts,i,j,arg,mode))
        need(all(eq(actual[key],z) for key,z in want.items()),'raw packed operation projection differs')
        if k in ('read','fill','bind'):
            x={'op':i,'kind':k,'expr_id':expr,'use_id':None,'result_temp':None,'source_temp':None,'target_place':None,'target_local':None}
            if k=='read':x.update(use_id=o['site'],result_temp=o['dst'])
            elif k=='fill':x.update(source_temp=o['src'],target_place=o['dst'])
            else:x.update(use_id=o['site'],target_local=o['local'])
            transfers.append(x)
    need(len(transfers)==len(g['transfers']),'actual raw transfer row count differs')
    for a,z in zip(g['transfers'],transfers):
        check_span(a,z['expr_id'],src,authored_span,generated)
        need(all(eq(a[k],v) for k,v in z.items()),'raw packed transfer projection differs')
    env=proof['env_rows'];slots=proof['slots']
    need(all(e['index']==i and type(e['index']) is int and all(x is None or bounds(x,len(env)) for x in e['edges']) for i,e in enumerate(env)) and all(x==2**32-1 or bounds(x,len(env)) for x in slots),'special graph actual env/slot outside graph')
    for o in ops:
        if o['callee_slot'] is not None:need(bounds(o['callee_slot'],len(slots)) and slots[o['callee_slot']]!=2**32-1,'raw call slot lacks retained env row')
        if o['callee_local'] is not None:need(bounds(o['callee_local'],g['local_count']),'raw call local outside graph')
    for p in cfg['places']:
        for st in p['steps']:
            if st['kind']=='element':need(bounds(st['index_temp'],g['temp_count']),'raw index temp outside graph')
    eff={'deterministic':facts[0]['deterministic'],'host_reach':facts[0]['host_reach'],'may_interrupt':facts[0]['may_interrupt']}
    if 'effects' in proof:need(eq(proof['effects'],eff),'actual packed FactsSig effects differ')
    detached=detached_suffix(g,owner,ops)
    return cfg,{'complete_cfg_decoded_to_end':True,'cfg_sha256':sha(cfg_bytes),'facts_exact_field_receipt':fact_receipt,'all_raw_ops_places_uses_transfers_bound':True,'raw_effects':eff,'detached_move_drop_rows':detached,'generated_source_spans_inferred':False,'consumer_eligibility_claimed':False}
