#!/usr/bin/env python3
"""Portable R1 origin and independent Plain/Instance report data gate."""
from __future__ import annotations
import collections,hashlib,math,os,re,stat,sys
from pathlib import Path
import baseline_core as b
need=b.need

ORIGIN_EXTRA={'observed_origin','capture_observation','reason','rev3_checked_unit_sha256','rev3_checked_unit_bytes','checked_unit_appended_bytes','checked_unit_appended_sha256','plain_proof'}


ORIGIN_FIELDS={'kind','key','parent','ordinal'}


CAP_FIELDS={'access_kind','access_checked_unit_sha256','source_hi','source_lo','source_def_hash','request_plain','request_op','lifted','ordinary_fn','concrete_gate','reason'}


SUBJECT_FIELDS={'kind','hash','hi','lo','parent','ordinal','name'}


KEY_FIELDS={'def','op','canonical_id','is_plain','packed_hex','packed_sha256','key_bytes_hex','key_bytes_sha256','type_count','types_hex','args','defs','impls','bounds'}


KEY_DEF_FIELDS={'subject','sig_hash','verified_contract','kind'}


CALL_FIELDS={'unit_id','id_hi','id_lo','specialization','target_mask'}


LINK_FIELDS={'row_index','id_hi','id_lo','unit_id','link_unit_kind','link_unit_hash','specialization','selected_source_def','source_pkg','source_ns','source_label','source_file','source_origin','owner','calls_status','calls_sha256','calls'}


PLAIN_FIELDS=(b.PROOF_FIELDS-{'origin_key'})|{'analysis_kind','env_provenance','access_checked_unit_sha256','access_slot_lineages'}


ACCESS_KINDS={'missing','value','solved_concrete','solved_template','solved_deferred','solved_impl_ops','solved_header','solved_intrinsic'}


CONCRETE_GATES={'not_concrete','not_selected','access_concrete_analysis_missing','access_concrete_header_mismatch','access_concrete_sig_mismatch','access_concrete_slot_mismatch','access_concrete_exact'}


CAPTURE_EARLY={'capture_not_selected','capture_lifted','capture_op','capture_not_fn','capture_source_owner_mismatch','capture_origin_lifted','capture_request_key_missing','capture_request_subject_mismatch','capture_origin_op','capture_origin_subject_mismatch','capture_plain_request_mismatch','capture_plain_access_kind','capture_no_solver_facts','capture_incomplete_facts','capture_env_shape_mismatch','capture_instance_unretained','capture_concrete_cfg_missing'}


CAPTURE_OK={'captured_instance','captured_plain_value','captured_plain_concrete'}


CAPTURE_REASONS=CAPTURE_EARLY|CAPTURE_OK|(CONCRETE_GATES-{'access_concrete_exact'})


EARLY_OBS={'checked_unit_missing','checked_unit_decode_failed','checked_unit_pack_boundary_mismatch','capture_observation_missing'}


COMMON_LATE={'retained_proof_missing','proof_source_contract_mismatch','proof_source_anchor_missing','proof_incomplete_facts','proof_release_mismatch','proof_env_shape_mismatch','proof_request_key_projection_failed','proof_calls_unavailable','proof_calls_decode_failed'}


INSTANCE_LATE={'instance_proof_verify_failed','proof_origin_key_projection_failed'}|COMMON_LATE


PLAIN_LATE={'plain_proof_verify_failed','plain_access_unit_missing','plain_access_unit_hash_mismatch','plain_access_unit_decode_failed','plain_access_kind_mismatch','plain_access_owner_mismatch','plain_access_analysis_mismatch','plain_access_slot_mismatch'}|COMMON_LATE


COUNT_FIELDS=('op_count','block_count','use_count','temp_count','place_count','type_count','release_count')


