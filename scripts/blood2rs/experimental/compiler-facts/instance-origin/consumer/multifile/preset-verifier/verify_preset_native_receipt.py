"""Read-only actual original native fixture result replay, no child execution."""
from pathlib import Path
import argparse,sys
import baseline_core as b
import run_preset_actual as run
import verify_preset_actual as static
need=b.need
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('kind',choices=run.SPECS);run.add_paths(p)
    for n in ('runner','static-gate','result-out'):p.add_argument('--'+n,type=Path,required=True)
    for n in ('runner-sha','materialized-sha','static-gate-sha','native-command-sha','native-receipt-sha'):p.add_argument('--'+n,required=True)
    p.add_argument('--phase-pin',nargs=3,action='append',required=True);a=p.parse_args()
    sp,m,cases=run.inputs(a);source,surfaces,rows,listed,rr=static.inputs(a,sp,m)
    gate=b.decode(b.pinned(a.static_gate,a.static_gate_sha))
    need(gate['schema']=='r3b-exact-preset-original-static-test-gate-v1'and gate['accepted']is True and gate['kind']==a.kind and gate['source_plan_sha256']==sp['plan_sha']and gate['workspace_sha256']==sp['workspace']and gate['actual_assertion_count']==sp['assertions']and gate['compiler_or_test_executed_by_gate']is gate['host_executed']is False and gate['actual_static_output_sha256']=={ph:r['stdout_sha256']for ph,r in rr.items()}and gate['actual_list_test_ids']=={k:v['id']for k,v in listed.items()},'accepted exact independent static gate required')
    actual=static.phase(a,sp,m,'blood-test',a.native_command_sha,a.native_receipt_sha,actual_native=True)
    listed_raw=b.decode(b.pinned(a.out/'blood-list.stdout',rr['blood-list']['stdout_sha256']))
    results=run.verify_native(b.decode(b.pinned(a.out/'blood-test.stdout',actual['stdout_sha256'])),listed_raw,sp)
    result={'schema':'r3b-exact-preset-original-uncached-native-test-v1','kind':a.kind,'source_plan_sha256':sp['plan_sha'],'workspace_sha256':sp['workspace'],'actual_static_gate_sha256':a.static_gate_sha,'actual_native_raw_sha256':actual['stdout_sha256'],'actual_native_tests':results,'actual_native_passed':len(results),'actual_cached':0,'actual_authored_assertions':sp['assertions'],'host_executed':False,'whole_application_or_generated_Rust_claimed':False}
    print('read-only actual native result replay',b.write(a.result_out,result),results)
if __name__=='__main__':
    try:main()
    except (ValueError,KeyError,IndexError,TypeError,AssertionError,OSError)as e:print('REFUSED:',e,file=sys.stderr);raise SystemExit(2)
