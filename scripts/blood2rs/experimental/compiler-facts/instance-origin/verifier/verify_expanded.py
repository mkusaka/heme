#!/usr/bin/env python3
"""Independent proof and inventory correlation for one exact automatic
Link-capture batch. Requires the accepted earlier R1 actual full query,
explicit plan+projection+actual candidate receipts, and unchanged candidate
compiler/source/cache. A planned source-site product not captured by the new
DefId owner set remains a measured scope miss; no unused/host/app claim.
The gate performs no compiler, target or provider execution.
"""
from __future__ import annotations
import argparse,collections,os,stat,sys
from pathlib import Path,PurePosixPath
import baseline_core as b
import origin_gate as v
import actual_receipts as receipts
import actual_receipts as tiny
from exact_facts_gate import exact_gate_type
import exact_facts_revalidation as exact_parent
import expanded_syntax
need=b.need
PLAN_SCHEMA='exact-link-capture-plan-v1'

def good_rel(s,source_map=None):
    b.u(s);need(PurePosixPath(s).as_posix()==s and s.endswith('.blood'),'not exact local Blood site')
    if source_map is not None:need(s in source_map,'source site not in frozen source map')
    return s

def normalize_site(site,origin,root,source_map):
    if site is None:need(origin is None,'partial old/new source site');return None
    need(type(site) is str and bool(site) and origin in ('local','mounted'),'partial old/new source site')
    prefix=str(root)+'/'
    # Only the exact run-root prefix can change. Keep the actual mounted/local
    # tag; do not open or invent mounted providers. Nonmatching paths remain
    # literal and must compare exactly across runs.
    if site.startswith(prefix):
        rel=site[len(prefix):];b.u(rel);return {'exact_run_root_relative':rel}
    if origin=='local' and site in source_map:return {'exact_run_root_relative':good_rel(site,source_map)}
    return {'literal_site':site}

def inventory_projection(row,root,source_map):
    need(set(row)==v.LINK_FIELDS,'old/new full Link row schema drift')
    out={k:row[k] for k in v.LINK_FIELDS-{'selected_source_def','source_file'}}
    out['source_file']=normalize_site(row['source_file'],row['source_origin'],root,source_map)
    return out

def product_identity(row):return {k:row[k] for k in ('id_hi','id_lo','specialization','unit_id')}
def whole_inventory(old,new,oldroot,newroot,source_map):
    a=old['link_products'];z=new['link_products'];need(type(a) is list and type(z) is list and len(a)==len(z),'full selected Link inventory cardinality differs')
    checked=0
    for i,(x,y) in enumerate(zip(a,z)):
        need(x['row_index']==y['row_index']==i and type(x['row_index']) is int and type(y['row_index']) is int,'full Link inventory order differs')
        aa=inventory_projection(x,oldroot,source_map);zz=inventory_projection(y,newroot,source_map)
        need(b.eq(aa,zz),'full Link inventory changed beyond selected flag/path prefix at row '+str(i))
        checked+=int(x['selected_source_def']!=y['selected_source_def'])
    return {'all_ordered_full_inventory_rows_exact':len(a),'selected_flags_changed':checked,'only_exact_source_run_prefix_normalized':True,'mounted_or_unrecognized_source_substituted':False,'actual_static_calls_inventory_unchanged':True}

def bind_parent(report,gate,projection,old_report_sha,old_gate_sha,projection_sha):
    need(type(report['schema']) is int and report['schema']==1 and report['compiler_sha']==b.COMPILER and report['proof_scope']=='closed_instance_query','not actual reviewed prior report schema')
    need(gate['schema']=='origin-proof-independent-actual-v1' and gate['scope']=='full' and gate['actual']['stdout_sha256']==old_report_sha and gate['actual']['actual_clean_static_compiler_exit'] is True and gate['build']['actual_build_exit_zero'] is True and gate['build']['actual_check_diagnostics_zero'] is True and gate['complete_application_conversion_claim'] is False and gate['data_gate']['legacy_parity']['all_ordered_source_link_identities_exact']==78,'no matching prior independent actual R1 full receipt')
    need(gate['host_executed'] is False and gate['native_linked'] is False and gate['actual']['workspace_sha256']==projection['workspace_sha256'],'prior actual gate/projection scope differs')
    need(projection['compiler_pin']==b.COMPILER and projection['entry']==report['entry'] and projection['files']==[s['file'] for s in report['source_files']] and projection['static_query_executed'] is False and projection['host_executed'] is False and projection['native_linked'] is False,'parent projection does not match actual prior selection')
    inv=gate['data_gate']['inventory'];need(inv['actual_link_inventory_rows']==len(report['link_products']) and inv['all_ready_calls_packed_sha_recomputed'] is True,'prior independent actual inventory proof missing')
    prior_obs={b.product(r):r for r in report['instances']};prior_rows={b.product(r):r for r in gate['data_gate']['rows']};need(set(prior_obs)==set(prior_rows) and len(prior_obs)==len(report['instances']) and len(prior_rows)==len(gate['data_gate']['rows']),'prior independent proof rows incomplete')
    for k,r in prior_obs.items():need(prior_rows[k]['producer_status']==r['status'] and prior_rows[k]['reason']==r['reason'],'prior status/reason gate drift')
    need(all(b.hash64(h) for h in (old_report_sha,old_gate_sha,projection_sha)),'explicit prior actual pins required')
    return prior_obs,prior_rows