class Gate:
    def __init__(self,validator_dir,old_compiler_source,syntax_manifest=None,expanded_anchors=None):
        self.v=b.load_old_validator(validator_dir);self.g=self.v.place_validator;self.old_compiler_source=old_compiler_source;self.syntax_manifest=syntax_manifest;self.expanded_anchors=expanded_anchors
    def subject(self,x):
        need(type(x) is dict and set(x)==SUBJECT_FIELDS,'subject schema differs')
        need(x['name'] is None or (type(x['name']) is str and bool(x['name'])),'malformed actual subject display name')
        return self.v.subject(x)
    def key_diag(self,k):
        """Check canonical Pack identity of an observed key, even when an op
        or generated owner precludes using it as an ordinary Rust proof.
        This does NOT assert a provider/trait closure or a semantic proof."""
        v=self.v;need(type(k) is dict and set(k)==KEY_FIELDS,'observed Instance key schema differs')
        prefix=self.subject(k['def']);op=k['op'];need(op is None or b.uint(op,2**32),'bad observed op index');prefix+=b'\0' if op is None else b'\1'+v.vi(op)
        types=v.rawhex(k['types_hex']);n,_=v.parse_vi(types);need(type(k['type_count']) is int and n==k['type_count'] and n<=65536,'observed type vector count mismatch')
        defs,impls,args,bounds=k['defs'],k['impls'],k['args'],k['bounds'];need(all(type(x) is list for x in (defs,impls,args,bounds)) and len(defs)<=65536 and len(impls)<=65536,'observed key vectors malformed')
        prefix+=types+v.vec(defs,lambda d:self.subject(d['subject']))
        for d in defs:
            need(type(d) is dict and set(d)==KEY_DEF_FIELDS and b.hash64(d['sig_hash']) and type(d['verified_contract']) is bool,'observed key definition receipt mismatch')
            need(d['kind'] is None or type(d['kind']) is str,'bad observed definition kind')
            need(d['verified_contract']==(d['kind'] is not None),'definition kind must match actual verified flag')
        need(all(b.uint(a,n) for a in args),'bad observed type argument')
        for z in impls:
            need(type(z) is dict and set(z)=={'def','args','inner'} and b.uint(z['def'],len(defs)) and type(z['args']) is list and type(z['inner']) is list and all(b.uint(x,n) for x in z['args']) and all(b.uint(x,len(impls)) for x in z['inner']),'bad observed impl wire rows')
        for z in bounds:need(type(z) is list and all(b.uint(x,len(impls)) for x in z),'bad observed bound wire rows')
        suffix=v.vec(args,v.vi)+v.vec(impls,lambda r:v.vi(r['def'])+v.vec(r['args'],v.vi)+v.vec(r['inner'],v.vi))+v.vec(bounds,lambda xs:v.vec(xs,v.vi))
        packed=prefix+v.vec(defs,lambda x:v.hash_pack(x['sig_hash']))+suffix;canonical=prefix+suffix
        need(v.digest_bytes(k,'packed')==packed and v.digest_bytes(k,'key_bytes')==canonical,'observed key Pack bytes differ')
        plain=op is None and n==0 and not defs and not impls and not bounds and not args
        need(k['is_plain'] is plain,'observed key plain marker differs')
        digest=v.h(k['def']['hash']) if plain else v.derive('b2.inst.lineage.v1',canonical)
        need(v.h(k['canonical_id'])==digest,'observed canonical instance key identity differs')
        return packed
    def origin(self,x):
        need(type(x) is dict and set(x)==ORIGIN_FIELDS,'observed origin row missing/malformed')
        k=x['kind'];need(k in ('plain','instance','lifted'),'unknown actual origin kind')
        if k=='plain':need(x['key'] is None and x['parent'] is None and x['ordinal'] is None,'Plain has invented origin key/parent')
        elif k=='lifted':need(x['key'] is None and b.hash64(x['parent']) and b.uint(x['ordinal'],2**32),'lifted actual identity malformed')
        else:
            need(x['parent'] is None and x['ordinal'] is None,'instance has lifted metadata')
            if x['key'] is not None:self.key_diag(x['key'])
        return k
    def call(self,c):
        need(type(c) is dict and set(c)==CALL_FIELDS and b.hash64(c['unit_id']) and b.uint(c['id_hi']) and b.uint(c['id_lo']) and b.uint(c['target_mask'],256) and (c['specialization'] is None or b.hash64(c['specialization'])),'invalid actual UnitCall row')
        v=self.v;sp=b'\0' if c['specialization'] is None else b'\1'+v.hash_pack(c['specialization'])
        # UnitCall { Hash id, DevKey { DefId, Option<ContentDigest> }, u8 mask }.
        # u8 Pack encodes exactly one byte, not LEB128 for 128..255.
        return v.hash_pack(c['unit_id'])+v.vi(c['id_hi'])+v.vi(c['id_lo'])+sp+bytes((c['target_mask'],))
    def calls_hash(self,calls):
        need(type(calls) is list,'actual UnitCall vector must be present')
        return b.sha(self.v.vec(calls,self.call))
    def inventory(self,report,root):
        defs=b.source_defs(report);inv=report['link_products'];need(type(inv) is list and bool(inv),'missing full actual Link inventory')
        link={};selected=[];selected_seen={};counts=collections.Counter();obs={b.product(x):x for x in report['instances']}
        need(len(obs)==len(report['instances']),'duplicate selected observation')
        for i,z in enumerate(inv):
            need(type(z) is dict and set(z)==LINK_FIELDS and b.uint(z['row_index']) and z['row_index']==i,'Link inventory rows not exact dense order')
            owner=(z['id_hi'],z['id_lo']);need(all(b.uint(x) for x in owner) and b.hash64(z['unit_id']) and b.hash64(z['link_unit_hash']) and z['link_unit_kind'] in ('symbol','content') and (z['specialization'] is None or b.hash64(z['specialization'])),'bad Link inventory identity')
            need(type(z['selected_source_def']) is bool and z['selected_source_def']==(owner in defs),'Link inventory selected member differs')
            need(all(type(z[k]) is str for k in ('source_pkg','source_ns','source_label','owner')),'actual source labels malformed')
            want=z['source_file'];orig=z['source_origin'];need((want is None and orig is None) or (type(want) is str and bool(want) and orig in ('local','mounted')),'partial source-site metadata')
            s=z['calls_status'];need(s in ('ready','decode_failed','unavailable'),'unknown raw Calls status')
            if s=='ready':need(b.hash64(z['calls_sha256']) and self.calls_hash(z['calls'])==z['calls_sha256'],'actual Calls Pack SHA mismatch')
            else:need(z['calls'] is None and (b.hash64(z['calls_sha256']) if s=='decode_failed' else z['calls_sha256'] is None),'unknown/unavailable Calls promoted')
            counts['calls_'+s]+=1;counts['source_'+(orig or 'unknown')]+=1
            key=b.product(z);stable=(z['unit_id'],z['link_unit_kind'],z['link_unit_hash'])
            if key in link:
                previous=link[key];need(stable==(previous['unit_id'],previous['link_unit_kind'],previous['link_unit_hash']) and b.eq(z['calls'],previous['calls']) and z['calls_sha256']==previous['calls_sha256'] and s==previous['calls_status'],'duplicate Link product contradictory actual unit/Calls')
            else:link[key]=z
            if z['selected_source_def']:
                product_key=key[:-1]
                if product_key in selected_seen:need(selected_seen[product_key]==stable,'duplicate selected Link key with conflicting actual memo')
                else:
                    selected_seen[product_key]=stable;selected.append(key)
                    need(key in obs,'selected inventory row missing observation');r=obs[key]
                    need(r['link_unit_kind']==z['link_unit_kind'] and r['link_unit_hash']==z['link_unit_hash'],'selected observation vs Link unit differs')
                counts['selected_rows']+=1
        need(selected==[b.product(x) for x in report['instances']],'actual selected Link observation order/cardinality differs')
        return {'actual_link_inventory_rows':len(inv),'distinct_actual_link_products':len(link),'distinct_selected_observations':len(selected),'counts':dict(counts),'no_runtime_reachability_claim':True,'all_ready_calls_packed_sha_recomputed':True},link
    def capture(self,r,k):
        c=r['capture_observation'];need(type(c) is dict and set(c)==CAP_FIELDS,'actual capture observation missing/schema differs')
        need(c['access_kind'] in ACCESS_KINDS and c['concrete_gate'] in CONCRETE_GATES and c['reason'] in CAPTURE_REASONS and c['reason']!='capture_not_selected','unknown or unselected capture status')
        need(all(b.uint(c[x]) for x in ('source_hi','source_lo')) and b.hash64(c['source_def_hash']) and all(type(c[x]) is bool for x in ('request_plain','lifted','ordinary_fn')) and (c['request_op'] is None or b.uint(c['request_op'],2**32)),'actual capture identity/boolean fields malformed')
        need((c['access_kind']=='missing')==c['lifted'] and (c['access_checked_unit_sha256'] is None if c['lifted'] else b.hash64(c['access_checked_unit_sha256'])),'actual Access missing/presence conflicts with lifted request')
        need(not(c['request_plain'] and c['request_op'] is not None) and (r['specialization'] is not None or (c['request_plain'] and not c['lifted'] and c['request_op'] is None)),'request key contradictions')
        # Recompute first guard where its operands are actually projected. Do
        # not claim to evaluate hidden solver/facts/array gates independently.
        first=None
        if c['lifted']:first='capture_lifted'
        elif c['request_op'] is not None:first='capture_op'
        elif not c['ordinary_fn']:first='capture_not_fn'
        elif (c['source_hi'],c['source_lo'])!=(r['id_hi'],r['id_lo']):first='capture_source_owner_mismatch'
        elif k=='lifted':first='capture_origin_lifted'
        if first is not None:need(c['reason']==first,'capture first visible failure differs: '+first)
        else:
            need(c['reason'] not in {'capture_lifted','capture_op','capture_not_fn','capture_source_owner_mismatch','capture_origin_lifted','capture_request_key_missing'},'capture failure has false visible operands')
            # Earlier request key projection conditions are still hidden in
            # selected compiler Pack; don't infer their success from labels.
            hidden={'capture_request_key_missing','capture_request_subject_mismatch'}
            if c['reason'] not in hidden:
                o=r['observed_origin']['key']
                if k=='instance' and o is not None:
                    if o['op'] is not None:need(c['reason']=='capture_origin_op','actual origin op guard differs')
                    elif o['def']['kind']!='definition' or (o['def']['hi'],o['def']['lo'])!=(r['id_hi'],r['id_lo']):need(c['reason']=='capture_origin_subject_mismatch','actual origin owner guard differs')
                if k=='plain':
                    if not c['request_plain'] or r['specialization'] is not None:need(c['reason']=='capture_plain_request_mismatch','actual Plain request guard differs')
                    elif c['access_kind'] not in ('value','solved_concrete'):need(c['reason']=='capture_plain_access_kind','actual Plain Access kind guard differs')
                    elif c['access_kind']=='solved_concrete' and c['concrete_gate']!='access_concrete_exact':need(c['reason']==c['concrete_gate'],'actual concrete first gate differs')
        if first is None:
            cr=c['reason'];o=r['observed_origin']['key']
            if cr=='capture_origin_op':need(k=='instance' and (o is None or o['op'] is not None),'origin-op failure has no actual Instance-op operand')
            if cr=='capture_origin_subject_mismatch':need(k=='instance' and (o is None or (o['def']['kind']!='definition' or (o['def']['hi'],o['def']['lo'])!=(r['id_hi'],r['id_lo']))),'origin-subject failure has same actual source owner')
            if cr=='capture_plain_request_mismatch':need(k=='plain' and (not c['request_plain'] or r['specialization'] is not None),'Plain request failure has false operands')
            if cr=='capture_plain_access_kind':need(k=='plain' and c['request_plain'] and r['specialization'] is None and c['access_kind'] not in ('value','solved_concrete'),'Plain Access kind failure has false operands')
            if cr in CONCRETE_GATES-{'access_concrete_exact'}:need(k=='plain' and c['access_kind']=='solved_concrete' and c['concrete_gate']==cr,'Concrete failure has false operands')
            if cr=='capture_instance_unretained':need(k=='instance','Instance retention failure has false origin')
            if cr=='capture_concrete_cfg_missing':need(k=='plain' and c['access_kind']=='solved_concrete','Concrete CFG failure has false origin/access')
        if c['reason'] in CAPTURE_OK:
            need(first is None and c['ordinary_fn'] and not c['lifted'] and c['request_op'] is None and (c['source_hi'],c['source_lo'])==(r['id_hi'],r['id_lo']),'successful capture contradicts visible source guards')
            if c['reason']=='captured_instance':need(k=='instance' and (r['observed_origin']['key'] is None or (r['observed_origin']['key']['op'] is None and r['observed_origin']['key']['def']['kind']=='definition' and (r['observed_origin']['key']['def']['hi'],r['observed_origin']['key']['def']['lo'])==(r['id_hi'],r['id_lo']))),'captured Instance origin identity differs')
            else:
                need(k=='plain' and c['request_plain'] and r['specialization'] is None,'successful Plain capture not actual plain request')
                if c['reason']=='captured_plain_value':need(c['access_kind']=='value','Plain Value receipt mismatch')
                else:need(c['access_kind']=='solved_concrete' and c['concrete_gate']=='access_concrete_exact','Plain Concrete receipt mismatch')
        return c
    def row_observation(self,r,inv):
        s=r['status'];reason=r['reason'];need(s in ('checked_instance','checked_plain','unavailable') and type(reason) is str,'unknown origin status')
        need((r['proof'] is None)==(s!='checked_instance') and (r['plain_proof'] is None)==(s!='checked_plain'),'proof class mixed or unavailable promoted')
        raw=r['checked_unit_sha256'];old=r['rev3_checked_unit_sha256'];n=r['rev3_checked_unit_bytes'];tail=r['checked_unit_appended_bytes'];h=r['checked_unit_appended_sha256'];o=r['observed_origin'];c=r['capture_observation']
        if reason=='checked_unit_missing':
            need(s=='unavailable' and raw is None and all(x is None for x in (old,n,tail,h,o,c)),'missing CheckedUnit has invented metadata');return 'unknown'
        need(b.hash64(raw),'actual CheckedUnit digest absent')
        if reason=='checked_unit_decode_failed':
            need(s=='unavailable' and all(x is None for x in (old,n,tail,h,o,c)),'undecoded CheckedUnit promoted');return 'unknown'
        kind=self.origin(o)
        if reason=='checked_unit_pack_boundary_mismatch':
            need(s=='unavailable' and all(x is None for x in (old,n,tail,h,c)),'unverified legacy packing promoted');return kind
        need(b.hash64(old) and b.hash64(h) and b.uint(n) and n>0 and b.uint(tail) and tail>=2 and raw!=old,'actual appended CheckedUnit boundary missing/invalid')
        if reason=='capture_observation_missing':need(s=='unavailable' and c is None,'missing capture promoted');return kind
        c=self.capture(r,kind);cap=c['reason']
        if cap not in CAPTURE_OK:need(s=='unavailable' and reason==cap,'failed capture overwritten or promoted')
        elif cap=='captured_instance':
            if s=='checked_instance':
                need(reason=='checked_instance' and kind=='instance' and o['key'] is not None and b.eq(o['key'],r['proof']['origin_key']),'checked Instance origin/proof mismatch')
                p=r['proof'];need(type(p) is dict and set(p)==b.PROOF_FIELDS and p['source_def_hash']==c['source_def_hash'],'Instance capture declaration receipt mismatch')
                need(b.eq(p['calls'],inv['calls']) and inv['calls_status']=='ready','Instance proof calls not actual Link inventory')
            else:need(s=='unavailable' and reason in INSTANCE_LATE,'unrecognized post-capture Instance guard')
        else:
            if s=='checked_plain':need(reason=='checked_plain' and kind=='plain','checked Plain origin/status mismatch')
            else:need(s=='unavailable' and reason in PLAIN_LATE,'unrecognized post-capture Plain guard')
        if reason=='proof_calls_unavailable':need(inv['calls_status']=='unavailable','proof Calls-unavailable differs actual Link facet')
        if reason=='proof_calls_decode_failed':need(inv['calls_status']=='decode_failed','proof Calls-decode-failed differs actual Link facet')
        return kind
    def plain_detached(self,g,owners,ops):
        """Do not relabel a Plain graph as Instance. The same narrow paired
        local field suffix policy is checked explicitly and raw order retained.
        Caller has separately verified candidate compiler source and same
        materializer/Pack implementation; never invent a parent."""
        found={t:[x for x in g[t] if x['up'] is None and x['steps']] for t in ('paths','places')}
        n=len(found['paths']);need(len(found['places'])==n,'unpaired Plain detached suffix')
        if n==0:return {'paths':set(),'places':set()}
        starts={t:len(g[t])-n for t in found};ids={t:set(range(starts[t],len(g[t]))) for t in found}
        for t in found:
            need([x['id'] for x in found[t]]==list(range(starts[t],len(g[t]))),'Plain detached not trailing materializer suffix')
            for x in found[t]:
                need(x['root_kind']=='local' and b.uint(x['root_id'],g['local_count']) and all(s['kind']=='field' for s in x['steps']),'unsupported Plain detached projection')
                prefix=[z['id'] for z in g[t] if (z['root_kind'],z['root_id'],z['steps'])==(x['root_kind'],x['root_id'],x['steps'][:-1])]
                eq=[z['id'] for z in g[t] if (z['root_kind'],z['root_id'],z['steps'])==(x['root_kind'],x['root_id'],x['steps'])]
                need(len(prefix)==1 and prefix[0]<starts[t] and eq==[x['id']],'ambiguous Plain detached preexisting prefix')
            need(all(z['up'] not in ids[t] for z in g[t]),'detached Plain row used as parent')
        for path,p in zip(found['paths'],found['places']):
            need(p['path_id']==path['id'] and (p['root_kind'],p['root_id'],self.g.erase(p['steps']))==(path['root_kind'],path['root_id'],path['steps']),'Plain detached path/place identity mismatch')
        need(all(z['path_id'] not in ids['paths'] for z in g['places'][:starts['places']]),'earlier syntactic place points to detached path')
        need(all(z['place'] not in ids['places'] for z in g['uses']) and all(z['target_place'] not in ids['places'] for z in g['transfers']) and all(a.get('place') not in ids['places'] for o in ops for a in o['args']),'Plain detached projection used by actual source op')
        need(all(l['holder'] not in ids['places'] and all(p not in ids['places'] for p in l['lenders']) for l in owners['loans']),'Plain detached projection used by actual loan')
        for d in owners['drops']:need(b.uint(d['place'],g['place_count']),'Plain drop outside graph');self.g.wire_point(d['at'],g['op_count'],g['block_count'])
        return ids
    def plain_graph(self,p,r,src,cfg,facts,source_evidence):
        g=p['place_graph'];need(type(g) is dict and (g['caller'],g['file'],g['body'],g['phase'])==(r['caller'],r['file'],r['caller']+'#instance:'+r['unit_id'],'plain_checked') and g['facts_complete'] is True,'Plain graph scope/completeness differs')
        need(all(b.uint(g[k]) for k in ('local_count','temp_count','block_count','type_count','op_count','path_count','place_count','use_count')) and all(g[k]==p[k] for k in COUNT_FIELDS if k!='release_count'),'Plain graph count differs')
        v=self.g
        for t,count in (('locals','local_count'),('paths','path_count'),('places','place_count'),('uses','use_count')):need(v.dense(g[t],g[count]),'non-dense Plain '+t)
        for l in g['locals']:
            need(b.uint(l['type_id'],g['type_count']) and l['mode'] in ('view','mut','move') and l['role'] in ('user','loop_source','pattern_root'),'Plain local type/mode/role invalid')
            need(l['pattern_exit'] in ('whole','apart') if l['role']=='pattern_root' else l['pattern_exit'] is None,'Plain pattern exit invalid')
            need(l['pres_local'] is None or b.uint(l['pres_local']),'Plain presentation local invalid')
        need(source_evidence is True,'new Plain graph requires actual reviewed compiler/materializer source')
        detached=self.plain_detached(g,p['ownership'],p['operations'])
        for t,erased in (('paths',True),('places',False)):
            rows=g[t]
            for x in rows:
                root={'local':g['local_count'],'temp':g['temp_count'],'arena':g['block_count']};need(x['root_kind'] in root and b.uint(x['root_id'],root[x['root_kind']]),'Plain root outside graph')
                v.steps(x['steps'],erased,g['temp_count']);up=x['up']
                if up is not None:
                    need(b.uint(up,len(rows)) and up!=x['id'],'Plain parent invalid');parent=rows[up]
                    need((parent['root_kind'],parent['root_id'],parent['steps'])==(x['root_kind'],x['root_id'],x['steps'][:-1]),'Plain projection parent contradicts exact prefix')
                else:need(not x['steps'] or x['id'] in detached[t],'Plain projected row has no checked parent/provenance')
                if not erased:
                    need(b.uint(x['type_id'],g['type_count']) and b.uint(x['path_id'],g['path_count']),'Plain Place type/path outside graph');q=g['paths'][x['path_id']]
                    need((q['root_kind'],q['root_id'],q['steps'])==(x['root_kind'],x['root_id'],v.erase(x['steps'])),'Plain Place/Path erasure differs')
        for u in g['uses']:
            need(type(u) is dict and b.uint(u['place'],g['place_count']) and u['how'] in ('view','mut','move','value','copy') and b.uint(u['acquire_op'],g['op_count']) and b.uint(u['consumer_op'],g['op_count']) and u['release'] in ('read','copy','take','drop_after'),'Plain Use/Release outside actual graph')
        seen=set();expected={'read':('use_id','result_temp'),'fill':('target_place','source_temp'),'bind':('use_id','target_local')}
        for t in g['transfers']:
            o=t['op'];need(b.uint(o,g['op_count']) and o not in seen and t['kind'] in expected,'Plain transfer malformed');seen.add(o)
            a,z=t['start'],t['end'];need((a is None)==(z is None),'Plain transfer partial span')
            if a is not None:need(b.uint(t['expr_id'],2**32) and b.uint(a) and b.uint(z) and p['source_start']<=a<z<=p['source_end'],'Plain transfer outside original declaration');src[a:z].decode('utf8')
            for k,n in (('use_id',g['use_count']),('result_temp',g['temp_count']),('target_place',g['place_count']),('source_temp',g['temp_count']),('target_local',g['local_count'])):need(b.uint(t[k],n) if k in expected[t['kind']] else t[k] is None,'Plain transfer coordinates mismatch')
        projection=bool(any(z['steps'] for t in ('paths','places') for z in g[t]));cfg_bound=bool(g['places'] or g['paths'] or g['uses']);facts_bound=bool(g['uses'] or p['ownership']['loans'] or p['ownership']['drops'])
        # Bind every meaningful exact serialized table when it exists, not
        # only field projections. Empty all-zero vectors need no invented
        # offset; an ambiguous nonempty packed span is refused.
        if cfg_bound:v.bind_cfg_projection(g,cfg)
        if facts_bound or projection:v.bind_facts_projection(g,p['ownership'],facts);facts_bound=True
        return {'packed_nontrivial_projection_bound':projection,'packed_nonempty_cfg_rows_bound':cfg_bound,'packed_nonempty_ownership_rows_bound':facts_bound,'detached_paths':len(detached['paths']),'detached_places':len(detached['places']),'invented_parent_ids':False}
    def plain(self,r,src,inv,source_evidence):
        v=self.v;p=r['plain_proof'];c=r['capture_observation'];key=(r['id_hi'],r['id_lo'])
        need(type(p) is dict and set(p)==PLAIN_FIELDS and p['facts_complete'] is True and b.hash64(p['source_def_hash']) and p['source_def_hash']==c['source_def_hash'] and (p['source_hi'],p['source_lo'])==key,'actual Plain source/complete proof mismatch')
        need(type(p['request_key']) is dict and p['request_key']['def']['kind']=='definition' and (p['request_key']['def']['hi'],p['request_key']['def']['lo'])==key and p['request_key']['op'] is None and p['request_key']['is_plain'] is True and p['request_key']['canonical_id']==r['unit_id'] and r['specialization'] is None,'Plain request identity must remain actual blank key')
        self.key_diag(p['request_key']);v.key(p['request_key'])
        need(b.hash64(p['access_checked_unit_sha256']) and p['access_checked_unit_sha256']==c['access_checked_unit_sha256'],'actual sealed Access digest differs')
        a,z=p['source_start'],p['source_end'];need(b.uint(a) and b.uint(z) and a<z<=len(src),'Plain declaration source span invalid');src[a:z].decode('utf8')
        cfg=v.digest_bytes(p,'cfg');facts=v.digest_bytes(p,'facts');env=p['env_rows'];slots=p['slots']
        need(type(env) is list and type(slots) is list and [e['index'] for e in env]==list(range(len(env))) and all(type(e['index']) is int for e in env),'Plain environment not dense')
        for e in env:
            need(type(e) is dict and set(e)=={'index','subject','def_hash','sig_hash','edges'} and b.hash64(e['def_hash']) and b.hash64(e['sig_hash']) and type(e['edges']) is list and all(x is None or b.uint(x,len(env)) for x in e['edges']),'Plain environment receipt invalid');self.subject(e['subject'])
        need(all(b.uint(x,len(env)) or (type(x) is int and x==2**32-1) for x in slots),'Plain slot outside same environment')
        if p['analysis_kind']=='access_concrete':
            need(c['reason']=='captured_plain_concrete' and c['access_kind']=='solved_concrete' and c['concrete_gate']=='access_concrete_exact' and p['env_provenance']=='instance_env_mapped_access_slots','Concrete Access provenance differs')
            rows=p['access_slot_lineages'];need(type(rows) is list and len(rows)==len(slots),'Concrete exact slot lineage rows missing')
            for i,x in enumerate(rows):
                if x is None:need(slots[i]==2**32-1,'Concrete absent Access lineage mapped to invented env row')
                else:self.subject(x);need(b.uint(slots[i],len(env)) and b.eq(x,env[slots[i]]['subject']),'Concrete exact Access slot lineage mismatch')
        elif p['analysis_kind']=='instance_value':need(c['reason']=='captured_plain_value' and c['access_kind']=='value' and p['env_provenance']=='instance_solver' and p['access_slot_lineages'] is None,'Plain Value presented false Access slot evidence')
        else:raise b.Refusal('unknown Plain proof analysis kind')
        need(all(b.uint(p[k]) for k in COUNT_FIELDS) and p['use_count']==p['release_count'],'Plain facts release/count mismatch')
        graph=self.plain_graph(p,r,src,cfg,facts,source_evidence)
        ops=p['operations'];need(type(ops) is list and [x['op'] for x in ops]==list(range(p['op_count'])) and all(type(x['op']) is int for x in ops),'Plain graph op coordinates not dense')
        for o in ops:
            x,y=o['start'],o['end'];need((x is None)==(y is None),'Plain partial op span')
            if x is not None:need(b.uint(o['expr_id'],2**32) and b.uint(x) and b.uint(y) and a<=x<y<=z,'Plain graph op outside original anchor');src[x:y].decode('utf8')
            if o['callee_slot'] is not None:
                i=o['callee_slot'];need(b.uint(i,len(slots)) and slots[i]!=2**32-1,'Plain call slot missing exact lineage')
            if o['result_temp'] is not None:need(b.uint(o['result_temp'],p['temp_count']),'Plain result temp outside graph')
            if o['result_ty_id'] is not None:need(b.uint(o['result_ty_id'],p['type_count']),'Plain result type outside graph')
            for arg in o['args']:
                if arg['ty_id'] is not None:need(b.uint(arg['ty_id'],p['type_count']),'Plain arg type outside graph')
                if arg['use_id'] is not None:need(b.uint(arg['use_id'],p['use_count']) and arg['temp'] is None and b.uint(arg['place'],p['place_count']) and arg['release'] in ('read','copy','take','drop_after'),'Plain actual use/release mismatch')
                else:need(b.uint(arg['temp'],p['temp_count']) and arg['release'] is None,'Plain temp arg invalid')
        ow=p['ownership'];need(type(ow) is dict and set(ow)=={'caller','loans','drops'} and ow['caller']==r['caller'],'Plain ownership caller differs')
        for loan in ow['loans']:
            need(loan['kind'] in ('mut','view') and (loan['holder'] is None or b.uint(loan['holder'],p['place_count'])) and all(b.uint(x,p['place_count']) for x in loan['lenders']),'Plain loan outside graph')
            v.point(loan['starts'],p['op_count'],p['block_count'])
            for x in loan['ends']:v.point(x,p['op_count'],p['block_count'])
        for x in ow['drops']:need(b.uint(x['place'],p['place_count']),'Plain drop outside graph');v.point(x['at'],p['op_count'],p['block_count'])
        need(inv['calls_status']=='ready' and b.eq(p['calls'],inv['calls']) and self.calls_hash(p['calls'])==inv['calls_sha256'],'Plain Calls not exact actual Link inventory')
        return {'actual_plain_analysis_kind':p['analysis_kind'],'source_span':[a,z],'env_provenance':p['env_provenance'],'no_origin_key':True,'graph':graph,'native_consumer_eligibility_claimed':False}
    def verify(self,report,source_root,*,old=None,compiler_source_verified=False,partial_closed=False):
        need(type(report) is dict and set(report)==b.REPORT_FIELDS|{'link_products'} and type(report['schema']) is int and report['schema']==1 and report['compiler_sha']==b.COMPILER and report['proof_scope']=='closed_instance_query','not reviewed additive origin report')
        need(not partial_closed or old is None,'partial new-closed validation cannot weaken old exact proof scope')
        if old is not None:parity,sources=b.compare_old_rows(old,report,source_root,ORIGIN_EXTRA,'rev3_checked_unit_sha256',allowed_new_report_fields={'link_products'})
        else:parity=None;sources=b.selected_sources(report,source_root)
        defs=b.source_defs(report);seen=set()
        for r in report['instances']:
            need(type(r) is dict and set(r)==b.ROW_FIELDS|ORIGIN_EXTRA,'new observation field set mismatch')
            key=b.check_identity(r,defs,sources);need(key[:-1] not in seen,'duplicate selected observation');seen.add(key[:-1])
        inv,links=self.inventory(report,source_root)
        anchors=self.expanded_anchors if self.expanded_anchors is not None else load_historical_source_anchors(sources,self.syntax_manifest)
        need(self.expanded_anchors is None or set(self.expanded_anchors)==set(sources),'actual expanded source anchors differ scope')
        reasons=collections.Counter();origins=collections.Counter();statuses=collections.Counter();plain_kinds=collections.Counter();row_results=[];closed=[];accepted={};partial_closed_receipts=[]
        for r in report['instances']:
            key=b.product(r);lk=links[key];kind=self.row_observation(r,lk);reasons[r['reason']]+=1;origins[kind]+=1;statuses[r['status']]+=1
            proof=None;refused=None;instance_proof=None;instance_refused=None;p=None
            if r['status']=='checked_plain':
                try:
                    proof=self.plain(r,sources[r['file']],lk,compiler_source_verified);proof['source_anchor_receipt']=anchor_check(r,r['plain_proof'],sources[r['file']],anchors);plain_kinds[proof['actual_plain_analysis_kind']]+=1;p=r['plain_proof'];accepted[key]=p
                except (ValueError,KeyError,TypeError,AssertionError,OSError,IndexError) as e:refused=str(e)
            elif r['status']=='checked_instance':
                need(type(r['proof']) is dict and set(r['proof'])==b.PROOF_FIELDS,'bad original Instance proof schema');p=r['proof']
                if partial_closed:
                    # Validate only this actual emitted Instance row; a refusal
                    # stays attached to its producer-checked row, never rewritten
                    # as a guessed unavailable or Plain proof.
                    one={k:report[k] for k in b.REPORT_FIELDS-{'instances'}};one['instances']=[{k:r[k] for k in b.ROW_FIELDS}]
                    try:
                        need(compiler_source_verified,'actual reviewed compiler source required')
                        sub=self.v.verify(one,source_root,self.old_compiler_source);need(sub['checked_instances']==1,'individual Instance proof receipt missing')
                        instance_proof={'actual_instance_validator_accepts':True,'packed_projected_instances':sub['packed_projected_instances'],'detached_path_rows':sub['detached_path_rows'],'detached_place_rows':sub['detached_place_rows'],'no_parent_inferred':True}
                        if self.expanded_anchors is not None:
                            try:instance_proof['source_anchor_receipt']=anchor_check(r,p,sources[r['file']],anchors)
                            except (ValueError,KeyError,TypeError,AssertionError,OSError,IndexError):instance_proof=None;raise
                        closed.append(r);accepted[key]=p;partial_closed_receipts.append(instance_proof)
                    except (ValueError,KeyError,TypeError,AssertionError,OSError,IndexError) as e:instance_refused=str(e)
                else:closed.append(r);accepted[key]=p
            row_results.append({'id_hi':r['id_hi'],'id_lo':r['id_lo'],'caller':r['caller'],'file':r['file'],'unit_id':r['unit_id'],'specialization':r['specialization'],'producer_status':r['status'],'reason':r['reason'],'observed_origin_kind':kind,'capture_reason':r['capture_observation']['reason'] if r['capture_observation'] is not None else None,'independent_plain_proof':proof,'independent_plain_refusal':refused,'independent_instance_proof':instance_proof,'independent_instance_refusal':instance_refused})
        # Validate actual closed spellings using the known strict old gate on a
        # compatibility projection of NEW Instance proofs only. Plain is never
        # relabeled as Instance; its rows are excluded from that proof lane.
        closed_gate=None
        if closed and not partial_closed:
            need(compiler_source_verified,'actual reviewed compiler source required for closed proof')
            base={k:report[k] for k in b.REPORT_FIELDS-{'instances'}};legacy=[]
            for r in report['instances']:
                q={k:r[k] for k in b.ROW_FIELDS}
                if r['status']!='checked_instance':q['status']='unavailable';q['proof']=None
                legacy.append(q)
            base['instances']=legacy
            closed_gate=self.v.verify(base,source_root,self.old_compiler_source)
            need(closed_gate['checked_instances']==len(closed),'closed proof validator count differs')
            for row in row_results:
                if row['producer_status']=='checked_instance':row['independent_instance_proof']={'actual_instance_validator_accepts':True,'covered_by_strict_aggregate_gate':True,'no_parent_inferred':True}
        elif partial_closed:closed_gate={'individual_actual_instance_rows_accepted':len(partial_closed_receipts),'producer_only_rows_refused':statuses['checked_instance']-len(partial_closed_receipts),'no_parent_inferred':True}
        out={'report_metadata_exact_prior':old is not None,'legacy_parity':parity,'producer_status_counts':dict(statuses),'observed_origin_kind_counts':dict(origins),'actual_first_reason_counts':dict(reasons),'checked_instance_independent_count':len(closed),'checked_instance_producer_only_or_refused':statuses['checked_instance']-len(closed),'checked_plain_independent_count':sum(plain_kinds.values()),'checked_plain_analysis_kind_counts':dict(plain_kinds),'checked_plain_producer_only_or_refused':statuses['checked_plain']-sum(plain_kinds.values()),'unavailable_producer_count':statuses['unavailable'],'old_distinct_closed_structural_gate':closed_gate,'inventory':inv,'rows':row_results,'no_unused_rows_claimed':True,'source_parent_inferred':False,'semantic_consumer_or_app_readiness_claimed':False,'host_executed':False,'native_linked':False}
        if old is not None:
            old_by={b.product(r):r for r in old['instances']}
            old_unavail=[x for x in row_results if old_by[(x['id_hi'],x['id_lo'],x['specialization'],x['unit_id'])]['status']=='unavailable']
            out['old_unavailable_rows']=len(old_unavail)
            out['old_unavailable_now_independently_checked']=sum(x['producer_status']=='checked_instance' or x['independent_plain_proof'] is not None for x in old_unavail)
            out['old_unavailable_remaining']=len(old_unavail)-out['old_unavailable_now_independently_checked']
            out['old_unknown_reasons_now_observed']=sum(x['observed_origin_kind']!='unknown' and x['reason'] not in EARLY_OBS for x in old_unavail)
            out['old_unavailable_reason_counts']=dict(collections.Counter(x['reason'] for x in old_unavail))
            out['exact_incoming_static_edges']=b.incoming(old,accepted)
        return out


