"""Independent streamed R4b static index gate.

This is a data validator, not a compiler launcher. The public proof receipt
is written only by the provenance-bound caller (see verify_focused_actual).
All actual parent Parameters vectors and all JSON UnitCall Pack vectors are
checked. We never collect all CheckedUnit/Body bytes. Raw base/facet hashes
remain producer observations; selected retained suffixes/known prior proof
rows can independently be compared without promoting unselected bodies.
"""
from __future__ import annotations
from pathlib import Path
import collections,gc,hashlib,re,os
import baseline_core as b
import origin_gate as origin
import focused_wire as w
import proof_pack as pp
need=b.need
MAX_LINK=32*1024**2
MAX_PARENT=16*1024**2
MAX_TOTAL_PARENT=256*1024**2
MAX_WIRE=96*1024**2
MAX_REPORT_LINE=128*1024**2
MAX_STREAM=768*1024**2 # independently bounded raw transport, not a body materialization
HASH_FIELDS=('checked_unit_sha256','base_checked_sha256','checked_suffix_sha256','body_sha256','calls_sha256','projection_sha256')
REPORT_FIELDS={'selection_mode','request_sha256','request','source_storage','requested_link_rows','report'}
REQUEST_FIELDS={'schema','entry','target','baseline_link_receipt_sha256','workspace_sha256','files','products'}
REQUEST_ROW_FIELDS={'id_hi','id_lo','specialization','unit_id','file','link_unit_kind','link_unit_hash'}
ROOT_FIELDS={'caller','id_hi','id_lo'}
META_FIELDS={'kind','schema','workspace_sha256','entry','target','request_sha256','root_product_hex','capture_products_hex','semantic_parameters','link_inputs_hex','link_inputs_sha256','link_inputs_bytes'}
PRODUCT_FIELDS={'kind','row_index','dev_row_hex','captured','checked_unit_sha256','base_checked_sha256','base_checked_bytes','checked_suffix_sha256','body_sha256','calls_sha256','projection_sha256','parent_row_index'}
PARENT_FIELDS={'kind','row_index','dev_row_hex','calls_hex','calls_sha256','calls_bytes','parameters_hex','parameters_sha256','parameters_bytes','children'}
CHILD_FIELDS={'child_row_index','input_key_hex','request_sha256','request_bytes'}
FOOTER_FIELDS={'kind','products','specialized','parent_rows','parameter_bytes','index_complete'}
HEX=re.compile(r'[0-9a-f]+\Z')
def keys(x,expected,label):
    need(type(x)is dict and set(x)==expected,'unexpected exact '+label+' schema')
def sha(raw):return b.sha(raw)
def hexraw(x,cap,label,*,digest=None,size=None):
    need(type(x)is str and len(x)%2==0 and 0<len(x)<=2*cap and HEX.fullmatch(x),'raw '+label+' hex invalid/over cap')
    raw=bytes.fromhex(x)
    if size is not None:need(type(size)is int and size==len(raw),'raw '+label+' size differs')
    if digest is not None:need(b.hash64(digest) and sha(raw)==digest,'raw '+label+' SHA differs')
    return raw
def identity(x):
    k=(x['id_hi'],x['id_lo'],x['specialization'])
    need(all(b.uint(i)for i in k[:2])and(k[2]is None or b.hash64(k[2])),'bad actual DevKey')
    return k
def product(x):
    need(b.hash64(x['unit_id']),'bad actual unit id')
    return (*identity(x),x['unit_id'])
def site_norm(f,kind,root,source_map):
    need((kind is None)==(f is None),'partial actual source site')
    if f is None:return None
    need(type(f)is str and f and kind in ('local','mounted'),'bad actual source site')
    if kind=='local':
        if f.startswith(str(root)+'/'):
            rel=f[len(str(root))+1:];b.u(rel)
            if rel in source_map:return ('verified_source',rel)
        elif f in source_map:return ('verified_source',b.u(f))
    return ('literal_site',f)
