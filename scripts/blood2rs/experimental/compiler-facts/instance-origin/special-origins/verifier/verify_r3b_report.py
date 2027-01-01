#!/usr/bin/env python3
"""Independent strict R3b proof-only gate.

Explicit source/build/run/prior receipts; no compiler, provider or target
execution. Preserve old accepted proofs and compare full actual Link
inventory rather than counting only newly projected status strings.
"""
from __future__ import annotations
import argparse,collections,re,sys
from pathlib import Path
import baseline_core as b
import origin_gate as v
import actual_receipts as actual
import verify_expanded as expanded
import source_review as source
import special_proofs as special
import proof_pack as pack
import graph_projection as graph
import r3b_wire as wire
need=b.need
SPECIAL={'checked_layer_op':'layer_proof','checked_derived_op':'derived_proof','checked_lifted':'lifted_proof'}
OLD={'checked_instance','checked_plain','unavailable'}
NORMAL_FIELDS={'version','schema','schema_revision','compiler_sha','source_file','source_sha256','expressions','conditions','declarations','references','checked_bodies','value_checked_bodies','access_body_kinds','calls','bodies','contracts','fallible_terms','closure_graphs','closure_makes','spliced_call_sites','open_template_proofs','evidence_graphs','provide_checks','place_graphs'}
SURFACE_FIELDS={'version','file','source_sha256','source_bytes','declarations','expressions','types','patterns','namespace_spans','stage_declarations','stage_calls','members'}
def known_reasons(root):
    texts=[b.pinned(root/k,source.CHANGED[k]).decode() for k in (source.STAGE,source.REPORT)]
    return set(re.findall(r'"((?:layer|special|impl|derived|lifted)_[a-z_]+)"','\n'.join(texts)))

def read_normal(path,digest,srcmap):
    raw=b.pinned(path,digest);contracts={};seen=set();p=None
    for line in raw.splitlines(keepends=True):
        need(line.endswith(b'\n'),'truncated actual normal batch')
        row=b.decode(line)
        need(set(row)=={'kind','report'} and row['kind'] in ('facts','syntax'),'actual normal report stream shape differs')
        q=row['report']
        if row['kind']=='facts':
            f=q['source_file'];need(p is None and f not in seen and set(q)==NORMAL_FIELDS and q['schema']==2 and q['compiler_sha']==b.COMPILER,'actual normal facts/schema differs')
            need(f in srcmap and q['source_sha256']==b.sha(srcmap[f]),'actual normal source mismatch')
            for c in q['contracts']:
                k=(c['id_hi'],c['id_lo'])
                need(k not in contracts and c['file']==f and b.hash64(c['sig_hash']) and b.hash64(c['def_hash']) and b.uint(c['start']) and b.uint(c['end']) and c['start']<c['end']<=len(srcmap[f]),'actual ordinary Contract row identity differs')
                contracts[k]=c
            p=f;seen.add(f)
        else:
            need(q['file']==p and q['source_sha256']==b.sha(srcmap[p]) and q['source_bytes']==len(srcmap[p]) and q['version']==1,'actual normal facts/syntax pair identity differs')
            p=None
    need(p is None and bool(seen),'actual normal batch not complete')
    return contracts,{'normal_raw_sha256':digest,'actual_normal_files':sorted(seen),'actual_contract_rows':len(contracts)}

def read_surfaces(spec,srcmap):
    out={};pins={}
    for f,path,sha in spec:
        need(f in srcmap and f not in out,'unexpected/duplicate exact Surface path')
        q=b.decode(b.pinned(Path(path),sha))
        need(set(q)==SURFACE_FIELDS and q['version']==1 and q['file']==f and q['source_sha256']==b.sha(srcmap[f]) and q['source_bytes']==len(srcmap[f]),'actual V26 syntax source identity differs')
        for name in ('declarations','expressions','types','patterns','members'):
            vals=q[name];need(type(vals) is list and all(type(r['id']) is int and r['id']==i and b.uint(r['start']) and b.uint(r['end']) and r['start']<=r['end']<=len(srcmap[f]) for i,r in enumerate(vals)),'non-dense raw V26 source table '+name)
        out[f]=q;pins[f]=sha
    # Every new special proof must have its exact parser source, never infer.
    return out,pins