def verify_plan(plan,parent,batch,projection,report,old_gate,old_root,*,plan_sha,parent_sha,old_raw_sha,old_gate_sha):
    prior_obs,prior_rows=bind_parent(report,old_gate,parent,old_raw_sha,old_gate_sha,parent_sha)
    need(plan['schema']==PLAN_SCHEMA and plan['report_sha256']==old_raw_sha and plan['independent_gate_sha256']==old_gate_sha and plan['projection_sha256']==parent_sha and plan['workspace_sha256']==parent['workspace_sha256'] and plan['entry']==report['entry'] and plan['entry_id']==[report['entry_hi'],report['entry_lo']] and plan['target']==report['target'] and plan['source_revision']==parent['source_revision'] and plan['selected_source_files']==parent['files'],'exact capture plan parent binding differs')
    need(plan['new_compiler_query_executed'] is False and plan['application_conversion_claim'] is False and b.uint(batch,len(plan['batches'])),'invalid actual plan/batch')
    item=plan['batches'][batch];need(item['exceeds_requested_limit'] is False,'capture batch exceeds authorized resource bounds')
    sm=parent['frozen_source_files'];need(type(sm) is dict and all(type(k) is str and b.hash64(h) for k,h in sm.items()),'invalid frozen source map')
    inv={}
    for r in report['link_products']:
        k=b.product(r)
        if k in inv:
            prior=inv[k];first=inventory_projection(prior,old_root,sm);second=inventory_projection(r,old_root,sm);first.pop('row_index');second.pop('row_index')
            need(b.eq(first,second) and prior['selected_source_def'] is r['selected_source_def'],'prior duplicate Link product contradictory actual source identity')
        inv[k]=r
    selected=[];products={};nbytes=0
    for f in item['selection']:
        rel=good_rel(f['file'],sm);need(rel not in selected and rel not in parent['files'] and f['sha256']==sm[rel] and b.uint(f['bytes']),'planned capture source mismatch')
        src=b.pinned(old_root/rel,f['sha256']);need(len(src)==f['bytes'],'actual planned source byte count differs');selected.append(rel);nbytes+=len(src)
        need(type(f['products']) is list and bool(f['products']),'empty planned product group')
        for p in f['products']:
            k=b.product(p);need(k not in products and k in inv and k not in prior_obs,'planned product duplicated/already selected/unknown')
            row=inv[k];site=normalize_site(row['source_file'],row['source_origin'],old_root,sm)
            need(row['selected_source_def'] is False and row['source_origin']=='local' and site=={'exact_run_root_relative':rel} and p['source_file']==rel and p['source_site_class']=='exact_projected_local_source','planned product not from exact actual local source site')
            need(all(p[s]==row[s] for s in ('source_pkg','source_ns','source_label','owner','link_unit_kind','link_unit_hash')),'planned product actual source label/unit mismatch')
            products[k]=p
    need(selected and len(selected)==item['file_count'] and len(products)==item['inventory_product_count'] and nbytes==item['source_bytes'],'planned capture counts differ')
    limits=plan['limits'];need(all(b.uint(limits[x]) and limits[x]>0 for x in ('max_files','max_products','max_source_bytes')) and len(selected)<=limits['max_files'] and len(products)<=limits['max_products'] and nbytes<=limits['max_source_bytes'],'capture batch beyond exact plan limits')
    expected=parent|{'target':'link-capture-'+str(batch+1),'files':selected,'capture_plan_sha256':plan_sha,'capture_plan_batch':batch,'capture_projection_parent_sha256':parent_sha}
    need(b.eq(expected,projection),'new runner projection changed beyond reviewed capture files and label')
    return products,selected,prior_obs,prior_rows