def normalized_link(x,root,source_map):
    keys(x,origin.LINK_FIELDS,'Link row')
    return {k:x[k]for k in x if k not in ('selected_source_def','source_file')}|{'source_file':site_norm(x['source_file'],x['source_origin'],root,source_map)}
def canon_call_rows(rows):
    need(type(rows)is list,'actual full Calls missing')
    for x in rows:
        keys(x,origin.CALL_FIELDS,'UnitCall')
        product(x);need(b.uint(x['target_mask'],256),'invalid raw target mask')
    packed=w.calls_raw(rows)
    return sha(packed)
def guard(floor):
    if floor is None:return
    vals={z.split(':')[0]:int(z.split()[1])*1024 for z in Path('/proc/meminfo').read_text().splitlines()if z.startswith('MemAvailable:')}
    need(vals['MemAvailable']>=floor,'read-only validation memory guard')
class Stream:
    def __init__(self,path,pin,floor=None):
        b.regular(path);need(b.hash64(pin),'explicit actual stream SHA required');need(path.stat().st_size<=MAX_STREAM,'index stream exceeds independent transport limit')
        self.path=path;self.pin=pin;self.f=path.open('rb');self.hash=hashlib.sha256();self.n=0;self.floor=floor
    def __enter__(self):return self
    def __exit__(self,*_):self.f.close()
    def row(self,cap):
        guard(self.floor)
        a=self.f.readline(cap+1)
        need(a and a.endswith(b'\n') and len(a)<=cap,'incomplete/oversized actual JSONL record')
        self.hash.update(a);self.n+=len(a);need(self.n<=MAX_STREAM,'actual index transport cap crossed')
        return b.decode(a)
    def finish(self):
        need(self.f.read(1)==b'' and self.hash.hexdigest()==self.pin,'trailing raw records or actual stream digest mismatch')
        need(self.path.stat().st_size==self.n,'actual stream changed during validation')
        return self.n
def validate_request(req,root,workspace_sha,source_read,prior_gate_sha):
    keys(req,REQUEST_FIELDS,'exact product request')
    need(type(req['schema'])is int and req['schema']==1 and req['workspace_sha256']==workspace_sha and req['baseline_link_receipt_sha256']==prior_gate_sha,'request workspace/prior receipt differs')
    keys(req['entry'],ROOT_FIELDS,'exact entry');entry=req['entry'];need(type(entry['caller'])is str and entry['caller'] and all(b.uint(entry[k])for k in ('id_hi','id_lo')) and type(req['target'])is str and req['target'],'invalid exact entry/target')
    need(type(req['files'])is list and 1<=len(req['files'])<=256 and type(req['products'])is list and 1<=len(req['products'])<=256,'bounded product/source scope')
    files={}
    for s in req['files']:
        keys(s,{'file','sha256','bytes'},'request source')
        f=b.u(s['file']);need(f.endswith('.blood')and f not in files and b.hash64(s['sha256'])and b.uint(s['bytes'],8*1024**2+1),'invalid exact requested source')
        raw=source_read(f);need(sha(raw)==s['sha256']and len(raw)==s['bytes'],'exact requested source bytes differ');raw.decode()
        files[f]=s
    wanted={}
    for x in req['products']:
        keys(x,REQUEST_ROW_FIELDS,'request product');k=identity(x)
        need(k not in wanted and x['file']in files and b.hash64(x['link_unit_hash']) and b.hash64(x['unit_id']) and x['link_unit_kind']in ('symbol','content'),'invalid/duplicate requested product')
        wanted[k]=x
    need({x['file']for x in wanted.values()}==set(files),'request source without exact product')
    return files,wanted
