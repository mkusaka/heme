#!/usr/bin/env python3
"""New exact staged source/DefId scope; no old report parity claimed.
The local provider fixture is pure synthetic data, no app/host/FFI executed.
"""
from __future__ import annotations
import argparse,collections,sys,os
from pathlib import Path
import verify_r3b_report as r
from exact_facts_gate import exact_gate_type
b=r.b;need=b.need
FILES=('app/provide.blood','app/provide_tests.blood')
PHASES=('normal','closed','provide-syntax','provide_tests-syntax')
PROVIDER='app.main'
SYNTAX_SHA='bc3541f7aabf433be00bdba9afefcc778f67ce99bd2c376ae1fc4eb58b7e770b'
def new_row_projection(row,gate,why):
    # Internal structural crosswalk only. Never return this as actual R1 raw.
    need(set(row)==b.ROW_FIELDS|r.v.ORIGIN_EXTRA|r.source.R3B_EXTRA,'new R3b observation shape differs')
    s=row['status'];need(s in r.OLD|set(r.SPECIAL),'unknown new actual producer status')
    l,z=row['layer_reason'],row['special_reason'];need(l is None or l in why or l=='checked_layer_op','unknown actual layer reason')
    need(z is None or z in why or z in ('checked_derived_op','checked_lifted'),'unknown actual special reason')
    need(l is None or z is None,'two different special capture reasons')
    kinds=[k for k in r.SPECIAL.values() if row[k] is not None]
    if s in r.SPECIAL:need(kinds==[r.SPECIAL[s]] and row['proof'] is row['plain_proof'] is None and row['reason']==s and row['capture_observation']['reason']==('capture_lifted' if s=='checked_lifted' else 'capture_op'),'actual new special class/capture differs')
    else:need(not kinds and (s=='unavailable' or l is z is None),'unavailable/ordinary mixed special proof')
    old={k:row[k] for k in b.ROW_FIELDS|r.v.ORIGIN_EXTRA}
    # R3b exposes both prior-prefix and accumulated extra bytes. Independently
    # construct all actual published trailing Option fields when available.
    need(b.hash64(row['checked_unit_sha256']) and b.hash64(row['r1_checked_unit_sha256']) and b.hash64(row['rev3_checked_unit_sha256']) and b.uint(row['rev3_checked_unit_bytes']) and b.uint(row['r1_checked_unit_bytes']) and b.uint(row['checked_unit_appended_bytes']) and b.uint(row['r1_checked_unit_appended_bytes']) and row['r1_checked_unit_appended_bytes']>=6 and b.hash64(row['checked_unit_appended_sha256']) and b.hash64(row['r1_checked_unit_appended_sha256']),'new actual prefix/suffix observation absent')
    old['checked_unit_sha256']=row['r1_checked_unit_sha256']
    old_suffix=r.pack.pack_capture(row['capture_observation'],gate.v)+r.pack.opt(row['plain_proof'],lambda p:r.pack.pack_proof(p,row['specialization'],gate))
    old['checked_unit_appended_bytes']=len(old_suffix);old['checked_unit_appended_sha256']=b.sha(old_suffix)
    need(row['r1_checked_unit_bytes']==row['rev3_checked_unit_bytes']+len(old_suffix) and row['checked_unit_appended_bytes']==len(old_suffix)+row['r1_checked_unit_appended_bytes'],'actual new prefix/suffix length mismatch')
    suffix=r.pack.new_suffix(row,gate)
    if suffix is not None:need(b.sha(old_suffix+suffix)==row['checked_unit_appended_sha256'],'actual complete appended suffix digest mismatch')
    if s in r.SPECIAL:
        need(suffix is not None,'actual special Pack projection missing')
        old.update(status='unavailable',reason=row['capture_observation']['reason'])
    return old,{'actual_full_appended_suffix_reconstructed':suffix is not None,'old_R1_runtime_baseline_claimed':False,'prior_prefix_sha_is_compiler_observation_not_prior_byte_equality':True,'r1_checked_unit_prefix_sha256':row['r1_checked_unit_sha256']}
