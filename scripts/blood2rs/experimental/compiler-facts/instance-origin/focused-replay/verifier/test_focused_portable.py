#!/usr/bin/env python3
"""Bounded source/data controls: cannot issue an accepted actual phase proof.
Use explicitly supplied independently checked prior raw fixture. No compiler,
provider, test or app execution. Synthetic transport shapes are only unit
controls, never compiler receipts.
"""
from pathlib import Path
from types import SimpleNamespace
import argparse,copy,sys
sys.dont_write_bytecode=True
import verify_focused_portable as v
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for k in ('origin-root','old-compiler-source','validator-dir','semantic-prior-root','semantic-prior-report','semantic-prior-gate','out'):
        p.add_argument('--'+k,type=Path,required=True)
    for k in ('semantic-prior-report-sha256','semantic-prior-gate-sha256'):p.add_argument('--'+k,required=True)
    a=p.parse_args();v.bootstrap(a.origin_root);b=v.b;g=v.o.Gate(a.validator_dir,a.old_compiler_source)
    for n,h in g.g.SOURCE_EVIDENCE.items():v.pin(a.old_compiler_source/n,h)
    old,prior_receipt,prior=v.prior_semantic(a,g)
    controls=[]
    def refuse(name,fn):
        try:fn()
        except (ValueError,KeyError,TypeError,IndexError,AssertionError,OSError)as e:controls.append({'control':name,'refused':str(e)})
        else:raise ValueError('negative control accepted '+name)
    def data(z,pr=prior):return v.tiny_exact(z,a.semantic_prior_root,old,a.semantic_prior_root,pr,g)
    same=data(old);v.require(same['actual_root_direct_call_cone_products']==2 and len(same['prior_exact_selected_proofs'])==2,'actual previously accepted data self-parity failed')
    for name,fn in [
        ('changed_entry',lambda z:z.update(entry='app.unknown')),
        ('changed_target',lambda z:z.update(target='unknown')),
        ('changed_source_span',lambda z:z['source_files'][0].update(bytes=171)),
        ('changed_source_sha',lambda z:z['source_files'][0].update(sha256='00'*32)),
        ('different_capture',lambda z:z['instances'].pop()),
        ('changed_checked_hash',lambda z:z['instances'][0].update(checked_unit_sha256='00'*32)),
        ('changed_actual_proof_reason',lambda z:z['instances'][0].update(reason='unavailable')),
        ('changed_root_product',lambda z:z['link_products'][0].update(unit_id='00'*32)),
        ('changed_link_order',lambda z:z['link_products'].reverse()),
        ('changed_calls_digest',lambda z:z['link_products'][0].update(calls_sha256='00'*32)),
        ('changed_selection_flag',lambda z:z['link_products'][0].update(selected_source_def=False)),
    ]:
        z=copy.deepcopy(old);fn(z);refuse(name,lambda z=z:data(z))
    bad=copy.deepcopy(prior);next(iter(bad['proofs'].values()))['accepted']=False;refuse('prior_unaccepted_body',lambda:data(old,bad))
    # Pure in-memory command/run shape controls. These are never saved as
    # command/run artifacts or accepted proof receipts. Sha values are dummy
    # strings specifically limited to this helper unit check, not actual pins.
    d=Path('/nonexistent/pure-unit-data');args=SimpleNamespace(build_dir=Path('/nonexistent/compiler-build'),reader_sha256='12'*32,blood_source=Path('/nonexistent/blood-source'))
    rawsha='ab'*32;csha='cd'*32;rsha='ef'*32;root=d/'workspace';reader=args.build_dir/'blood-facts-origin-proof-o2'
    env={'PATH':'/usr/bin:/bin','LC_ALL':'C','HOME':str(d/'home'),'XDG_CACHE_HOME':str(d/'cache'),'TMPDIR':str(d/'tmp'),
         'BLOOD_ROOT':str(args.blood_source),'BLOOD_OFFLINE':'1','BLOOD_STD_STORE':'0','BLOOD_TOOLCHAIN':'local','BLOOD_TOOLCHAIN_AUTO':'0',
         'BLOOD_JOBS':'1','BLOOD_THREADS':'1','BLOOD_QUERY_CACHE_MB':'128','BLOOD_CACHE_DIR':str(d/'cache'),
         'BLOOD_PKG_CACHE':str(d/'pkgs'),'BLOOD_OBJ_CACHE':str(d/'objs'),'GIT_CONFIG_NOSYSTEM':'1','GIT_CONFIG_GLOBAL':'/dev/null',
         'GIT_NO_REPLACE_OBJECTS':'1','GIT_OPTIONAL_LOCKS':'0','GIT_TERMINAL_PROMPT':'0','GIT_ALLOW_PROTOCOL':'file'}
    c={'schema':1,'phase':'baseline','argv':['/usr/bin/prlimit','--as=1073741824','--',str(reader),str(root),str(d/'db'),'--instances','app.main','provide.blood'],
       'cwd':str(root),'env':env,'workspace_root':str(root),'workspace_sha256':b.cj(v.FIXTURE),'source_files':v.FIXTURE.copy(),
       'external_pkg_cache_before':{},'reader_sha256':args.reader_sha256,'adapter_patch_sha256':v.PATCH,'source_manifest_sha256':v.MANIFEST,
       'build_records':{k:'91'*32 for k in v.BUILD_RECORDS},'compiler_sha':v.PIN,'reader_path':str(reader),'request_sha256':None,'fresh_db_absent':True,
       'git_head':'ab'*20,'as_bytes':1073741824,'start_mem_floor_bytes':int(6.5*2**30),'start_disk_floor_bytes':6*2**30,'stop_mem_bytes':int(5.5*2**30),
       'stop_disk_bytes':5*2**30,'wall_limit_s':90,'start_mem_bytes':7*2**30,'start_disk_bytes':7*2**30,'bindings':{},'host_executed':False,'native_linked':False}
    r={'schema':1,'phase':'baseline','command_sha256':csha,'actual_compiler_started':True,'exit_code':0,'guard':None,'wall_s':0.4,
       'raw_sha256':rawsha,'raw_bytes':100,'stderr_sha256':'01'*32,'progress_sha256':'02'*32,'source_unchanged':True,
       'source_files_after':v.FIXTURE.copy(),'external_pkg_cache_unchanged':True,'external_pkg_cache_after':{},'tool_pins_unchanged':True,
       'reader_sha256':args.reader_sha256,'adapter_patch_sha256':v.PATCH,'source_manifest_sha256':v.MANIFEST,'request_sha256':None,
       'workspace_sha256':b.cj(v.FIXTURE),'transport_accepted':True,'transport_refusals':[],'independent_semantic_gate_supplied':False,
       'prior_independent_gate_supplied':False,'host_executed':False,'native_linked':False,'app_conversion_claim':False}
    def shape(x,y):v.canonical_run_input(x,y,'baseline',args,d,rawsha,csha,rsha,bindings={})
    shape(c,r)
    for name,mut in [
       ('unchecked_exit',lambda x,y:y.update(exit_code=1)),('not_started',lambda x,y:y.update(actual_compiler_started=False)),
       ('guard',lambda x,y:y.update(guard='wall_guard')),('wrong_reader',lambda x,y:y.update(reader_sha256='00'*32)),
       ('wrong_manifest',lambda x,y:x.update(source_manifest_sha256='00'*32)),('wrong_command',lambda x,y:y.update(command_sha256='00'*32)),
       ('wrong_raw',lambda x,y:y.update(raw_sha256='00'*32)),('wrong_scope',lambda x,y:x['argv'].__setitem__(-3,'--batch')),
       ('network_env',lambda x,y:x['env'].update(BLOOD_OFFLINE='0')),('undeclared_extra_env',lambda x,y:x['env'].update(HTTP_PROXY='unit-test')),
       ('weakened_guard',lambda x,y:x.update(stop_mem_bytes=0)),('below_preflight',lambda x,y:x.update(start_mem_bytes=0)),
       ('nonfinite_duration',lambda x,y:y.update(wall_s=float('inf'))),('bool_exit',lambda x,y:y.update(exit_code=False)),
       ('host_claim',lambda x,y:y.update(host_executed=True)),('native_claim',lambda x,y:y.update(native_linked=True)),
       ('receipt_promotes_transport',lambda x,y:y.update(independent_semantic_gate_supplied=True)),
       ('source_changed',lambda x,y:y['source_files_after'].update({'provide.blood':'00'*32})),
       ('package_cache_changed',lambda x,y:y['external_pkg_cache_after'].update({'unknown':'00'*32})),
       ('missing_build_record',lambda x,y:x['build_records'].pop('check.log')),
       ('new_unreviewed_field',lambda x,y:y.update(extra_field=True)),
    ]:
        x,y=copy.deepcopy(c),copy.deepcopy(r);mut(x,y);refuse(name,lambda x=x,y=y:shape(x,y))
    for vals in [(0,1,True,True),(1,0,True,True),(0,0,False,True),(0,0,True,False),(True,1,True,True),(-1,1,True,True)]:
        passes,reads,source,same=vals;refuse('ledger_shape_'+repr(vals),lambda:v.replay.close_ledger({'close_passes':passes,'close_reads':reads,'same_capture':same},source))
    v.replay.close_ledger({'close_passes':0,'close_reads':0,'same_capture':True},True)
    v.replay.close_ledger({'close_passes':1,'close_reads':3,'same_capture':True},True)
    out={'schema':'focused-portable-data-only-controls-v1','historical_prior_data_self_parity':True,'prior_actual_raw_sha256':a.semantic_prior_report_sha256,
         'prior_independent_gate_sha256':a.semantic_prior_gate_sha256,'synthetic_receipt_shape_unit_control':True,'negative_controls':len(controls),
         'controls':controls,'synthetic_actual_phase_receipts_written':False,'new_actual_portable_phase_proof_issued':False,'compiler_invoked':False}
    print('portable controls',b.write(a.out,out),len(controls))
if __name__=='__main__':main()