ENTRY_FILES={'libs/switchblade_host/host.blood','libs/ui/host_abi.blood','src/host/app_services.blood','src/main.blood','src/search/index_walk.blood'}


def anchor_check(r,proof,src,anchors):
    a,z=proof['source_start'],proof['source_end']
    if anchors is None:return {'kind':'actual_compiler_projected_span_on_exact_fixture_bytes','begin':a,'end':z,'sha256':b.sha(src[a:z]),'historical_surface_crosswalk':False}
    ds=anchors[r['file']].get(r['caller'],[])
    need(len(ds)==1 and ds[0]['kind']=='fn','Plain lacks one exact prior authored ordinary Surface owner')
    d=ds[0];need(z==d['end'],'Plain proof end differs exact original Surface owner')
    if a not in (d['start'],d.get('head')):
        # Storage anchors include authored doc prefix while Surface declaration
        # start omits it. Permit exactly the reported original doc lines only.
        need(a<d['start'],'Plain proof start outside authored declaration')
        before=src[a:d['start']].decode('utf8');actual=[x.strip() for x in before.splitlines() if x.strip()];expected=[x.strip() for x in d['doc_lines'] if x.strip()]
        need(bool(expected) and actual==expected and all(x.startswith('///') for x in actual),'Plain earlier prefix is not the actual authored doc-lines')
    # Source effects/generics are separate native-consumer work: recorded,
    # never used to guess the compiler's actual origin or promote emission.
    return {'kind':'historical_actual_surface_exact_original_owner','surface_id':d['id'],'surface_span':[d['start'],d['end']],'compiler_span':[a,z],'source_sha256':b.sha(src[a:z]),'historical_surface_crosswalk':True,'source_visibility':d.get('visibility'),'source_has_needs':d.get('has_needs'),'source_generic_count':d.get('generic_count'),'source_effect_consumer_eligibility_claimed':False}


