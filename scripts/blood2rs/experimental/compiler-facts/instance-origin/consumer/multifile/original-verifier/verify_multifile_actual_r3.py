"""Independent actual static test gate and exact stock selection receipt."""
from pathlib import Path
import argparse,sys,collections
import baseline_core as b
import multifile_actual_data_r3 as data
import run_multifile_actual_r2 as run
import normal8_data_gate as n
need=b.need
HISTORICAL_RUNNER_SHA='bf7a9086b11bb2277e438b1af0b4a68ea0b00ee43f6b7c0240532ff0ecff44d8'
OLD_PROOF='aee296694b5cf54ab79ada29a0deee3fea417b0edf9590c7ccd996772a91a9d3'
OLD_BASE='95e6922a50856a72e272fc05ab031a13bcecb87cab6ee0a8dafde621b434c399'
KNOWN_CALLS={
 'switchblade.proof_card':[],
 'switchblade.parse_mode_arg':['switchblade.ViewMode.parse'],
 'switchblade.ViewMode.parse':['std.text.trim','std.text.lower']
}
def validate_phase(a,prepared,phase,csha,rsha):
    D=a.run_dir;W=D/'workspace';root=a.root
    cmd=b.decode(b.pinned(D/(phase+'.command.json'),csha));z=b.decode(b.pinned(D/(phase+'.receipt.json'),rsha))
    need(cmd['schema']==1 and cmd['phase']==z['phase']==phase and cmd['cwd']==str(W) and cmd['workspace_sha256']==z['workspace_sha256']==run.WORKSPACE and cmd['prepared_sha256']==run.PREPARED and cmd['independent_source_review_sha256']==run.SOURCE_PROOF and cmd['fresh_db_absent']is True and cmd['runner_sha256']==a.runner_sha,'actual exact run proof metadata differs')
    need(cmd['argv']==run.args_for(root,D,phase,1638,a.reader) and cmd['env']==run.env_for(root,D,phase) and cmd['tool_pins']==run.toolpins(root,a.reader) and len(cmd['tool_pins'])==len(run.PINS)+1,'actual authorized offline/private argv or tool pin differs')
    need(cmd['guards']=={'as_mib':1638,'start_mem_bytes':int(6.5*2**30),'stop_mem_bytes':int(5.5*2**30),'start_disk_bytes':6*2**30,'stop_disk_bytes':5*2**30,'wall_s':180},'actual resource guard differs')
    need(z['actual_compiler_started']is True and z['exit_code']==0 and z['guard']is None and 0<z['wall_s']<=180 and z['command_sha256']==csha and z['source_and_tools_unchanged']is True and z['drift']is None and cmd['host_application_executed']is z['host_application_executed']is z['selected_fixture_tests_executed']is False,'actual static phase not clean')
    need(b.sha_file(D/(phase+'.stdout'))==z['stdout_sha256']and b.sha_file(D/(phase+'.stderr'))==z['stderr_sha256'] and b.sha_file(D/(phase+'.progress'))==z['progress_sha256'] and (D/(phase+'.stdout')).stat().st_size==z['stdout_bytes'],'actual static stdout/stderr/receipt differs')
    run.verify_source(W,prepared);run.verify_source(a.original,prepared)
    return z
