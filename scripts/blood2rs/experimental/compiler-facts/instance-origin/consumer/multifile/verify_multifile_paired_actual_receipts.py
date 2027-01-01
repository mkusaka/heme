#!/usr/bin/env python3
"""Replay the exact measured original Blood / generated-Rust paired cohort.

This validates recorded evidence and recomputes the same source-derived
synthetic input harnesses; it does not run either compiler or test.
A fresh measurement with different operator receipts needs review.
"""
import argparse,json,sys
from pathlib import Path
from prepare_multifile_tests import pinned,rust_harness,blood_test_source,read,sha,need
PINS={
 'prepared':'2015f22a7d4e23fc07d4216cb5bb34a3acea21869c7c2b582366daeeb3989dd6',
 'source_review':'e747b8ac477c0cea5e19512474d5ff9375105c22038651b7c93a4d2c693117ad',
 'source_test':'d05102296b94025d8a961c286e127e40ad768fcc2238c68642b654f39e732c85',
 'static_gate':'6b6b4f90f100f356650e193b42dde59d40b8e6c803877e27e83b4c265842b57d',
 'native_result':'392160e7788f453c22a69588e52f76fd59f21ff22a7d25ce53a31ba99ba763d5',
 'native_raw':'7be60e846f86c039354fc58e35f742620ef77f53bbae7a7ec4129dd7d845d874',
 'ci_receipt':'84f78a1bbf2888353d92c2482930ed898269842019cf8e0bd69309b93d32af39'}
WORKSPACE='50ca9483e60fda2dc4cd1c665a7ba65d8cb76b593c2e3182cc1cc51487cf6261'
NAMES={'switchblade.origin multi-file proof card exact inputs':'7:5','switchblade.origin multi-file view mode exact inputs':'7:6'}
def main():
 parser=argparse.ArgumentParser(description=__doc__)
 for x in PINS:parser.add_argument('--'+x.replace('_','-'),required=True)
 parser.add_argument('--out',required=True);a=parser.parse_args()
 data={}
 for n,pin in PINS.items():
  p=Path(getattr(a,n));need(p.is_absolute()and p.resolve(strict=True)==p,'exact path '+n);b=read(p);need(sha(b)==pin,'actual measured data changed: '+n);data[n]=b if n=='source_test'else json.loads(b)
 p,s,st,b,r,c=(data[n]for n in ('prepared','source_review','static_gate','native_result','native_raw','ci_receipt'))
 need(p['workspace_sha256']==s['workspace_sha256']==st['workspace_sha256']==b['workspace_sha256']==WORKSPACE,'same exact source workspace')
 need(len(p['all_source_files'])==688 and s['exact_original_std_git_blobs']==681 and s['prepared_sha256']==PINS['prepared'] and s['synthetic_test_sha256']==p['synthetic_tests_sha256']==PINS['source_test'],'source review/pins')
 need(data['source_test']==blood_test_source() and s['authored_assertion_count']==236 and s['authored_card_case_count']==16 and s['authored_view_input_count']==110,'same exact original input source reproduced from shared case files')
 need(st['accepted'] is True and st['source_review_sha256']==PINS['source_review'] and st['host_executed']is False,'independent static acceptance')
 g=st['data_gate'];need(g['selected_test_full_static_structure_accepted']is g['all_target_authored_calls_bound']is g['original_type_only_reader_refusal_preserved']is True
  and g['actual_authored_call_count']==g['actual_checked_assert_op_count']==236 and g['actual_structural_refusals']==g['actual_unreviewed_extra_call_rows']==[],'exact static authored call/ownership scope')
 need(b['source_review_sha256']==PINS['source_review'] and b['actual_prior_static_gate_sha256']==PINS['static_gate'] and b['actual_native_test_raw_sha256']==PINS['native_raw'] and b['actual_passed']==2 and b['actual_cached']==0 and b['host_application_executed']is False,'actual native receipt')
 need(r['ok']is True and r['exit_code']==0 and r['requested_engine']=='native' and r['listing']is False and r['picked']==r['executed']==r['passed']==2 and r['failed']==r['cached']==r['skipped']==r['refused']==0,'actual original test report')
 need({x['name']:x['id']for x in r['choices']}==NAMES and len(r['choices'])==2,'same selected test IDs')
 for row in r['choices']:
  o=row['observation'];need(row['tier']=='Pure' and row['process']is row['cached']is row['tape']is row['fibers']is False and row['engine']=='native' and row['cases']==1 and o['stop']=='Complete' and o['ran']==1 and o['stdout']==o['stderr']=='','actual Pure/no host case')
 need(c['run_id']==53117612216 and c['runtime_job_id']==164485364750 and c['both_jobs_success']is True,'actual dedicated CI receipt')
 rr=c['actual_log_receipt'];need(rr['source_commit']=='6bf9a4725ccd832a874b47b4a252076b8e53a4604f6e389841ddcd788d017626' and rr['rust_version']=='1.100.1' and rr['actual_runtime_lock_sha256']=='f85324b887584fc598dbcc410e9940450d3419cdcadd763b2102219799199aae' and rr['runtime_replaced']is rr['host_or_app_executed']is False,'actual real locked Rust runtime')
 result={}
 for name,count in (('proof_card',16),('parse_mode_arg',110)):
  raw=pinned(name+'.generated.rs');h,n=rust_harness(name);x=rr['results'][name]
  need(n==count and x['actual_rust_tests_passed']==1 and x['input_count']==count and x['generated_sha256']==sha(raw)and x['test_crate_sha256']==sha(raw+h),'same exact generated Rust and shared cases')
  result[name]={'inputs':count,'original_Blood_test_passed':1,'generated_Rust_test_passed':1,'generated_sha256':sha(raw),'test_crate_sha256':sha(raw+h)}
 out=Path(a.out);need(out.is_absolute()and out.parent.resolve(strict=True)==out.parent and not out.exists()and not out.is_symlink(),'fresh exact output')
 receipt={'schema':'actual-paired-original-multifile-probe-v1','source_workspace_sha256':WORKSPACE,'input_artifact_sha256':PINS,
 'original_Blood_actual_pure_uncached_passed':2,'generated_Rust_actual_locked_runtime_passed':2,'same_input_count':126,'same_synthetic_assertion_count':236,
 'case_sha256':{'proof_card':sha(pinned('proof-card-cases.json')),'view_mode':sha(pinned('view-mode-cases.json'))},'rows':result,
 'startup_rust_only_separate_assertions':180,'scope':'synthetic same-input tests over unchanged original selected source declarations and exact generated outputs; not original authored suite or universal equivalence',
 'original_type_only_reader_refusal_preserved':True,'compiler_or_test_executed_by_receipt_gate':False,'host_or_app_executed':False}
 with out.open('x')as f:json.dump(receipt,f,sort_keys=True,indent=2);f.write('\n')
 print(json.dumps(receipt,sort_keys=True))
if __name__=='__main__':main()