def check_prior_receipt(old,g,oldsha):
    need(g['host_executed'] is g['native_linked'] is False and g['build']['actual_build_exit_zero']is True and g['build']['actual_check_diagnostics_zero']is True,'prior actual static compiler receipt missing')
    if g['schema']=='r3b-special-origin-independent-actual-v1':
        a=g['actual'];need(a['stdout_sha256']==oldsha and a['actual_clean_static_compiler_exit']is True,'prior actual raw receipt differs')
        data=g['data_gate'];inv=data['inventory'];rs=data['rows']
        accepted=lambda p:(p['old_independent_proof_preserved']is True or p.get('independent_special_proof')is not None) and p.get('independent_special_refusal')is None
        count=data['independent_total_count']
    elif g['schema']=='r3b-new-additive-source-independent-actual-v1':
        a=g['actual'];need(a['actual_raw_sha256']==oldsha and a['no_app_or_host_executed']is True,'prior additive actual raw receipt differs')
        data=g['data_gate'];inv=data['actual_inventory'];rs=data['rows'];count=data['independently_checked_total']
        accepted=lambda p:p['independent_proof']is not None and p.get('independent_refusal')is None
    elif g['schema']=='r3b-nested-provider-independent-actual-v1':
        need(g['actual_raw_sha256']==oldsha and g['compiler_executed_by_gate']is False,'prior nested actual raw receipt differs')
        data=g['independent_proof_gate'];inv=data['actual_inventory'];rs=data['rows'];count=data['independently_checked_total']
        accepted=lambda p:p['independent_proof']is not None and p.get('independent_refusal')is None
    else:raise ValueError('unreviewed prior actual proof receipt schema')
    need(inv['actual_link_inventory_rows']==len(old['link_products'])and inv['all_ready_calls_packed_sha_recomputed']is True,'prior independently checked complete Link inventory missing')
    rows={product(x):x for x in rs};obs={product(x):x for x in old['instances']}
    need(len(rows)==len(rs) and len(obs)==len(old['instances'])and set(rows)==set(obs),'prior actual selected proof rows incomplete')
    verified={}
    for k,o in obs.items():
        rr=rows[k];need(rr['producer_status']==o['status']and rr['producer_reason']==o['reason'] and rr['caller']==o['caller'] and rr['file']==o['file'],'prior proof receipt identity differs')
        verified[k]={'canonical_row_sha256':b.cj(o),'accepted':bool(accepted(rr)),'producer_status':o['status'],'caller':o['caller'],'file':o['file'],'checked_unit_sha256':o['checked_unit_sha256']}
    need(sum(x['accepted']for x in verified.values())==count,'prior independent proof count differs')
    return verified
def prior_report(path,pin,gate,old_root,source_map,source_read):
    # One prior normal report record, bounded before loading. Only keep Link
    # metadata and canonical proof digests after independently checking receipt.
    b.regular(path);need(path.stat().st_size<=MAX_REPORT_LINE,'prior report exceeds bounded independent record')
    old=b.decode(b.pinned(path,pin));need(set(old)==b.REPORT_FIELDS|{'link_products'} and old['schema']==1 and old['compiler_sha']==b.COMPILER and old['proof_scope']=='closed_instance_query','prior actual report schema differs')
    proof=check_prior_receipt(old,gate,pin);links=old['link_products'];seen=set()
    for i,x in enumerate(links):
        keys(x,origin.LINK_FIELDS,'prior actual Link row')
        k=identity(x);need(k not in seen and x['row_index']==i and x['calls_status']=='ready'and canon_call_rows(x['calls'])==x['calls_sha256'],'prior actual complete Link/Calls differs');seen.add(k)
    for s in old['source_files']:
        f=b.u(s['file']);need(f in source_map and sha(source_read(f))==s['sha256']and b.sha_file(old_root/f)==s['sha256'],'prior exact selected source differs')
    return {'entry':{'caller':old['entry'],'id_hi':old['entry_hi'],'id_lo':old['entry_lo']},'target':old['target'],'links':links,'proofs':proof}