REVIEWED_PATCH='f2e31c466e6e8fe9d10251a89f1138aec5fa26e9d094b980203dada6ee5765c2'


REVIEWED_MANIFEST='c882661c15092a1cee8d161537ef594e6a3b30b35e7eabd5b1bdc5c9ef4de692'


SCHEMA_AUDIT='0b12e26dba94fd74214441230c4ae5bb948fef87027106dddefb469fcaac66c2'


STAGE='compiler/query/stage_inst.blood'; REPORT='compiler/drive/instance_report.blood'


REVIEWED_SOURCE={'compiler/query/stage_inst.blood':'e137ff78925984aa0204ebcf0984c032e1e8887dd0ddb6e55b9b880dce092d79',
 'compiler/drive/instance_report.blood':'a3ad0df9133832b962dcf77013f21306fa17a132a2820a099811f6f3748586d0',
 'compiler/query/session.blood':'886195cfc14b23c64decc8ecba2358c22da6bb6f1ca87a72a77d5f045ab450b8',
 'compiler/ir/hash.blood':'5ff868d5fc1d05483c26093e538fc67a82ba3cfa58975ca5c78ac027fb79b953',
 'pkg/core/identity.blood':'1718709f8ea70940172916be56f0727ea04a19d6a8d7774ae8d681cebb607f7e',
 'compiler/link/instances.blood':'2beb1b8edcc794694105ef4f45c8e8680f8a2393c84ac29337783a463e9e97eb'}