def prior_overlap(prior_obs,prior_rows,new,new_gate):
    obs={b.product(r):r for r in new['instances']};ev={b.product(r):r for r in new_gate['rows']}
    need(len(obs)==len(new['instances']) and set(obs)==set(ev),'new actual independent proof rows incomplete')
    overlap=set(obs)&set(prior_obs);checked=0
    for k in overlap:
        old=prior_obs[k];cur=obs[k]
        need(b.eq(old,cur),'overlapping actual prior observation/proof changed '+old['caller'])
        was=prior_rows[k];now=ev[k]
        prior_checked=was['producer_status']=='checked_instance' or was['independent_plain_proof'] is not None
        current_checked=now.get('independent_instance_proof') is not None or now['independent_plain_proof'] is not None
        if prior_checked:need(current_checked,'prior independently accepted overlap lost proof');checked+=1
    return {'overlapping_actual_products_exact':len(overlap),'overlapping_prior_independently_checked_exact':checked},obs,ev

def compare_batch(report,prior,plan,parent,projection,old_root,new_root,batch,new_gate,*,prior_gate,plan_sha,parent_sha,old_raw_sha,old_gate_sha):
    products,selected,prior_obs,prior_rows=verify_plan(plan,parent,batch,projection,prior,prior_gate,old_root,plan_sha=plan_sha,parent_sha=parent_sha,old_raw_sha=old_raw_sha,old_gate_sha=old_gate_sha)
    for k in b.REPORT_FIELDS-{'source_files','selected_source_defs','instances'}:need(b.eq(report[k],prior[k]),'expanded report root/entry/target differs '+k)
    need([x['file'] for x in report['source_files']]==selected,'actual compiler expanded source selection differs from plan')
    verify_sources=b.selected_sources(report,new_root);sm=parent['frozen_source_files']
    need(all(b.sha(raw)==sm[f] for f,raw in verify_sources.items()),'actual expanded source bytes differ from parent workspace')
    need(all(d['file'] in selected for d in report['selected_source_defs']),'actual selected source DefId outside requested files')
    same=whole_inventory(prior,report,old_root,new_root,sm)
    overlap,observed,ev=prior_overlap(prior_obs,prior_rows,report,new_gate)
    planned=set(products);actual=set(observed);hit=planned&actual;missing=planned-actual;extra=actual-planned
    def accepted(k):return ev[k].get('independent_instance_proof') is not None or ev[k]['independent_plain_proof'] is not None
    current_links={b.product(r):r for r in report['link_products']}
    missed=[]
    for k in sorted(missing,key=lambda x:(x[0],x[1],x[2] or '',x[3])):
        row=current_links[k];need(row['selected_source_def'] is False,'planned product marked selected but absent actual row')
        missed.append({'product':product_identity(products[k]),'actual_prior_local_site':products[k]['source_file'],'current_status':'not_captured_by_actual_def_owner_selection','known_unused_claimed':False})
    return {'planned_products':len(planned),'planned_products_actually_captured':len(hit),'planned_products_independently_checked':sum(accepted(k) for k in hit),'planned_products_captured_but_proof_unresolved':sum(not accepted(k) for k in hit),'planned_products_still_outside_actual_capture':len(missed),'planned_scope_misses':missed,'extra_actual_products_beyond_plan':len(extra),'extra_independently_checked':sum(accepted(k) for k in extra),'actual_selected_definition_count':len(report['selected_source_defs']),'actual_new_selected_link_rows':len(actual),'old_full_proof_parity_not_claimed_for_new_products':True,'full_inventory_parity':same,'prior_overlap':overlap,'no_unused_rows_claimed':True,'full_application_conversion_claim':False}