def raw_suffix(row,gate):
    # Actual successful R3b retained suffix proof. If projection was refused,
    # do not guess retained Option bytes or allow a semantic promotion.
    if row['status']=='unavailable':return None
    v=gate.v;analysis=pp.opt(row['proof'],lambda p:pp.pack_proof(p,row['specialization'],gate))
    cap=pp.pack_capture(row['capture_observation'],v);plain=pp.opt(row['plain_proof'],lambda p:pp.pack_proof(p,row['specialization'],gate));special=pp.new_suffix(row,gate)
    need(row['capture_observation']is not None and special is not None,'actual selected retained suffix cannot be reconstructed')
    rest=cap+plain+special
    need(len(rest)==row['checked_unit_appended_bytes']and sha(rest)==row['checked_unit_appended_sha256'],'actual selected combined suffix differs')
    need(row['r1_checked_unit_bytes']==row['rev3_checked_unit_bytes']+len(cap)+len(plain),'old selected R1/Rev3 boundary differs')
    need(row['rev3_checked_unit_bytes']>len(analysis),'selected base prefix absent')
    out=analysis+rest
    return {'base_checked_bytes':row['rev3_checked_unit_bytes']-len(analysis),'checked_suffix_sha256':sha(out),'checked_suffix_bytes':len(out),'exact_selected_suffix_reconstructed':True}
def report_gate(envelope,req,req_sha,files,wanted,prior,old_root,new_root,source_map,gate):
    keys(envelope,REPORT_FIELDS,'index report envelope')
    need(envelope['selection_mode']=='exact_products' and envelope['request_sha256']==req_sha and b.eq(envelope['request'],req),'actual indexed exact product request differs')
    expected_storage=[{'file':s['file'],'storage':'locked_package' if s['file'].startswith('.blood/pkgs/')else 'checkout'}for s in req['files']]
    need(envelope['source_storage']==expected_storage,'actual source storage classification differs')
    q=envelope['report'];need(set(q)==b.REPORT_FIELDS|{'link_products'} and q['schema']==1 and q['compiler_sha']==b.COMPILER and q['proof_scope']=='closed_instance_query' and q['target']==prior['target']==req['target'] and req['entry']==prior['entry']=={'caller':q['entry'],'id_hi':q['entry_hi'],'id_lo':q['entry_lo']} and b.eq(q['source_files'],req['files']),'actual full index original entry/target/source schema differs')
    links=q['link_products'];flags=envelope['requested_link_rows'];need(type(links)is list and type(flags)is list and len(links)==len(flags)==len(prior['links'])and links,'actual index full Link row count differs')
    defs=b.source_defs(q)
    need(all(d['file']in files for d in defs.values()),'actual selected source membership outside requested files')
    positions={};first_parent={};old_overlap=[];changed_flags=0
    for i,(l,f,old)in enumerate(zip(links,flags,prior['links'])):
        keys(f,{'row_index','requested_product'},'product capture flag');keys(l,origin.LINK_FIELDS,'actual Link row');k=identity(l)
        need(k not in positions and l['row_index']==old['row_index']==f['row_index']==i,'actual Link order or unique key differs');positions[k]=i
        need(b.eq(normalized_link(l,new_root,source_map),normalized_link(old,old_root,source_map)),'actual whole Link inventory differs beyond exact source-run prefix and selection flag at row '+str(i))
        need(type(l['selected_source_def'])is bool and l['selected_source_def']==(k[:2]in defs)and type(f['requested_product'])is bool and f['requested_product']==(k in wanted),'actual source/request product selection differs')
        changed_flags+=int(l['selected_source_def']!=old['selected_source_def'])
        need(l['calls_status']=='ready'and b.hash64(l['calls_sha256']) and canon_call_rows(l['calls'])==l['calls_sha256'],'actual full UnitCall Pack SHA differs')
        if k in wanted:
            d=wanted[k]
            need(l['selected_source_def']is True and all(l[z]==d[z]for z in ('unit_id','link_unit_kind','link_unit_hash')) and l['source_origin']=='local' and site_norm(l['source_file'],'local',new_root,source_map) in (('verified_source',d['file']),('literal_site',d['file'])) and defs[k[:2]]['file']==d['file'],'requested actual exact Link source identity differs')
    need(set(wanted)<=set(positions),'requested product absent from full actual Link')
    for i,l in enumerate(links):
        for x in l['calls']:
            k=identity(x)
            if k not in positions:continue
            at=positions[k];need(x['unit_id']==links[at]['unit_id'],'actual linked child Calls memo differs')
            if k[2]is not None and at not in first_parent:first_parent[at]=i
    expected_parents=collections.defaultdict(list)
    for k,at in positions.items():
        if k[2]is not None:
            need(at in first_parent,'actual specialized Link product has no parent Calls')
            expected_parents[first_parent[at]].append(at)
    obs={identity(x):x for x in q['instances']};need(len(obs)==len(q['instances'])and set(obs)==set(wanted),'actual exact captured observation key set differs')
    captured={}
    for k,x in obs.items():
        l=links[positions[k]];d=wanted[k]
        need(all(x[z]==d[z]for z in REQUEST_ROW_FIELDS) and defs[k[:2]]['caller']==x['caller'] and x['file']in files and b.hash64(x['checked_unit_sha256']),'actual selected observation identity/source differs')
        proof=prior['proofs'].get(product(x));canon=b.cj(x)
        if proof is not None:
            need(canon==proof['canonical_row_sha256'],'actual previously captured exact proof payload changed '+x['caller'])
            old_overlap.append({'product':list(product(x)),'caller':x['caller'],'independent_prior_accepted':proof['accepted'],'canonical_instance_sha256':canon})
        suffix=raw_suffix(x,gate)
        captured[positions[k]]={'product':list(product(x)),'caller':x['caller'],'status':x['status'],'reason':x['reason'],'checked_unit_sha256':x['checked_unit_sha256'],'canonical_instance_sha256':canon,'prior_exact_independently_accepted':proof is not None and proof['accepted'],'suffix':suffix}
    # Keep metadata only; caller deletes the large exact proof payload envelope.
    return links,positions,first_parent,dict(expected_parents),captured,{'all_old_ordered_full_link_rows_exact':len(links),'only_source_run_prefix_and_selection_flag_normalized':True,'selected_source_flags_changed':changed_flags,'actual_prior_proof_overlap':old_overlap,'actual_requested_products':len(wanted),'independent_known_overlap':sum(r['prior_exact_independently_accepted']for r in captured.values()),'new_product_semantic_proof_not_promoted':True}