def prior_receipt(old,prior,old_sha):
    actual_sha=prior.get('actual_raw_sha256',prior.get('actual',{}).get('stdout_sha256'))
    if prior.get('actual_stdout_sha256') is not None:actual_sha=prior['actual_stdout_sha256']
    need(actual_sha==old_sha and prior['host_executed'] is False and prior['native_linked'] is False,'prior independent actual R1 receipt not attached to exact old raw')
    data=prior['data_gate'];rows={b.product(x):x for x in data['rows']}
    need(len(rows)==len(old['instances'])==len(data['rows']) and set(rows)=={b.product(r) for r in old['instances']},'prior independent actual R1 receipt rows incomplete')
    for r in old['instances']:
        z=rows[b.product(r)]
        need(z['caller']==r['caller'] and z['file']==r['file'] and z['producer_status']==r['status'] and z['reason']==r['reason'],'prior independent proof status does not match actual baseline')
    need(sum(r['independent_instance_proof'] is not None for r in rows.values())==data['checked_instance_independent_count'] and sum(r['independent_plain_proof'] is not None for r in rows.values())==data['checked_plain_independent_count'],'prior independent proof tally differs')
    return rows

def row_prefix(before,after,gate,why):
    need(set(before)==b.ROW_FIELDS|v.ORIGIN_EXTRA and set(after)==set(before)|source.R3B_EXTRA,'actual R1/R3b row schema differs')
    # Old observation payload, reason and status remain invariant except
    # new special status projection and extended packed CheckedUnit boundary.
    mutable={'checked_unit_sha256','checked_unit_appended_bytes','checked_unit_appended_sha256','status','reason'}
    need(all(b.eq(before[k],after[k]) for k in set(before)-mutable),'old exact R1 observation/proof payload differs '+before['caller'])
    need(b.hash64(after['checked_unit_sha256']) and after['r1_checked_unit_sha256']==before['checked_unit_sha256'] and after['r1_checked_unit_bytes']==before['rev3_checked_unit_bytes']+before['checked_unit_appended_bytes'] and b.uint(after['r1_checked_unit_appended_bytes']) and after['r1_checked_unit_appended_bytes']>=6 and b.hash64(after['r1_checked_unit_appended_sha256']),'actual old R1 CheckedUnit prefix boundary differs')
    need(after['checked_unit_appended_bytes']==before['checked_unit_appended_bytes']+after['r1_checked_unit_appended_bytes'] and b.hash64(after['checked_unit_appended_sha256']),'actual accumulated Rev3 suffix boundary differs')
    old_suffix=pack.old_r1_suffix(before,gate)
    kinds=[k for k in ('layer_proof','derived_proof','lifted_proof') if after[k] is not None]
    status=after['status'];prev=before['status']
    need(status in OLD|set(SPECIAL),'unrecognized new proof status')
    l,s=after['layer_reason'],after['special_reason']
    need(l is None or l in why or l=='checked_layer_op','unrecognized exact layer gate reason')
    need(s is None or s in why or s in ('checked_derived_op','checked_lifted'),'unrecognized exact special gate reason')
    need(l is None or s is None,'observation projected two simultaneous special captures')
    if prev!='unavailable':
        need(status==prev and after['reason']==before['reason'] and not kinds and l is None and s is None,'old ordinary proof changed or duplicated as special')
    elif status in SPECIAL:
        need(kinds==[SPECIAL[status]] and before['proof'] is None and before['plain_proof'] is None and after['reason']==status,'special proof type/status/availability differs')
        need(before['reason']==('capture_lifted' if status=='checked_lifted' else 'capture_op'),'special class does not match observed actual prior capture reason')
    else:
        need(status=='unavailable' and after['reason']==before['reason'] and not kinds,'unavailable status silently relabeled')
        if l is not None or s is not None:need(before['reason'] in ('capture_op','capture_lifted'),'new special capture inconsistent with prior producer')
    # Check old and new serialized suffix bytes by reconstruction, not a
    # substring search or reported hash equality alone. If a special raw
    # capture fails report projection, the proof bytes are not available; the
    # old-prefix correlation remains separate and never promotes eligibility.
    suffix_error=None;new_suffix=None
    try:
        new_suffix=pack.new_suffix(after,gate)
        if new_suffix is not None:
            need(b.sha(old_suffix+new_suffix)==after['checked_unit_appended_sha256'],'actual combined R1/R3b packed suffix digest differs')
    except (ValueError,TypeError,KeyError,IndexError,AssertionError) as e:
        suffix_error=str(e)
        if status not in SPECIAL:raise
    return {'actual_old_checked_unit_prefix_sha256':before['checked_unit_sha256'],'old_r1_appended_suffix_exact_reconstructed':True,'actual_extended_suffix_bytes':after['r1_checked_unit_appended_bytes'],'new_r3b_suffix_exact_reconstructed':new_suffix is not None and suffix_error is None,'new_r3b_suffix_refusal':suffix_error,'old_prefix_preserved':True}