def declaration_fields(text,name):
    m=re.search(r'(?m)^\s*(?:pub|priv)\s+struct\s+'+re.escape(name)+r'\s*\{([^}]*?)^\}',text,re.S|re.M)
    need(m is not None,'source struct declaration not found '+name)
    rows=[]
    for l in m.group(1).splitlines():
        l=l.strip()
        if not l or l.startswith('//'):continue
        f=re.fullmatch(r'(?:(?:pub|priv)\s+)?([a-zA-Z_][a-zA-Z0-9_]*)\s*:\s*([^=]+?)(?:\s*=.*)?',l)
        need(f is not None,'unreviewed source field line '+l);rows.append((f.group(1),re.sub(r'\s+','',f.group(2))))
    need(len({a for a,z in rows})==len(rows),'duplicate source field');return rows


def function_text(src,name):
    m=re.search(r'(?m)^\s*(?:pub|priv) fn '+re.escape(name)+r'\b.*?^\}',src,re.S|re.M);need(m is not None,'exact source function not found '+name);return m.group(0).strip()


HISTORICAL_ENTRY_SYNTAX_CANONICAL_SHA={'libs/switchblade_host/host.blood': 'd8a08d990f9ac1f2c484378f2c496087ddf5c3cd47f3523e1afbba901d9a196a', 'libs/ui/host_abi.blood': '79a80c038461140499983a5334b17909e78cf1c02daf1f639f1a31a3c8f68f41', 'src/host/app_services.blood': '50a03391af10d3bbead818e95888183478adcc47257409e620e5d2664f9ef345', 'src/main.blood': '1370f878fd8ce6e52aa0b77e3ece440c31fedf679c44001ab3a0e8e4724232d0', 'src/search/index_walk.blood': '2e7b1d2e2f6752216c40bd104e57616e8b12002f6cef4cedd6b870a77a31ccf2'}

def load_historical_source_anchors(sources,manifest):
    if set(sources)!=ENTRY_FILES:return None
    need(type(manifest) is dict and set(manifest)==ENTRY_FILES,'explicit pinned actual Entry5 Surface reports required')
    result={}
    for f,src in sources.items():
        row=manifest[f];need(set(row)=={'path','sha256'},'actual source syntax report pin shape differs')
        q=b.decode(b.pinned(Path(row['path']),row['sha256']))
        need(b.cj(q)==HISTORICAL_ENTRY_SYNTAX_CANONICAL_SHA[f] and q['file']==f and q['source_sha256']==b.sha(src) and q['source_bytes']==len(src),'exact historical actual Surface payload/source differs')
        result[f]=collections.defaultdict(list)
        for d in q['declarations']+q.get('members',[]):
            if d.get('canonical'):result[f][d['canonical']].append(d)
    return result