def meta_gate(meta,req,req_sha,wanted,links,gate):
    keys(meta,META_FIELDS,'actual index meta')
    need(meta['kind']=='meta' and type(meta['schema'])is int and meta['schema']==1 and meta['workspace_sha256']==req['workspace_sha256'] and meta['request_sha256']==req_sha and meta['target']==req['target']and meta['entry']==req['entry'],'actual index meta original source/entry/target differs')
    root=w.one(hexraw(meta['root_product_hex'],1024,'root Product'),'product')
    entry=(req['entry']['id_hi'],req['entry']['id_lo'])
    need(root==((0,entry),7,None),'index actual root is not the exact original Member/Link Product')
    captures=w.parse_captures(hexraw(meta['capture_products_hex'],128*1024,'capture vector'))
    need(captures==[(k,wanted[k]['unit_id'])for k in sorted(wanted,key=w.key_order)],'actual exact capture Product vector differs')
    params=meta['semantic_parameters'];need(type(params)is list and len(params)>0,'actual semantic environment digest table absent')
    seen=set();last='';closekey=(3,gate.v.derive('b2.query.target.v2',b'target').hex(),6,None)
    for p in params:
        keys(p,{'key_hex','value_sha256','bytes'},'semantic environment digest')
        raw=hexraw(p['key_hex'],1024,'semantic parameter key')
        k=w.one(raw,'input_key');need(w.input_key_pack(k)==raw and p['key_hex']>last and k not in seen and b.hash64(p['value_sha256'])and b.uint(p['bytes'],MAX_PARENT+1),'actual environment key/digest order malformed')
        last=p['key_hex'];seen.add(k)
    need(closekey in seen,'actual CloseTarget semantic environment key missing')
    raw=hexraw(meta['link_inputs_hex'],MAX_LINK,'LinkInputs',digest=meta['link_inputs_sha256'],size=meta['link_inputs_bytes']);decoded=w.FocusWire(raw).link_inputs()
    need(decoded['entry']==entry and decoded['target']==req['target']and len(decoded['units'])==len(links),'actual raw LinkInputs root/target/DevRow coverage differs')
    for i,(d,l)in enumerate(zip(decoded['units'],links)):
        need(d['key']==identity(l) and d['memo']==l['unit_id'] and d['link_id']==(l['link_unit_kind'],l['link_unit_hash']) and d['name']==(l['source_pkg'],l['source_ns'],l['source_label'])and d['owner']==l['owner'],'actual packed full LinkInputs DevRow JSON projection mismatch at row '+str(i))
    rawsize=len(raw);h=meta['link_inputs_sha256'];dev=decoded.pop('units')
    graph={k:v for k,v in decoded.items()if k not in ('entry','target')};del raw
    return dev,{'actual_link_inputs_sha256':h,'actual_link_inputs_bytes':rawsize,'actual_decoded_root_product':root,'actual_raw_capture_vector_rows':len(captures),'actual_semantic_parameter_digest_rows':len(params),'semantic_parameter_values_not_exported_or_independently_decoded':True,'exact_link_graph_structure':graph}