def special_schema(p,status,schemas):
    schema={'checked_layer_op':'InstanceLayerProofRow','checked_derived_op':'InstanceDerivedProofRow','checked_lifted':'InstanceLiftedProofRow'}[status]
    def shape(x,name):need(type(x) is dict and set(x)=={k for k,t in schemas[name]},'exact source-pinned special schema differs '+name)
    shape(p,schema)
    g=p
    if status!='checked_layer_op':
        g=p['graph'];shape(g,'InstanceSpecialGraph')
    shape(g['effects'],'InstanceEffectSummary')
    if status=='checked_layer_op' and p['literal_return'] is not None:shape(p['literal_return'],'InstanceLayerLiteralReturn')
def compare(old,new,old_root,new_root,gate,prior,oldsha,contracts,surfaces,why,schemas):
    need(type(old) is dict and type(new) is dict and set(old)==set(new)==b.REPORT_FIELDS|{'link_products'},'actual report schema drift')
    need(type(new['schema']) is int and new['schema']==1 and new['compiler_sha']==b.COMPILER and new['proof_scope']=='closed_instance_query','actual new closed-instance schema mismatch')
    for k in b.REPORT_FIELDS-{'instances'}:need(b.eq(old[k],new[k]),'old exact report/selected metadata differs '+k)
    osrc=b.selected_sources(old,old_root);src=b.selected_sources(new,new_root)
    need(osrc==src,'old/new selected exact original source bytes differ')
    prior_rows=prior_receipt(old,prior,oldsha)
    inv,links=gate.inventory(new,new_root)
    same=expanded.whole_inventory(old,new,old_root,new_root,{f:b.sha(z) for f,z in src.items()})
    need(same['selected_flags_changed']==0,'actual selected Link inventory changed')
    defs=b.source_defs(new)
    olds={b.product(x):x for x in old['instances']};rows={b.product(x):x for x in new['instances']}
    need(len(olds)==len(old['instances'])==len(rows)==len(new['instances']) and list(olds)==list(rows),'actual old/new ordered selected identities differ')
    evidence=[];counts=collections.Counter();ordinary=collections.Counter();producer=collections.Counter();refused=[]
    for key,cur in rows.items():
        before=olds[key];was=prior_rows[key];file=cur['file'];need(b.check_identity(cur,defs,src)==key,'actual selected identity differs')
        prefix=row_prefix(before,cur,gate,why);producer[cur['status']]+=1
        r={'id_hi':cur['id_hi'],'id_lo':cur['id_lo'],'unit_id':cur['unit_id'],'specialization':cur['specialization'],'caller':cur['caller'],'file':file,'old_r1_status':before['status'],'old_r1_reason':before['reason'],'producer_status':cur['status'],'producer_reason':cur['reason'],'actual_layer_reason':cur['layer_reason'],'actual_special_reason':cur['special_reason'],'pack_boundary':prefix,'old_independent_proof_preserved':False,'independent_special_proof':None,'independent_special_refusal':None}
        if before['status'] in ('checked_instance','checked_plain'):
            typ=before['status'].replace('checked_','')
            oldproof=was['independent_'+typ+'_proof']
            if oldproof is not None:
                need(prefix['new_r3b_suffix_exact_reconstructed'],'old ordinary packed extension not empty')
                p=before['proof'] or before['plain_proof']
                # Old proof already independently accepted and exact payload
                # unchanged; additionally replay raw CFG and Facts projection.
                cfg,g=graph.verify_projection(p,before,src[file],gate,phase=p['place_graph']['phase'],body=p['place_graph']['body'],generated=False,authored_span=(p['source_start'],p['source_end']))
                ordinary[before['status']]+=1;r['old_independent_proof_preserved']=True;r['old_actual_packed_graph_revalidated']={'cfg_sha256':g['cfg_sha256'],'facts_sha256':g['facts_exact_field_receipt']['facts_sha256'],'all_raw_ops_places_uses_transfers_bound':True}
            else:r['old_prior_refusal_preserved']=was['independent_'+typ+'_refusal']
        elif cur['status'] in SPECIAL:
            try:
                need(prefix['new_r3b_suffix_exact_reconstructed'],'exact special Pack boundary refused: '+str(prefix['new_r3b_suffix_refusal']))
                need(file in surfaces,'exact independent actual Surface file unavailable')
                k=cur['status'];p=cur[SPECIAL[k]];special_schema(p,k,schemas)
                if k=='checked_layer_op':res=special.layer(cur,p,src[file],gate,links[key],contracts,surfaces)
                elif k=='checked_derived_op':res=special.derived(cur,p,src[file],gate,links[key],contracts,surfaces)
                else:res=special.lifted(cur,p,src[file],gate,links[key],rows,links,surfaces)
                r['independent_special_proof']=res;counts[k]+=1
            except (ValueError,TypeError,KeyError,IndexError,AssertionError) as e:
                r['independent_special_refusal']=str(e);refused.append({'caller':cur['caller'],'id_hi':cur['id_hi'],'id_lo':cur['id_lo'],'specialization':cur['specialization'],'status':cur['status'],'reason':str(e)})
        evidence.append(r)
    need(ordinary['checked_instance']==prior['data_gate']['checked_instance_independent_count'] and ordinary['checked_plain']==prior['data_gate']['checked_plain_independent_count'],'prior independent proof count regressed')
    return {'actual_old_selected_rows':len(olds),'actual_new_selected_rows':len(rows),'all_old_ordered_source_link_identities_exact':True,'old_ordinary_proof_payloads_exact':True,'actual_old_prefix_boundaries_exact':sum(r['pack_boundary']['old_prefix_preserved'] for r in evidence),'actual_old_r1_suffixes_exact_reconstructed':sum(r['pack_boundary']['old_r1_appended_suffix_exact_reconstructed'] for r in evidence),'actual_new_r3b_suffixes_exact_reconstructed':sum(r['pack_boundary']['new_r3b_suffix_exact_reconstructed'] for r in evidence),'actual_producer_status_counts':dict(producer),'prior_independent_ordinary_proof_counts':dict(ordinary),'new_independently_checked_special_counts':dict(counts),'new_independent_proof_refusals':refused,'independent_total_count':sum(ordinary.values())+sum(counts.values()),'inventory':inv,'full_inventory_parity':same,'rows':evidence,'semantic_consumer_or_app_readiness_claimed':False,'no_unused_rows_claimed':True,'no_host_execution':True}