def exact_cone(report,links,selected):
    roots=[k for k,z in selected.items() if (k[0],k[1])==(report['entry_hi'],report['entry_lo']) and z['caller']==report['entry'] and k[2] is None]
    need(len(roots)==1,'exact entry product missing/ambiguous')
    seen=set();todo=list(roots);edges=[]
    while todo:
        k=todo.pop()
        if k in seen:continue
        need(k in links,'actual entry Calls references nonexistent Link product')
        x=links[k];need(x['calls_status']=='ready' and x['calls'] is not None,'actual reachable Calls unavailable')
        seen.add(k)
        for call in x['calls']:
            child=b.product(call);need(child in links and type(call['target_mask']) is int and 0<call['target_mask']<=255,'actual direct-call child absent or invalid mask')
            edges.append({'from':{'id_hi':k[0],'id_lo':k[1],'specialization':k[2],'unit_id':k[3]},'to':call})
            if child not in seen:todo.append(child)
    missed=seen-set(selected);outside=set(links)-seen;unselected=set(selected)-seen
    def keys(z):return [{'id_hi':k[0],'id_lo':k[1],'specialization':k[2],'unit_id':k[3]}for k in sorted(z,key=lambda k:(k[0],k[1],k[2] or '',k[3]))]
    return {'exact_root_product':keys(roots)[0],'actual_ready_direct_call_closure':keys(seen),'actual_ready_direct_call_count':len(edges),'actual_direct_call_edges':edges,'all_reachable_products_in_selected_scope':not missed,'all_selected_products_reached_by_root_calls':not unselected,'actual_unselected_reachable_products':keys(missed),'actual_selected_not_in_root_call_closure':keys(unselected),'distinct_global_link_products_outside_root_call_closure':len(outside),'outside_products_unused_claimed':False,'uses_all_nonzero_target_masks_no_runtime_reachability_claim':True}
def new_report(new,root,gate,contracts,surfaces,why,schemas):
    need(type(new) is dict and set(new)==b.REPORT_FIELDS|{'link_products'} and new['schema']==1 and new['compiler_sha']==b.COMPILER and new['proof_scope']=='closed_instance_query','actual new report schema mismatch')
    src=b.selected_sources(new,root);defs=b.source_defs(new);inventory,links=gate.inventory(new,root)
    rows={b.product(z):z for z in new['instances']};need(len(rows)==len(new['instances']),'duplicate actual selected observation')
    cone=exact_cone(new,links,rows);projected=[];suffixes={}
    for key,z in rows.items():
        need(b.check_identity(z,defs,src)==key,'actual selected source/DefId mismatch')
        q,p=new_row_projection(z,gate,why);projected.append(q);suffixes[key]=p
    adapted=new|{'instances':projected}
    # Only use reviewed existing R1 structural checker as an internal adapter.
    # Inputs are raw R3b observed prefix/capture and exact source, never
    # synthesized old compiler output or a claim of prior execution.
    ordinary=gate.verify(adapted,root,compiler_source_verified=True,partial_closed=True)
    ord_rows={b.product(z):z for z in ordinary['rows']};counts=collections.Counter();producer=collections.Counter();proof=[];fails=[]
    for key,z in rows.items():
        st=z['status'];producer[st]+=1;p={'caller':z['caller'],'file':z['file'],'id_hi':z['id_hi'],'id_lo':z['id_lo'],'unit_id':z['unit_id'],'specialization':z['specialization'],'producer_status':st,'producer_reason':z['reason'],'actual_layer_reason':z['layer_reason'],'actual_special_reason':z['special_reason'],'pack_suffix_receipt':suffixes[key],'independent_proof':None,'independent_refusal':None}
        try:
            if st in ('checked_instance','checked_plain'):
                q=z['proof'] or z['plain_proof'];row=ord_rows[key];typ=st.replace('checked_','')
                need(row['independent_'+typ+'_proof'] is not None,'independent ordinary structure refused '+str(row['independent_'+typ+'_refusal']))
                _,g=r.graph.verify_projection(q,z,src[z['file']],gate,phase=q['place_graph']['phase'],body=q['place_graph']['body'],generated=False,authored_span=(q['source_start'],q['source_end']))
                p['independent_proof']={'ordinary_structure':row['independent_'+typ+'_proof'],'actual_full_packed_graph':g};counts[st]+=1
            elif st in r.SPECIAL:
                q=z[r.SPECIAL[st]];r.special_schema(q,st,schemas)
                if st=='checked_layer_op':v=r.special.layer(z,q,src[z['file']],gate,links[key],contracts,surfaces)
                elif st=='checked_derived_op':v=r.special.derived(z,q,src[z['file']],gate,links[key],contracts,surfaces)
                else:v=r.special.lifted(z,q,src[z['file']],gate,links[key],rows,links,surfaces)
                p['independent_proof']=v;counts[st]+=1
        except (ValueError,TypeError,KeyError,IndexError,AssertionError) as e:
            p['independent_refusal']=str(e);fails.append({'caller':z['caller'],'status':st,'reason':str(e)})
        proof.append(p)
    return {'actual_new_selected_rows':len(rows),'actual_new_selected_definition_count':len(defs),'actual_producer_status_counts':dict(producer),'independently_checked_counts':dict(counts),'independently_checked_total':sum(counts.values()),'actual_inventory':inventory,'actual_exact_root_direct_call_cone':cone,'all_selected_cone_proofs_independently_checked':cone['all_reachable_products_in_selected_scope'] and cone['all_selected_products_reached_by_root_calls'] and sum(counts.values())==len(rows),'actual_old_whole_inventory_parity_claimed':False,'old_runtime_proof_parity_claimed':False,'ordinary_internal_adapter_is_not_actual_R1_output':True,'new_independent_proof_refusals':fails,'rows':proof,'no_unused_rows_claimed':True,'complete_application_conversion_claim':False}