def actual_run(a,prior_ip,projection):
    """Exact new portable cold input/condition receipt, compared against
    prior *actual* R1 full run. Source/caches remain unchanged; only reviewed
    capture files/label and paths change. No speedup claim for new scope."""
    d=a.run_dir;cold=d/'cold';root=cold/'root';need(d.is_absolute() and d.resolve(strict=True)==d and d.is_dir(),'noncanonical expanded actual run')
    ip=b.decode(b.pinned(d/'input.json',a.input_sha));setup=b.decode(b.pinned(cold/'phase-setup.json',a.setup_sha));cmd=b.decode(b.pinned(cold/'command.json',a.command_sha));rr=b.decode(b.pinned(cold/'result.json',a.result_sha))
    allowed={'files','target','projection_manifest_sha256','cache_setup_seconds'}
    need(set(ip)==set(prior_ip) and all(b.eq(ip[k],prior_ip[k]) for k in set(ip)-allowed),'expanded frozen compiler/workspace/cache/config differs from actual R1 prior')
    need(ip['target']==projection['target'] and ip['files']==projection['files'] and ip['projection_manifest_sha256']==a.projection_sha and ip['workspace_sha256']==projection['workspace_sha256'],'actual derived projection not used')
    need(ip['reader_path']==str(a.elf) and ip['reader_sha256']==a.elf_sha and ip['adapter_path']==str(a.patch) and ip['adapter_sha256']==a.patch_sha,'expanded actual producer differs')
    need(b.eq(setup['source_files'],ip['frozen_source_files']) and b.eq(setup['cache_before'],ip['frozen_cache_files']) and not setup['external_cache_before'] and setup['workspace_sha256']==ip['workspace_sha256'],'expanded fresh source/cache preimage differs')
    env=tiny.restricted(d/'external');env['BLOOD_CACHE_DIR']=str(d/'external/cache');env['BLOOD_PKG_CACHE']=str(d/'external/pkgs');env['BLOOD_JOBS']='4';env['BLOOD_THREADS']='4';env.pop('BLOOD_QUERY_CACHE_MB');env['PATH']='/usr/bin:/bin'
    expected=['/usr/bin/prlimit','--as=4831838208','--',str(a.elf),str(root),str(cold/'db'),'--instances',ip['entry'],*ip['files']]
    need(b.eq(cmd,{'argv':expected,'env':env,'target_only_profile_env':{},'cwd':str(root),'timeout_seconds':750,'ram_floor_mib':4096,'disk_floor_mib':5120}),'expanded actual argv/env/cap changed')
    need(b.eq(tiny.files(root),ip['frozen_source_files']) and b.workspace_digest(root)==ip['workspace_sha256'],'expanded actual post source bytes drift')
    need(type(rr['exit_code']) is int and rr['exit_code']==0 and rr['guard'] is None and rr['exit_signal'] is None and rr['sigkill_escalated'] is False and rr['static_query_executed'] is True and rr['host_executed'] is False and rr['native_linked'] is False,'expanded actual compiler run not clean')
    need(set(rr['immutable_inputs'])=={'source_exact','fixture_exact','fixture_cache_exact','provider_inputs_exact','reader_exact','patch_exact','git_exact','profile_helper_exact','guard_tools_exact','old_validators_exact','projection_manifest_exact'} and all(x is True for x in rr['immutable_inputs'].values()),'expanded immutable input receipt differs')
    for k,h in ip['guard_tool_sha256'].items():need(b.sha_file(Path(k))==h,'actual guard tool changed')
    need(b.sha_file(tiny.GIT)==ip['git_sha256'],'actual Git changed')
    diff=receipts.file_diff(tiny.files(d/'external/pkgs'),setup['cache_before']);need(b.eq(diff,rr['run_cache_diff']) and not diff['changed'] and not diff['missing'],'expanded dependency cache altered')
    q=d/'external/cache';external=tiny.files(q) if any(f.is_file() for f in q.rglob('*')) else {}
    need(b.eq(receipts.file_diff(external,setup['external_cache_before']),rr['external_cache_diff']),'expanded external cache receipt drift')
    need(rr['stdout_sha256']==a.raw_sha and b.sha_file(cold/'stderr.log')==rr['stderr_sha256'] and rr['proof']['complete_application_conversion_claim'] is False,'expanded actual raw/old oracle receipt drift')
    x=b.decode(b.pinned(cold/'stdout.json',a.raw_sha));return root,x,{'actual_clean_static_compiler_exit':True,'input_sha256':a.input_sha,'command_sha256':a.command_sha,'setup_sha256':a.setup_sha,'result_sha256':a.result_sha,'stdout_sha256':a.raw_sha,'workspace_sha256':ip['workspace_sha256'],'actual_wall_seconds':rr['wall_seconds'],'old_oracle_state_preserved':rr['proof'],'speedup_claimed':False,'compiler_invoked_by_gate':False}