def fixture_actual(a,prior):
    d=a.run_dir;old=a.prior_run_dir;need(d.resolve(strict=True)==d and d.is_dir() and old.resolve(strict=True)==old and old.is_dir(),'noncanonical actual fixture run')
    # Exact prior actual command/environment/path configuration, not a
    # freshly generated approximation. Compare all execution-affecting knobs.
    oc=b.decode(b.pinned(old/'command.json',a.prior_command_sha));cmd=b.decode(b.pinned(d/'command.json',a.command_sha))
    if a.scope=='provider':
        root=d/'workspace';oroot=old/'workspace';rr=b.decode(b.pinned(d/'receipt.json',a.result_sha));raw_path=d/'raw.jsonl'
        expected=list(oc['argv']);expected[3]=str(a.elf);expected[4]=str(root);expected[5]=str(d/'db')
        env={k:z.replace(str(old)+'/',str(d)+'/') for k,z in oc['env'].items()}
        need(cmd['argv']==expected and cmd['env']==env and cmd['reader_sha256']==a.elf_sha and cmd['sources']==oc['sources'] and all(cmd[k]==oc[k] for k in ('stop_mem','stop_disk','wall_limit_s')) and cmd['start_mem_floor_bytes']>=oc['start_mem_floor_bytes'],'actual tiny provider execution scope/env/source controls differ')
        need(type(cmd['start_mem']) is int and cmd['start_mem']>=cmd['start_mem_floor_bytes'] and type(cmd['start_disk']) is int and cmd['start_disk']>=cmd['stop_disk'],'actual tiny resource preflight absent')
        need(actual.files(root)==cmd['sources'] and actual.files(oroot)==oc['sources'],'actual tiny fixture post source bytes drift')
        need(rr['exit']==0 and rr['guard'] is None and rr['source_unchanged'] is True and rr['raw_sha256']==a.raw_sha and rr['raw_bytes']==raw_path.stat().st_size and rr['run_kind']=='actual compiler static --instances, no application execution','actual tiny provider run not clean/static')
        need(rr['stderr_sha256']==b.sha_file(d/'stderr.log'),'actual tiny stderr differs')
        need(prior['actual_command_sha256']==a.prior_command_sha and prior['actual_receipt_sha256']==a.prior_result_sha,'prior actual tiny command/receipt binding differs')
        old_result=b.decode(b.pinned(old/'receipt.json',a.prior_result_sha));need(old_result['exit']==0 and old_result['guard'] is None and old_result['raw_sha256']==a.prior_report_sha,'prior actual tiny clean raw absent')
        return root,b.decode(b.pinned(raw_path,a.raw_sha)),{'stdout_sha256':a.raw_sha,'command_sha256':a.command_sha,'result_sha256':a.result_sha,'actual_clean_static_compiler_exit':True,'actual_static_wall_seconds':rr['wall_s'],'fixture_scope':'provider-only','start_memory_floor_before_bytes':oc['start_mem_floor_bytes'],'start_memory_floor_after_bytes':cmd['start_mem_floor_bytes'],'measurement_preflight_nonweakened':True,'speed_comparison_claimed':False,'source_files_exact':True,'compiler_invoked_by_gate':False}
    need(a.scope=='legacy','not tiny fixture scope')
    # Legacy exact actual runner receipt; different serialized compiler/source
    # pin only, same fixture and fresh external cache plus AS/J1 controls.
    root=d/'root';oroot=old/'root';rr=b.decode(b.pinned(d/'result.json',a.result_sha));raw_path=d/'stdout.json'
    oip=b.decode(b.pinned(old/'input.json',prior['actual']['input_sha256']));ip=b.decode(b.pinned(d/'input.json',a.input_sha))
    mutable={'compiler_manifest','compiler_manifest_sha256','compiler_source','exporter','exporter_sha256','patch','patch_sha256','private_root'}
    need(set(ip)==set(oip) and all(b.eq(ip[k],oip[k]) for k in set(ip)-mutable),'actual legacy tiny input changed')
    need(ip['compiler_manifest']==str(a.manifest) and ip['compiler_manifest_sha256']==a.manifest_sha and ip['compiler_source']==str(a.compiler_source) and ip['exporter']==str(a.elf) and ip['exporter_sha256']==a.elf_sha and ip['patch']==str(a.patch) and ip['patch_sha256']==a.patch_sha and ip['private_root']==str(root),'actual legacy producer incorrect')
    expected=dict(oc);expected['argv']=[x.replace(str(old)+'/',str(d)+'/') for x in oc['argv']];expected['argv'][3]=str(a.elf);expected['cwd']=str(root);expected['env']={k:z.replace(str(old)+'/',str(d)+'/') for k,z in oc['env'].items()}
    need(b.eq(cmd,expected),'actual legacy argv/env/cap differs')
    need(prior['actual']['command_sha256']==a.prior_command_sha and prior['actual']['result_sha256']==a.prior_result_sha,'prior actual command/result binding differs')
    old_result=b.decode(b.pinned(old/'result.json',a.prior_result_sha));need(old_result['exit_code']==0 and old_result['guard'] is None and old_result['stdout_sha256']==a.prior_report_sha,'prior actual tiny raw absent')
    need(actual.files(root)==ip['source_files'] and actual.files(oroot)==oip['source_files'] and b.workspace_digest(root)==ip['workspace_sha256'],'actual legacy source tree changed')
    need(rr['exit_code']==0 and rr['guard'] is None and rr['source_and_producer_unchanged'] is True and rr['compiler_invoked'] is True and rr['host_executed'] is rr['native_linked'] is False and rr['stdout_sha256']==a.raw_sha and rr['stderr_sha256']==b.sha_file(d/'stderr.log'),'actual legacy run not clean/static')
    return root,b.decode(b.pinned(raw_path,a.raw_sha)),{'stdout_sha256':a.raw_sha,'input_sha256':a.input_sha,'command_sha256':a.command_sha,'result_sha256':a.result_sha,'actual_clean_static_compiler_exit':True,'actual_static_wall_seconds':rr['elapsed_seconds_observed'],'fixture_scope':'legacy','source_files_exact':True,'compiler_invoked_by_gate':False}