def actual_inputs(a):
    root=a.root;D=a.run_dir;need(root.resolve(strict=True)==root and D.resolve(strict=True)==D,'noncanonical additive fixture paths')
    prepare=b.decode(b.pinned(a.prepared,a.prepared_sha));res=b.decode(b.pinned(D/'result.json',a.result_sha));manifest=b.decode(b.pinned(D/'manifest.json',a.actual_manifest_sha))
    need(prepare['status']=='prepared_only_no_compiler_or_test_execution' and prepare['compiler_source_pin']==b.COMPILER and prepare['workspace_source_count']==685 and prepare['std_source_count']==681 and len(prepare['workspace_files'])==685 and b.workspace_digest(root)==prepare['workspace_sha256'],'exact additive 685-source preparatory pin differs')
    for f,h in prepare['workspace_files'].items():need(b.sha_file(root/b.u(f))==h,'prepared additive source bytes drift')
    for f,h in prepare['app_original_files'].items():need(b.sha_file(root/'app'/b.u(f))==h and b.sha_file(a.original/f)==h,'original authored app bytes differ')
    need(manifest['version']==1 and manifest['workspace_root']==str(root) and manifest['workspace_sha256']==prepare['workspace_sha256'] and manifest['exporter_sha256']==manifest['semantic_exporter_sha256']==a.elf_sha and manifest['syntax_exporter_sha256']==SYNTAX_SHA,'actual additive manifest producer/source differs')
    need(res['status']=='actual_facts_extracted_not_emitted' and res['scope']=='exact synthetic pure authored source; no Switchblade/host/FFI application execution' and res['source_prepared_receipt_sha256']==a.prepared_sha and res['manifest_sha256']==a.actual_manifest_sha and res['workspace_sha256']==prepare['workspace_sha256'] and res['runner_sha256']==a.runner_sha and b.sha_file(a.runner)==a.runner_sha and res['closed_sha256']==a.raw_sha and res['normal_sha256']==a.normal_sha,'actual additive run receipt binding differs')
    expected=['/usr/bin/nice','-n','10','/usr/bin/prlimit','--as='+str(res['guard']['as_mib']*1024*1024),'--']
    need(res['guard']['start_mem_bytes']>=6979321856 and res['guard']['stop_mem_bytes']>=5905580032 and res['guard']['start_disk_bytes']>=6*2**30 and res['guard']['stop_disk_bytes']>=5*2**30 and res['guard']['wall_seconds_per_command']<=750,'actual additive guards weakened')
    need(res['tool_pins'][str(a.elf)]==a.elf_sha and res['tool_pins'][str(a.syntax_reader)]==SYNTAX_SHA and all(b.sha_file(Path(f))==h for f,h in res['tool_pins'].items()),'actual additive tool pins drift')
    phases={p['phase']:p for p in res['phases']};need(list(phases)==list(PHASES) and len(res['phases'])==len(PHASES),'actual additive static phases incomplete/reordered')
    cmds={name:sha for name,sha in a.command_pin};need(set(cmds)==set(PHASES),'explicit all actual command digests required')
    for phase,p in phases.items():
        need(p['exit']==0 and p['guard'] is None and p['source_tools_and_bound_inputs_unchanged'] is True and p['drift'] is None and b.sha_file(D/(phase+'.stdout'))==p['stdout_sha256'] and b.sha_file(D/(phase+'.stderr'))==p['stderr_sha256'] and (D/(phase+'.stdout')).stat().st_size==p['stdout_bytes'] and (D/(phase+'.stderr')).stat().st_size==p['stderr_bytes'],'actual additive phase not clean '+phase)
        cmd=b.decode(b.pinned(D/(phase+'.command.json'),cmds[phase]))
        args=expected+[str(a.elf),str(root),str(D/(phase+'-db')),'--batch',*FILES] if phase=='normal' else expected+[str(a.elf),str(root),str(D/'closed-db'),'--instances',PROVIDER,FILES[0]] if phase=='closed' else expected+[str(a.syntax_reader),str(root/(FILES[0] if phase=='provide-syntax' else FILES[1])),FILES[0] if phase=='provide-syntax' else FILES[1]]
        env=cmd['env'];private=D/(phase+'-private')
        need(cmd['argv']==args and cmd['cwd']==str(root) and cmd['source_sha256']==prepare['workspace_sha256'],'actual additive command scope differs')
        need(all(env[k]==v for k,v in {'HOME':str(private/'home'),'TMPDIR':str(private/'tmp'),'BLOOD_CACHE_DIR':str(private/'cache'),'BLOOD_PKG_CACHE':str(private/'pkgs'),'BLOOD_OFFLINE':'1','BLOOD_STD_STORE':'0','BLOOD_TOOLCHAIN':'local','BLOOD_TOOLCHAIN_AUTO':'0','BLOOD_JOBS':'1','BLOOD_THREADS':'1','BLOOD_QUERY_CACHE_MB':'128','GIT_CONFIG_NOSYSTEM':'1','GIT_CONFIG_GLOBAL':'/dev/null','GIT_NO_REPLACE_OBJECTS':'1','GIT_NO_LAZY_FETCH':'1','GIT_ALLOW_PROTOCOL':'file','GIT_TERMINAL_PROMPT':'0'}.items()),'actual additive private-cache/offline/J1 config differs')
        need(not any(k in env for k in ('HTTP_PROXY','HTTPS_PROXY','SSH_AUTH_SOCK','GITHUB_TOKEN','OPENAI_API_KEY')),'unexpected external auth/network env')
    raw=b.decode(b.pinned(D/'closed.stdout',a.raw_sha));need(raw['entry']==PROVIDER and raw['source_files']==[{'file':FILES[0],'sha256':prepare['workspace_files'][FILES[0]],'bytes':(root/FILES[0]).stat().st_size}],'actual new static closed selection differs')
    raw_normal=b.pinned(D/'normal.stdout',a.normal_sha);normal_map=r.read_source_map(D/'normal.stdout',a.normal_sha,root);contracts,normal_evidence=r.read_normal(D/'normal.stdout',a.normal_sha,normal_map)
    rows=manifest['files'];need([x['relative'] for x in rows]==list(FILES),'actual additive selected normal files differ')
    surface_spec=[]
    for x in rows:
        f=x['relative'];phase=Path(f).stem+'-syntax'
        need(x['source']==str(root/f) and x['syntax']==str(D/(phase+'.stdout')) and x['syntax_sha256']==phases[phase]['stdout_sha256'] and x['facts']==str(D/(Path(f).stem+'.facts.json')),'actual additive manifest paths differ')
        inner=b.pinned(Path(x['facts']),x['facts_sha256'])
        matching=[ln[len(b'{"kind":"facts","report":'):-1] for ln in raw_normal.splitlines() if b.decode(ln)['kind']=='facts' and b.decode(ln)['report']['source_file']==f];need(matching==[inner],'actual normal exact inner fact bytes differ')
        surface_spec.append((f,x['syntax'],x['syntax_sha256']))
    surfaces,surface_pins=r.read_surfaces(surface_spec,normal_map)
    need(len(raw['link_products'])==res['actual_complete_link_rows'] and res['actual_selected_product_statuses']==[{k:z[k] for k in ('caller','id_hi','id_lo','unit_id','status')}for z in raw['instances']],'actual raw/receipt Link census differs')
    return raw,contracts,surfaces,{'actual_prepared_source_receipt_sha256':a.prepared_sha,'actual_result_sha256':a.result_sha,'actual_manifest_sha256':a.actual_manifest_sha,'actual_raw_sha256':a.raw_sha,'actual_normal_sha256':a.normal_sha,'actual_command_sha256':cmds,'actual_685_exact_source_files':True,'actual_source_workspace_sha256':prepare['workspace_sha256'],'actual_clean_static_only_phases':list(PHASES),'actual_normal_contract_evidence':normal_evidence,'actual_surface_sha256':surface_pins,'no_app_or_host_executed':True}