def app_pure(rows,source):
    out={}
    for name,expected in KNOWN_CALLS.items():
        file=data.SOURCE_NAMES[name];q=rows[(file,'facts')]
        c=data.one((x for x in q['contracts']if x['caller']==name),'original actual function Contract')
        need(c['kind']=='fn'and not c['needs'] and not c['fails'] and not c['generics'] and c['generic_count']==0 and len(c['params'])==1 and c['params'][0]['mode']=='view' and c['params'][0]['ty']['spell']=='str','actual original function effect/type signature differs')
        ac=data.one((x for x in q['access_body_kinds']if x['caller']==name),'original actual complete Access')
        need(ac['kind']=='solved_concrete'and ac['identity_match']is ac['facts_complete']is True and (ac['id_hi'],ac['id_lo'])==(c['id_hi'],c['id_lo']),'actual original function concrete Access proof differs')
        calls=[x for x in q['calls']if x['caller']==name]
        need([x['callee']for x in calls]==expected and all(not x['fails']for x in calls),'actual original function unexpected call/effect '+name+' '+str([x['callee']for x in calls]))
        for k in ('fallible_terms','closure_graphs','closure_makes','spliced_call_sites'):
            need(not any(x['origin']['caller']==name for x in q[k]),'actual original function effect-shaped row '+k)
        need(not any(x.get('caller')==name for x in q['provide_checks']+q['open_template_proofs']),'actual original function capability/provider/open proof')
        refs=[x for x in q['references']if x['caller']==name]
        for x in refs:
            if x['status']=='item_anchor':
                p=source(x['file']);need(b.uint(x['start'],len(p))and b.uint(x['end'],len(p)+1)and x['start']<x['end'],'actual original function dependency source range')
            else:raise ValueError('unresolved actual original function dependency '+name+' '+str(x))
        need(all(any(r['name']==x['callee']and r['provenance']=='typed_slot'for r in refs)for x in calls),'actual original function direct call not source bound')
        out[name]={'contract_sha256':b.cj(c),'actual_complete_access':ac,'actual_direct_calls':calls,'actual_source_references':refs,'actual_authored_needs_fails_empty':True,'additional_host_call_observed':False}
    return out
def prior_type_refs(a,rows,source,sp,old_view,old_base):
    # Actual reader could not produce type-only file reports. Retain exact old
    # independently validated original type headers, the unchanged authored
    # declaration bytes, and actual new typed-slot source reference anchors.
    raw3=b.pinned(a.old_normal3,'6aeb20817f9c111a6ee7655f46d189fcf08028e91dea33e4309897c067846e23')
    raw2=b.pinned(a.old_normal2,'adbdec707eb280c1d145cb0f283f67e90e68c1d2c202a83a7c0fee373c0fd686')
    oldpr=b.decode(b.pinned(a.old_normal3_gate,'47c32e9f2f05429aa12b56586fe3fb77e3c04434283ec23399f0069dff9a5483'))
    need(oldpr['build']['candidate_exporter_sha256']==run.READER and oldpr['actual']['actual_raw_sha256']==b.sha(raw3),'old actual type dependency proof provenance')
    out={}
    for name,stage,original,raw,proof in (('switchblade.ViewMode','app/app_types.blood','src/app/app_types.blood',raw2,old_base['files']['src/app/app_types.blood']['facts']['actual_R3b_canonical_sha256']),('switchblade.PanelCard','app/panel_card.blood','src/app/panel_card.blood',raw3,oldpr['data_gate']['files']['src/app/panel_card.blood']['actual_raw_facts_canonical_sha256'])):
        report=data.one((b.decode(line)['report']for line in raw.splitlines()if b.decode(line)['kind']=='facts'and b.decode(line)['report']['source_file']==original),'prior actual original enum report')
        need(b.cj(report)==proof,'actual prior original enum canonical proof differs')
        c=data.one((x for x in report['contracts']if x['caller']==name),'actual prior original enum Contract')
        need(c['kind']=='enum'and c['private_binding']is False and c['generic_count']==0 and not c['needs']and not c['fails'],'actual prior enum type-only effect scope differs')
        mask=sp['exact_selected_originals'][stage];decl=data.one((z for z in mask['exact_ranges']if z[0]==name),'original preserved enum bytes')
        oldsrc=b.pinned(a.old_original_root/original,mask['original_sha256']);newsrc=source(stage)
        need(oldsrc[decl[1]:decl[2]]==newsrc[decl[1]:decl[2]]and b.sha(newsrc[decl[1]:decl[2]])==decl[3],'actual original selected type declaration bytes differ')
        actual_refs=[]
        for (f,k),q in rows.items():
            if k!='facts':continue
            for x in q['references']:
                if x['name']==name:
                    need(x['status']=='item_anchor'and x['kind']=='enum'and x['file']==stage and decl[1]<=x['start']<x['end']==decl[2],'actual new type reference source range changed')
                    actual_refs.append({'caller':x['caller'],'source_report_file':f,'reference':x,'exact_source_item_sha256':b.sha(newsrc[x['start']:x['end']])})
        need(actual_refs and any(x['source_report_file']==data.TEST for x in actual_refs),'actual test enum type reference absent')
        out[name]={'actual_prior_contract_sha256':b.cj(c),'actual_prior_def_id':[c['id_hi'],c['id_lo']],'actual_original_preserved_source_range':decl[1:3],'exact_actual_new_references':actual_refs,'actual_new_type_only_contract_exported':False,'type_only_new_semantic_equivalence_claimed':False}
    return out