def product_gate(p,i,d,l,requested,parent,captured):
    keys(p,PRODUCT_FIELDS,'actual index product')
    need(p['kind']=='product' and type(p['row_index'])is int and p['row_index']==i and type(p['captured'])is bool and p['captured']==requested and p['parent_row_index']==parent,'actual product row order/capture/parent differs')
    raw=hexraw(p['dev_row_hex'],65536,'DevRow');z=w.one(raw,'dev_row')
    need(z['packed_sha256']==d['packed_sha256'] and all(z[k]==d[k]for k in d if k!='packed_span'),'actual index product raw DevRow differs from LinkInputs')
    need(all(b.hash64(p[k])for k in HASH_FIELDS)and b.uint(p['base_checked_bytes']) and p['base_checked_bytes']>0 and p['calls_sha256']==l['calls_sha256'],'actual product facet digests/size differs')
    if not requested:
        # Exact pinned producer capture_key, layer/special route gates are
        # all false when not selected. Nine trailing Option tags are None.
        need(p['checked_suffix_sha256']==sha(b'\0'*9),'uncaptured product retained exporter proof suffix')
    else:
        need(captured['checked_unit_sha256']==p['checked_unit_sha256'],'actual selected CheckedUnit digest differs')
        x=captured['suffix']
        if x is not None:
            need(x['base_checked_bytes']==p['base_checked_bytes']and x['checked_suffix_sha256']==p['checked_suffix_sha256'],'actual selected raw suffix/base byte boundary differs')
    # Keep the exact compact index metadata, not any raw CheckedUnit/Body.
    return p
def parent_gate(p,i,expected,dev,links,products,gate):
    keys(p,PARENT_FIELDS,'actual parent record')
    need(p['kind']=='parent' and type(p['row_index'])is int and p['row_index']==i and p['dev_row_hex']==products[i]['dev_row_hex'],'actual parent DevRow identity mismatch')
    callraw=hexraw(p['calls_hex'],MAX_PARENT,'parent Calls',digest=p['calls_sha256'],size=p['calls_bytes'])
    calls=w.parse_calls(callraw)
    need(p['calls_sha256']==products[i]['calls_sha256']==links[i]['calls_sha256']and b.eq(calls,links[i]['calls']),'actual raw parent Calls not same full inventory')
    raw=hexraw(p['parameters_hex'],MAX_PARENT,'parent Parameters',digest=p['parameters_sha256'],size=p['parameters_bytes'])
    entries,rows=w.FocusWire(raw).parameters()
    need(type(p['children'])is list and [z['child_row_index']for z in p['children']]==expected,'actual complete ordered child witness set differs')
    results=[]
    for x in p['children']:
        keys(x,CHILD_FIELDS,'specialized child request witness');at=x['child_row_index']
        need(type(at)is int and 0<=at<len(dev)and products[at]['parent_row_index']==i,'child product parent row differs')
        key,why=w.request_for_child(dev[i],dev[at],calls,entries,gate.v)
        keyraw=hexraw(x['input_key_hex'],1024,'child InputKey')
        need(w.one(keyraw,'input_key')==key and w.input_key_pack(key)==keyraw and x['request_sha256']==why['request_sha256']and x['request_bytes']==why['raw_request_bytes'],'actual child request key/digest/size differs')
        results.append({'child_row_index':at,'parent_row_index':i,'input_key_hex':x['input_key_hex'],'request_sha256':x['request_sha256'],'request_bytes':x['request_bytes'],'request_kind':why['kind'],'full_raw_InstRequest_decoded':why['raw_request_complete_decoded'],'canonical_id':why['canonical_key']['canonical_id'],'actual_request_memo_verified':True,'callback_payload_digest_only':why.get('opaque_callback_payload_sha256')})
    return len(raw)+len(callraw),len(rows),results