def main():
    ap=argparse.ArgumentParser();ap.add_argument('--batch',type=int,required=True)
    for arg in ('compiler-source','old-compiler-source','validator-dir','manifest','patch','audit','out','build-dir','elf','run-dir','projection','parent-projection','plan','prior-report','prior-gate','prior-run-dir','prior-original-gate','source-syntax-manifest','syntax-reader'):ap.add_argument('--'+arg,type=Path,required=True)
    for arg in ('manifest-sha','patch-sha','elf-sha','build-command-sha','build-trace-sha','build-check-sha','build-hashes-sha','build-tools-sha','input-sha','command-sha','result-sha','raw-sha','setup-sha','projection-sha','parent-projection-sha','plan-sha','prior-report-sha','prior-gate-sha','prior-original-gate-sha','source-syntax-manifest-sha'):ap.add_argument('--'+arg,required=True)
    a=ap.parse_args();guard=b.guard(a.out.parent);source=receipts.review_source(a.compiler_source,a.manifest,a.manifest_sha,a.patch,a.patch_sha,audit=a.audit,old_compiler_source=a.old_compiler_source,validator_dir=a.validator_dir);build=receipts.verify_build(a)
    prior=b.decode(b.pinned(a.prior_report,a.prior_report_sha));gate=b.decode(b.pinned(a.prior_gate,a.prior_gate_sha));parent=b.decode(b.pinned(a.parent_projection,a.parent_projection_sha));plan=b.decode(b.pinned(a.plan,a.plan_sha));projection=b.decode(b.pinned(a.projection,a.projection_sha));oldroot=a.prior_run_dir/'cold/root'
    need(a.prior_report==a.prior_run_dir/'cold/stdout.json' and a.prior_run_dir.resolve(strict=True)==a.prior_run_dir and gate['source']['reviewed_candidate_patch_sha256']==a.patch_sha and gate['source']['reviewed_source_manifest_sha256']==a.manifest_sha and gate['build']['candidate_exporter_sha256']==a.elf_sha,'prior actual candidate producer differs')
    prior_ip=b.decode(b.pinned(a.prior_run_dir/'input.json',gate['actual']['input_sha256']));need(prior_ip['projection_manifest_sha256']==a.parent_projection_sha and prior_ip['workspace_sha256']==parent['workspace_sha256'] and b.eq(tiny.files(oldroot),prior_ip['frozen_source_files']),'actual prior source/projection boundary differs')
    verify_plan(plan,parent,a.batch,projection,prior,gate,oldroot,plan_sha=a.plan_sha,parent_sha=a.parent_projection_sha,old_raw_sha=a.prior_report_sha,old_gate_sha=a.prior_gate_sha)
    original=b.decode(b.pinned(a.prior_original_gate,a.prior_original_gate_sha))
    ancestry=exact_parent.validate(original,gate,prior,original_sha=a.prior_original_gate_sha,raw_sha=a.prior_report_sha,compiler_source=a.compiler_source)
    root,x,actual=actual_run(a,prior_ip,projection)
    anchors,syntax_evidence=expanded_syntax.anchors(a.source_syntax_manifest,a.source_syntax_manifest_sha,a.syntax_reader,root,projection,a.projection_sha,a.plan_sha)
    Exact=exact_gate_type(v.Gate,a.compiler_source)
    data=Exact(a.validator_dir,a.old_compiler_source,expanded_anchors=anchors).verify(x,root,compiler_source_verified=True,partial_closed=True)
    comparison=compare_batch(x,prior,plan,parent,projection,oldroot,root,a.batch,data,prior_gate=gate,plan_sha=a.plan_sha,parent_sha=a.parent_projection_sha,old_raw_sha=a.prior_report_sha,old_gate_sha=a.prior_gate_sha)
    need(b.sha_file(a.run_dir/'cold/stdout.json')==a.raw_sha and b.sha_file(a.prior_report)==a.prior_report_sha and b.sha_file(a.prior_gate)==a.prior_gate_sha and b.sha_file(a.plan)==a.plan_sha and b.sha_file(a.projection)==a.projection_sha,'expanded actual immutable evidence changed during proof')
    print('independent actual expanded-capture receipt',b.write(a.out,{'schema':'origin-proof-expanded-capture-independent-actual-v1','scope':'expanded','batch':a.batch,'plan_sha256':a.plan_sha,'parent_projection_sha256':a.parent_projection_sha,'projection_sha256':a.projection_sha,'prior_actual_report_sha256':a.prior_report_sha,'prior_independent_gate_sha256':a.prior_gate_sha,'source':source,'build':build,'actual':actual,'data_gate':data,'comparison':comparison,'prior_exact_facts_revalidation':ancestry,'actual_source_anchor_crosswalk':syntax_evidence,'resource_before':guard,'resource_after':b.guard(a.out.parent),'host_executed':False,'native_linked':False,'complete_application_conversion_claim':False}))
if __name__=='__main__':
    try:main()
    except (b.Refusal,ValueError,TypeError,KeyError,IndexError,AssertionError,OSError) as e:print('REFUSED:',e,file=sys.stderr);raise SystemExit(2)