def verify_expanded_ancestry(a,prior,old):
    if a.scope!='expanded':return None
    need(a.prior_expanded_original is not None and a.prior_expanded_original_sha is not None and prior['schema']=='origin-proof-expanded-capture-independent-actual-v1','expanded prior original receipt required')
    original=b.decode(b.pinned(a.prior_expanded_original,a.prior_expanded_original_sha));re=prior['revalidation']
    need(original['schema']==prior['schema'] and original['actual']['stdout_sha256']==prior['actual']['stdout_sha256']==a.prior_report_sha and re['schema']=='plain-materialized-variant-drop-only-revalidation-v1' and re['prior_expanded_independent_gate_sha256']==a.prior_expanded_original_sha and re['prior_refusal_preserved'] is True and re['old_closed_gate_unchanged'] is True and re['new_packed_cfg_and_full_facts_verified'] is True and re['parent_inferred'] is False and re['compiler_invoked'] is False,'expanded exact variant revalidation ancestry differs')
    for k in set(original)-{'data_gate','comparison','resource_before','resource_after'}:need(b.eq(original[k],prior[k]),'expanded preserved prior receipt changed '+k)
    z=original['data_gate'];w=prior['data_gate'];prior_rows={b.product(r):r for r in z['rows']};rows={b.product(r):r for r in w['rows']}
    recovered={ (x['id_hi'],x['id_lo'],x['unit_id']):x for x in re['actual_recovered_rows']}
    need(set(prior_rows)==set(rows) and bool(recovered),'expanded prior revalidation coverage differs')
    for k,x in rows.items():
        y=prior_rows[k]
        if (k[0],k[1],k[3]) in recovered:
            rec=recovered[(k[0],k[1],k[3])]
            need(y['independent_plain_proof'] is None and y['independent_plain_refusal']==rec['prior_refusal']=='unsupported Plain detached projection' and x['independent_plain_refusal'] is None and x['independent_plain_proof'] is not None and x['independent_plain_proof']['graph']['detached_variant_drop_only_receipt']==rec['actual_variant_drop_only_proof'],'expanded actual variant recovery row mismatch')
            need(all(b.eq(x[t],y[t]) for t in set(x)-{'independent_plain_proof','independent_plain_refusal'}),'expanded actual recovered row changed unrelated field')
        else:need(b.eq(x,y),'expanded prior unrelated proof row changed')
    n=len(recovered);need(n+re['unchanged_prior_rows']==len(rows) and z['checked_plain_independent_count']+n==w['checked_plain_independent_count'] and z['checked_instance_independent_count']==w['checked_instance_independent_count'],'expanded actual revalidation independent count differs')
    need(prior['comparison']['planned_products_independently_checked']==original['comparison']['planned_products_independently_checked']+n,'expanded revalidation capture count differs')
    return {'prior_original_receipt_sha256':a.prior_expanded_original_sha,'prior_variant_revalidation_receipt_sha256':a.prior_gate_sha,'actual_original_and_revalidated_rows_exact_except_recovered_proof':True,'actual_variant_recovered_rows':n,'no_old_refusal_erased':True}
