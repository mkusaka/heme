"""Read-only independent exact historical native receipt replay.
No compiler/test launches and no new proof or dynamic-budget inference.
"""
from pathlib import Path
import argparse,sys
import baseline_core as b
import run_startup_actual as run
from verify_startup_actual import phase
need=b.need
HIST='21c50a3f9d2e06d2c03bbd811f9d2201c20dbe6559bb4317c719fea3972c3c82'
def main():
    p=argparse.ArgumentParser()
    for n in ('root','reader','original','prepared','source-proof','run-dir','runner','static-gate','actual-native-result','out'):p.add_argument('--'+n,type=Path,required=True)
    for n in ('runner-sha','list-command-sha','list-receipt-sha','normal-command-sha','normal-receipt-sha','test-command-sha','test-receipt-sha','static-gate-sha','actual-native-result-sha'):p.add_argument('--'+n,required=True)
    a=p.parse_args();D=a.run_dir;W=D/'workspace';need(b.sha_file(a.runner)==a.runner_sha and (a.runner_sha==HIST or a.runner.resolve()==Path(run.__file__).resolve()),'exact native historical runner source differs')
    prep=b.decode(b.pinned(a.prepared,run.PREPARED));b.pinned(a.source_proof,run.SOURCE_PROOF);l=phase(a,prep,'blood-list',a.list_command_sha,a.list_receipt_sha);z=phase(a,prep,'normal',a.normal_command_sha,a.normal_receipt_sha)
    g=b.decode(b.pinned(a.static_gate,a.static_gate_sha));need(g['schema']=='r3b-startup-actual-static-test-gate-v1'and g['accepted']is True and g['workspace_sha256']==run.WORKSPACE and g['source_review_sha256']==run.SOURCE_PROOF and g['actual_exporter_sha256']==run.READER and g['compiler_or_test_executed_by_gate']is g['host_executed']is False and g['list_sha256']==l['stdout_sha256']and g['normal_raw_sha256']==z['stdout_sha256']and len(g['actual_static_budget_contracts'])==2 and all(x['actual_compiler_budget']=={'copies':None,'allocs':0,'steps':None,'runtime':False}for x in g['actual_static_budget_contracts']),'accepted exact prior static test gate differs')
    need(len(g['data_gate']['actual_source_argument_and_assertion_bindings'])==g['data_gate']['actual_test_direct_call_count']==g['data_gate']['actual_test_assertion_op_count']==180,'actual source assertion site coverage differs')
    listed=b.decode(b.pinned(D/'blood-list.stdout',l['stdout_sha256']));choices=run.selected_list(listed);need({k:v['id']for k,v in choices.items()}==g['actual_selected_list_ids'],'actual source/list ID mismatch')
    name='blood-test';cmd=b.decode(b.pinned(D/(name+'.command.json'),a.test_command_sha));rr=b.decode(b.pinned(D/(name+'.receipt.json'),a.test_receipt_sha))
    need(cmd['schema']==1 and cmd['phase']==rr['phase']==name and cmd['cwd']==str(W) and cmd['workspace_sha256']==rr['workspace_sha256']==run.WORKSPACE and cmd['prepared_sha256']==run.PREPARED and cmd['independent_source_review_sha256']==run.SOURCE_PROOF and cmd['fresh_db_absent']is True and cmd['runner_sha256']==a.runner_sha,'exact actual native run proof metadata differs')
    need(cmd['argv']==run.args_for(a.root,D,name,1638,a.reader)and cmd['env']==run.env_for(a.root,D,name) and cmd['tool_pins']==run.toolpins(a.root,a.reader)and len(cmd['tool_pins'])==len(run.PINS)+1,'actual isolated native test command/tool pins differ')
    need(cmd['guards']=={'as_mib':1638,'start_mem_bytes':int(6.5*2**30),'stop_mem_bytes':int(5.5*2**30),'start_disk_bytes':6*2**30,'stop_disk_bytes':5*2**30,'wall_s':180},'actual native guards weakened')
    need(rr['actual_compiler_started']is True and rr['selected_fixture_tests_executed']is True and rr['exit_code']==0 and rr['guard']is None and 0<rr['wall_s']<=180 and rr['command_sha256']==a.test_command_sha and rr['source_and_tools_unchanged'] is True and rr['drift'] is None and cmd['host_application_executed']is rr['host_application_executed']is False,'actual exact native fixture result not clean')
    need(b.sha_file(D/(name+'.stdout'))==rr['stdout_sha256']and b.sha_file(D/(name+'.stderr'))==rr['stderr_sha256']and b.sha_file(D/(name+'.progress'))==rr['progress_sha256']and (D/(name+'.stdout')).stat().st_size==rr['stdout_bytes'],'actual native test payload pin differs')
    run.verify_source(a.original,prep);run.verify_source(W,prep);native=b.decode(b.pinned(D/'blood-test.stdout',rr['stdout_sha256']));result=run.verify_native(native,listed)
    final={'schema':'r3b-original-startup-actual-native-test-v1','workspace_sha256':run.WORKSPACE,'source_review_sha256':run.SOURCE_PROOF,'actual_prior_static_gate_sha256':a.static_gate_sha,'actual_list_sha256':g['list_sha256'],'actual_normal_raw_sha256':g['normal_raw_sha256'],'actual_native_test_raw_sha256':rr['stdout_sha256'],'actual_test_command_sha256':rr['command_sha256'],'actual_original_selected_tests':result,'actual_passed':1,'actual_cached':0,'explicit_variants':9,'spotlight_modes':2,'authored_assertions':180,'actual_static_budget_contracts':g['actual_static_budget_contracts'],'runtime_allocator_measurement_claimed':False,'host_application_executed':False,'new_rust_execution_or_whole_application_claim':False}
    expected=b.decode(b.pinned(a.actual_native_result,a.actual_native_result_sha));need(b.eq(expected,final),'actual native result does not reconstruct exactly')
    h=b.write(a.out,final);need(h==a.actual_native_result_sha,'actual native final receipt byte identity differs');print('read-only original native receipt exact',h)
if __name__=='__main__':
    try:main()
    except (ValueError,KeyError,TypeError,AssertionError,IndexError,OSError)as exc:print('REFUSED:',exc,file=sys.stderr);raise SystemExit(2)