def main(argv=None):
    ap=argparse.ArgumentParser(description=__doc__)
    for n in ('compiler-source','r1-source','r1-manifest','r1-patch','manifest','patch','build-dir','elf','validator-dir','old-compiler-source','root','original','prepared','run-dir','runner','syntax-reader','out'):ap.add_argument('--'+n,type=Path,required=True)
    for n in ('manifest-sha','patch-sha','elf-sha','build-command-sha','build-trace-sha','build-check-sha','build-hashes-sha','build-tools-sha','prepared-sha','result-sha','actual-manifest-sha','raw-sha','normal-sha','runner-sha'):ap.add_argument('--'+n,required=True)
    ap.add_argument('--command-pin',nargs=2,action='append',required=True);a=ap.parse_args(argv)
    sr=r.source.review(a);build=r.actual.verify_build(a);raw,contracts,surfaces,receipt=actual_inputs(a)
    anchors={}
    for f,src in b.selected_sources(raw,a.root).items():
        ix=collections.defaultdict(list)
        for d in surfaces[f]['declarations']+surfaces[f]['members']:
            if d.get('canonical'):ix[d['canonical']].append(d)
        anchors[f]=ix
    Gate=exact_gate_type(r.v.Gate,a.compiler_source)
    gate=Gate(a.validator_dir,a.old_compiler_source,expanded_anchors=anchors)
    data=new_report(raw,a.root,gate,contracts,surfaces,r.known_reasons(a.compiler_source),sr['projected_special_schemas'])
    out={'schema':'r3b-new-additive-source-independent-actual-v1','source':sr,'build':build,'actual':receipt,'data_gate':data,'compiler_invoked_by_gate':False,'host_executed':False,'native_linked':False,'complete_application_conversion_claim':False}
    print('independent additive actual receipt',b.write(a.out,out),{k:data[k] for k in ('actual_producer_status_counts','independently_checked_counts','new_independent_proof_refusals')})
if __name__=='__main__':
    try:main()
    except (ValueError,TypeError,KeyError,IndexError,AssertionError,OSError) as e:print('REFUSED:',e,file=sys.stderr);raise SystemExit(2)