def normalize_actual(a,prior):
    if a.scope in ('provider','legacy'):return fixture_actual(a,prior)
    need(a.scope in ('full','expanded'),'unsupported actual scope')
    need(prior['actual']['stdout_sha256']==a.prior_report_sha and prior['actual']['actual_clean_static_compiler_exit'] is True,'prior exact full actual receipt mismatch')
    ip=b.decode(b.pinned(a.prior_run_dir/'input.json',prior['actual']['input_sha256']))
    need(actual.files(a.prior_root)==ip['frozen_source_files'] and b.workspace_digest(a.prior_root)==prior['actual']['workspace_sha256'],'old full source drift')
    return actual.full_actual(a,ip)

def prior_normal_gate(a,prior):
    q=b.decode(b.pinned(a.normal_gate,a.normal_gate_sha));parent=a.normal.parent
    if a.scope=='provider':
        need(a.normal.name=='raw.jsonl' and a.normal_gate==parent/'receipt.json' and q['exit']==0 and q['guard'] is None and q['source_unchanged'] is True and q['raw_sha256']==a.normal_sha and q['raw_bytes']==a.normal.stat().st_size and q['run_kind']=='actual compiler normal --batch, no application execution' and b.sha_file(parent/'stderr.log')==q['stderr_sha256'],'prior provider normal actual gate differs')
        need(a.normal_command_sha is not None,'exact prior provider normal command SHA required')
        c=b.decode(b.pinned(parent/'command.json',a.normal_command_sha))
        need(c['argv'][6]=='--batch' and c['argv'][7:]==['provide.blood'] and c['env']['BLOOD_OFFLINE']=='1' and c['reader_sha256']=='3f7cf2b1a0c8630fd3c5eb25add9007863cd2643d5c2a5524fccb666f4967a86' and actual.files(Path(c['argv'][4]))==c['sources'],'prior provider normal static source/producer differs')
    else:
        need(q['actual_raw_sha256']==a.normal_sha and q['host_executed'] is q['native_linked'] is False,'prior actual independent normal receipt differs')
        if a.scope=='legacy':need(q['source_and_producer_unchanged'] is True and q['no_semantic_readiness_promotion'] is True,'prior legacy fixture normal proof absent')
        else:
            need(q['actual_run_provenance_correlated'] is True and q['actual_full_source_and_locked_cache_verified'] is True and q['semantic_readiness_promoted'] is False,'prior actual normal receipt absent')
            if a.scope=='expanded':
                need(q['schema']=='r1-expanded-normal8-ordinary-actual-v1' and q['actual_projection_sha256']==a.projection_sha and q['prior_expanded_gate_sha256']==prior['revalidation']['prior_expanded_independent_gate_sha256'] and q['actual_data_gate']['old_legacy_parity_claimed'] is False,'prior expanded normal receipt not bound to exact capture/variant revalidation ancestry')
        for f,k in (('command.json','actual_command_sha256'),('result.json','actual_result_sha256'),('input.json','actual_input_sha256'),('stderr.log','actual_stderr_sha256')):need(b.sha_file(parent/f)==q[k],'prior normal actual receipt input drift '+f)
        c=b.decode((parent/'command.json').read_bytes());need('--batch' in c['argv'] and c['env']['BLOOD_OFFLINE']=='1','prior normal command not static batch')
    return {'prior_normal_gate_sha256':a.normal_gate_sha,'prior_normal_actual_output_bound':True,'prior_normal_command_sha256':q.get('actual_command_sha256',a.normal_command_sha)}