def stream_index(path,pin,req,req_sha,files,wanted,prior,old_root,new_root,source_map,gate,*,floor=None):
    with Stream(path,pin,floor)as stream:
        rr=stream.row(MAX_REPORT_LINE);keys(rr,{'kind','report'},'report line');need(rr['kind']=='report','raw index missing first report envelope')
        links,positions,first_parent,expected,captured,comparison=report_gate(rr['report'],req,req_sha,files,wanted,prior,old_root,new_root,source_map,gate)
        del rr;gc.collect()
        meta=stream.row(2*MAX_LINK+2*1024**2);dev,meta_receipt=meta_gate(meta,req,req_sha,wanted,links,gate)
        # Retain no full raw LinkInputs hex once decoded.
        del meta;gc.collect()
        products=[]
        for i,d in enumerate(dev):
            p=stream.row(256*1024);products.append(product_gate(p,i,d,links[i],i in captured,first_parent.get(i),captured.get(i)))
        total=0;entries=0;requests=[];counts=collections.Counter()
        for i in sorted(expected):
            p=stream.row(4*MAX_PARENT+4*1024**2)
            n,c,res=parent_gate(p,i,expected[i],dev,links,products,gate)
            total+=n;entries+=c;need(total<=MAX_TOTAL_PARENT,'actual parent Pack bytes exceed declared bounded index')
            for z in res:counts[z['request_kind']]+=1;requests.append(z)
            del p
        footer=stream.row(4096);keys(footer,FOOTER_FIELDS,'actual complete index footer')
        need(footer['kind']=='footer'and footer['index_complete']is True and footer['products']==len(dev) and footer['specialized']==len(requests)==len(first_parent)and footer['parent_rows']==len(expected)and footer['parameter_bytes']==total,'actual complete footer/counts differ')
        raw_bytes=stream.finish()
    out={'raw_stream_bytes':raw_bytes,'products':len(dev),'specialized':len(requests),'parent_rows':len(expected),'parent_pack_bytes':total,'decoded_parent_parameter_entries':entries,'actual_child_request_kinds':dict(counts),'all_actual_link_rows_verified':True,'all_calls_pack_sha_recomputed':True,'all_parent_parameters_pack_verified':True,'all_child_request_memos_verified':True,'actual_full_link_inputs_bound':True,
         'raw_complete_source_index_transport_checked':True,'selected_actual_producer_status_counts':dict(collections.Counter(x['status']for x in captured.values())),'selected_exact_suffix_reconstructed':sum(x['suffix']is not None for x in captured.values()),'all_base_checked_body_and_projection_digests_independently_reconstructed':False,'all_unselected_empty_exporter_suffix_observations_match':True,
         'actual_prior_link_and_overlap':comparison,'raw_meta_and_graph':meta_receipt,
         'selected_actual_observations':[{'row_index':i,**x,'index_product':products[i]}for i,x in sorted(captured.items())],
         'specialized_child_request_receipts':sorted(requests,key=lambda r:r['child_row_index']),
         'whole_application_semantic_or_rust_proof_accepted':False,'actual_host_executed_by_data_gate':False}
    return out