def main():
    p=argparse.ArgumentParser()
    for k in ('root','reader','original','prepared','source-proof','run-dir','runner','old-view-proof','old-base-proof','old-normal3','old-normal2','old-normal3-gate','old-original-root','first-run','old-expanded-raw','old-expanded-gate','out'):p.add_argument('--'+k,type=Path,required=True)
    for k in ('runner-sha','list-command-sha','list-receipt-sha','normal-command-sha','normal-receipt-sha'):p.add_argument('--'+k,required=True)
    a=p.parse_args()
    need(b.sha_file(a.runner)==a.runner_sha and (a.runner.resolve()==Path(run.__file__).resolve() or a.runner_sha==HISTORICAL_RUNNER_SHA),'exact actual runner source pin')
    prep=b.decode(b.pinned(a.prepared,run.PREPARED));sp=b.decode(b.pinned(a.source_proof,run.SOURCE_PROOF));old=b.decode(b.pinned(a.old_view_proof,OLD_PROOF));base=b.decode(b.pinned(a.old_base_proof,OLD_BASE))
    need(old['accepted']is True and old['actual_producer_sha256']==run.READER and base['build']['candidate_exporter_sha256']==run.READER and base['all_prior_payloads_canonical_exact']is True,'actual prior original function/source proof missing')
    l=validate_phase(a,prep,'blood-list',a.list_command_sha,a.list_receipt_sha);z=validate_phase(a,prep,'normal',a.normal_command_sha,a.normal_receipt_sha)
    ls=b.decode(b.pinned(a.run_dir/'blood-list.stdout',l['stdout_sha256']));wanted=run.selected_list(ls)
    raw=b.pinned(a.run_dir/'normal.stdout',z['stdout_sha256']);src=lambda f:b.pinned(a.run_dir/'workspace'/b.u(f),prep['all_source_files'][f])
    rows,order=data.parse(raw,src);need(order==[(f,k)for f in run.FILES for k in ('facts','syntax')],'actual original exact five-file scope/order')
    mods={k:n.validator(v)for k,v in (('template_contract_effects','validate-template-contract-effects-draft.py'),('place_contract','validate-place-contract-supplement.py'),('lifetime','validate-lifetime-contract-supplement.py'))}
    info=data.ordinary_data(raw,prep,sp,src,validators=mods)
    ids={k:str(x['def_id'][0])+':'+str(x['def_id'][1])for k,x in info['actual_authored_test_metadata'].items()}
    need(ids=={k:v['id']for k,v in wanted.items()},'actual independent normal Contract DefId does not match exact selection-only stock list')
    pure=app_pure(rows,src)
    types=prior_type_refs(a,rows,src,sp,old,base)
    # Independently preserve the actual type-only first reader refusal.
    first=b.decode(b.pinned(a.first_run/'normal.receipt.json','ee9223c44c000009af9b82b3d78b4e273be3059a14d17096808103374eb67c93'))
    err=b.pinned(a.first_run/'normal.stderr','7683e1347f7b7379d91039d19cfac75fc03be3afe458a22c523030a5671061b9')
    need(first['exit_code']==1 and first['guard']is None and first['stdout_bytes']==0 and b.pinned(a.first_run/'normal.stdout',first['stdout_sha256'])==b'' and b'app/app_types.blood: no semantic facts' in err,'original type-only actual refusal not preserved')
    firstlist=b.decode(b.pinned(a.first_run/'blood-list.stdout','0174bc50c9b77d59ebe1bbb0abb6fe2d696e3ac13c89bcb6b2fd26c06dcd76c1'))
    need({k:x['id']for k,x in run.selected_list(firstlist).items()}==ids,'same original list IDs after narrower output selection differ')
    info['actual_type_only_dependency_source_receipts']=types
    info['original_type_only_reader_refusal_sha256']='ee9223c44c000009af9b82b3d78b4e273be3059a14d17096808103374eb67c93'
    info['original_type_only_reader_refusal_preserved']=True
    eqraw=b.decode(b.pinned(a.old_expanded_raw,'d697f48efd707a04d400953691aea674155c7a97f73e05d1338aded9400be3de'))
    eqgate=b.decode(b.pinned(a.old_expanded_gate,'b677fbe06bd7ead6c0da17c62f06098655d9a32280a3063d5c6e1be0488e6e1c'))
    prior_eq=data.one((x for x in eqraw['instances']if x['caller']=='switchblade.Eq_for_ViewMode'),'prior actual derived ViewMode Eq')
    prior_proof=data.one((x for x in eqgate['data_gate']['rows']if (x['id_hi'],x['id_lo'],x['specialization'],x['unit_id'])==(prior_eq['id_hi'],prior_eq['id_lo'],prior_eq['specialization'],prior_eq['unit_id'])),'prior independent actual derived ViewMode Eq')
    need(eqgate['actual']['stdout_sha256']=='d697f48efd707a04d400953691aea674155c7a97f73e05d1338aded9400be3de' and prior_eq['status']=='checked_derived_op' and prior_proof['independent_special_proof']is not None and prior_proof['independent_special_refusal']is None,'prior actual exact derived ViewMode Eq proof absent')
    info['prior_original_derived_viewmode_eq']={'actual_raw_sha256':'d697f48efd707a04d400953691aea674155c7a97f73e05d1338aded9400be3de','independent_gate_sha256':'b677fbe06bd7ead6c0da17c62f06098655d9a32280a3063d5c6e1be0488e6e1c','actual_prior_instance_sha256':b.cj(prior_eq),'same_authored_derive_marker_and_enum_bytes':True,'new_generated_body_equivalence_claimed':False}
    ok=info['selected_test_full_static_structure_accepted']
    result={'schema':'r3b-multifile-actual-static-test-gate-v1','accepted':ok,'workspace_sha256':run.WORKSPACE,'source_review_sha256':run.SOURCE_PROOF,'actual_exporter_sha256':run.READER,'actual_selected_list_ids':ids,'actual_selection_only_list_receipt_sha256':a.list_receipt_sha,
       'list_sha256':l['stdout_sha256'],'normal_raw_sha256':z['stdout_sha256'],'actual_normal_receipt_sha256':a.normal_receipt_sha,'actual_list_command_sha256':a.list_command_sha,'actual_normal_command_sha256':a.normal_command_sha,
       'actual_prior_original_view_mode_scope_gate_sha256':OLD_PROOF,'actual_prior_original_base2_parity_gate_sha256':OLD_BASE,'actual_original_pure_app_call_cone':pure,
       'data_gate':info,'compiler_or_test_executed_by_gate':False,'no_new_whole_application_or_rust_readiness_claim':True,'host_executed':False}
    print('actual static multifile gate',b.write(a.out,result),ok,ids,'extra actual calls',len(info['actual_unreviewed_extra_call_rows']),'strict refusals',len(info['actual_structural_refusals']))
    need(ok,'actual static gate refused; exact result retained (no native execution)')
if __name__=='__main__':
    try:main()
    except (ValueError,KeyError,IndexError,TypeError,AssertionError,OSError)as exc:print('REFUSED:',exc,file=sys.stderr);raise SystemExit(2)