def bind_surfaces(a,prior,pins,root):
    if a.scope=='provider':
        need(pins=={'provide.blood':prior['actual_source_syntax_sha256']},'prior actual provider Surface digest differs')
        return {'prior_provider_independent_syntax_pin_exact':True}
    need(a.surface_manifest is not None and a.surface_manifest_sha is not None,'actual independent prior syntax receipt required')
    sm=b.decode(b.pinned(a.surface_manifest,a.surface_manifest_sha))
    if a.scope=='legacy':
        need(sm['actual_syntax_only'] is True if 'actual_syntax_only' in sm else sm['compiler_semantic_query'] is False,'prior legacy syntax-only receipt differs')
        need(sm['exit_code']==0 and sm['guard'] is None and pins=={'mixed.blood':sm['raw_sha256']} and sm['source_sha256']=='08e2b06c7d7360e04e57b8ccdff2a83369f4d6c7eaf21909821ced509b48b7da','prior exact legacy parser receipt differs')
    elif a.scope=='expanded':
        import expanded_syntax
        need(a.syntax_reader is not None and sm['actual_syntax_only'] is True and sm['all_requested_success'] is True and sm['host_executed'] is False and sm['projection_sha256']==a.projection_sha and sm['plan_sha256']==prior['plan_sha256'],'exact prior expanded Surface receipt mismatch')
        _,ev=expanded_syntax.anchors(a.surface_manifest,a.surface_manifest_sha,a.syntax_reader,root,b.decode(b.pinned(a.projection,a.projection_sha)),a.projection_sha,prior['plan_sha256'])
        need(b.eq(ev,prior['actual_source_anchor_crosswalk']) and pins=={f:z['sha256'] for f,z in sm['files'].items()} and {f:(str(path),sha) for f,path,sha in a.surface}=={f:(z['path'],z['sha256']) for f,z in sm['files'].items()},'prior actual expanded Surface anchors differ')
    else:need(pins=={f:z['sha256'] for f,z in sm.items()} and {f:(str(path),sha) for f,path,sha in a.surface}=={f:(z['path'],z['sha256']) for f,z in sm.items()},'prior exact full V26 Surface manifest differs')
    return {'prior_syntax_receipt_manifest_sha256':a.surface_manifest_sha,'prior_actual_syntax_pins_exact':True}
def read_source_map(raw_path,pin,root):
    # Include any *actually selected* normal source not selected by the
    # closed report (legacy mixed fixture also contains only_open.blood).
    out={}
    raw=b.pinned(raw_path,pin)
    for line in raw.splitlines():
        x=b.decode(line)
        if x['kind']=='facts':
            q=x['report'];f=b.u(q['source_file']);need(f not in out,'duplicate normal source')
            out[f]=b.pinned(root/f,q['source_sha256'])
    return out

def main(argv=None):
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--scope',choices=('provider','legacy','full','expanded'),required=True)
    for arg in ('compiler-source','r1-source','r1-manifest','r1-patch','manifest','patch','build-dir','elf','run-dir','prior-run-dir','prior-root','prior-report','prior-gate','validator-dir','old-compiler-source','normal','normal-gate','out'):
        ap.add_argument('--'+arg,required=True,type=Path)
    for arg in ('manifest-sha','patch-sha','elf-sha','build-command-sha','build-trace-sha','build-check-sha','build-hashes-sha','build-tools-sha','command-sha','result-sha','raw-sha','prior-report-sha','prior-gate-sha','normal-sha','normal-gate-sha'):
        ap.add_argument('--'+arg,required=True)
    for arg in ('input-sha','setup-sha','projection-sha','prior-command-sha','prior-result-sha','normal-command-sha','surface-manifest-sha'):ap.add_argument('--'+arg)
    ap.add_argument('--projection',type=Path);ap.add_argument('--surface-manifest',type=Path);ap.add_argument('--syntax-reader',type=Path);ap.add_argument('--prior-expanded-original',type=Path);ap.add_argument('--prior-expanded-original-sha')
    ap.add_argument('--surface',action='append',nargs=3,metavar=('REL_FILE','JSON_PATH','EXPECTED_SHA256'),required=True)
    a=ap.parse_args(argv)
    guard=b.guard(a.out.parent)
    sr=source.review(a);build=actual.verify_build(a)
    old=b.decode(b.pinned(a.prior_report,a.prior_report_sha));prior=b.decode(b.pinned(a.prior_gate,a.prior_gate_sha))
    # Prior report path must be the actual run's pinned raw output.
    old_expected=a.prior_run_dir/('raw.jsonl' if a.scope=='provider' else 'stdout.json' if a.scope=='legacy' else 'cold/stdout.json')
    root_expected=a.prior_run_dir/('workspace' if a.scope=='provider' else 'root' if a.scope=='legacy' else 'cold/root')
    need(a.prior_report==old_expected and a.prior_root==root_expected,'prior actual selected path differs')
    ancestry=verify_expanded_ancestry(a,prior,old);root,new,run=normalize_actual(a,prior)
    srcmap=read_source_map(a.normal,a.normal_sha,a.prior_root)
    selected=b.selected_sources(new,root)
    need(all(selected[f]==srcmap[f] for f in selected),'new selected source not bound to exact prior normal bytes')
    contracts,normal=read_normal(a.normal,a.normal_sha,srcmap);normal.update(prior_normal_gate(a,prior))
    surfaces,surface_pins=read_surfaces(a.surface,selected);surface_receipt=bind_surfaces(a,prior,surface_pins,root)
    gate=v.Gate(a.validator_dir,a.old_compiler_source)
    proof=compare(old,new,a.prior_root,root,gate,prior,a.prior_report_sha,contracts,surfaces,known_reasons(a.compiler_source),sr['projected_special_schemas'])
    need(b.sha_file(a.prior_report)==a.prior_report_sha and b.sha_file(a.prior_gate)==a.prior_gate_sha and b.sha_file(a.normal)==a.normal_sha and b.sha_file(a.elf)==a.elf_sha,'immutable actual input drift during gate')
    receipt={'schema':'r3b-special-origin-independent-actual-v1','scope':a.scope,'prior_actual_r1_report_sha256':a.prior_report_sha,'prior_independent_r1_gate_sha256':a.prior_gate_sha,'source':sr,'build':build,'actual':run,'prior_normal_contract_evidence':normal,'prior_actual_surface_sha256':surface_pins,'prior_actual_surface_receipt':surface_receipt,'prior_expanded_revalidation_ancestry':ancestry,'data_gate':proof,'resource_before':guard,'resource_after':b.guard(a.out.parent),'compiler_executed_by_gate':False,'host_executed':False,'native_linked':False,'complete_application_conversion_claim':False}
    digest=b.write(a.out,receipt);print('independent R3b actual receipt',digest,json_short(proof))
    return 0

def json_short(proof):
    import json
    return json.dumps({k:proof[k] for k in ('actual_producer_status_counts','prior_independent_ordinary_proof_counts','new_independently_checked_special_counts','independent_total_count','new_independent_proof_refusals')},ensure_ascii=False,sort_keys=True)
if __name__=='__main__':
    try:raise SystemExit(main())
    except (ValueError,TypeError,KeyError,IndexError,AssertionError,OSError) as e:
        print('REFUSED:',e,file=sys.stderr);raise SystemExit(2)
