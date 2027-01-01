#!/usr/bin/env python3
"""Reconstruct exact original declaration masks and authored 265 assertions.
Source-only: no Blood/Rust build, app, test or host execution. The reviewed
source plan pins the original byte anchors; unused appended anchors are a
separate historical fixture revision, not an edit to original source.
"""
from pathlib import Path
import argparse,hashlib,json,os,sys
import baseline_core as b
from trusted_git import git
from authored_cases import test_source
HERE=Path(__file__).resolve().parent
SW='2398cb866bc79787ecbebb255540b96c3591e1c4'
GIT='356db14e102d68a1a37d8a1ac577dfd678d45d46e92f468bef8b7154e7bfdc60'
PLAN='22af07c9cf11d739206255a4efead1b68231f5eb788faac22e7fd0871e6fa58e'
ANCHORED='50e9c6f388d3974157e17583dddb1630b9dad6b81406fbef607f22d9f229d063'
CASES='8dc8b7b302870535938d324fad38c3bfb0f404bd44950aee6d5ef230cf716042'
REFUSAL='4adc6a12d85974fecd58829561d41601ae0ab8cd23abf866c48717c308bf185c'
TEST='app/cli_onboarding_probe_tests.blood'
need=b.need
def plans():
    base=b.decode(b.pinned(HERE/'base-source-plan.json',PLAN));anchored=b.decode(b.pinned(HERE/'anchored-source-plan.json',ANCHORED));cases=b.decode(b.pinned(HERE/'onboarding-cases.json',CASES))
    need(base['Switchblade']==anchored['Switchblade']==SW and base['Blood']==anchored['Blood']==b.COMPILER and base['shared_cases_sha256']==anchored['shared_cases_sha256']==CASES and cases['assertion_count']==265 and cases['actual_default_DAG_count']==53 and len(cases['actual_source_four_assigned_fields'])==4,'exact source/case pins differ')
    for m in (base,anchored):need(len(m['all_source_files'])==692 and b.cj(m['all_source_files'])==m['intended_workspace_sha256']and m['source_only']is True and m['std_materialized']is False and m['compiler_or_test_executed']is m['host_executed']is False,'exact source plan inventory mismatch')
    return base,anchored,cases
def ordered_cases(cases):
    names=[x['field']for x in cases['actual_default_DAG']]
    need(len(names)==len(set(names))==53 and set(names)==set(cases['expected_initial_defaults']),'exact source default DAG field order differs')
    defaults={f:cases['expected_initial_defaults'][f]for f in names}
    need(all(x['expected']==defaults[x['field']]for x in cases['actual_default_DAG']),'default source DAG/expected values mismatch')
    pages=[{'page':p['page'],'expected_after':{f:p['expected_after'][f]for f in names}}for p in cases['page_cases']]
    need([p['page']for p in pages]==[0,1,2,18446744073709551615],'exact original page test set differs')
    for p in pages:
        d=p['expected_after'];m=p['page'];changed={k for k in names if defaults[k]!=d[k]}
        expected={'onboarding','has_explicit_mode','initial_mode'}|({'onboarding_step'}if m>1 else set())
        need(changed==expected and d['onboarding']['value']is d['has_explicit_mode']['value']is True and d['initial_mode']['value']=='Onboarding'and d['onboarding_step']['value']==max(m-1,0),'expected authored case changed')
    return defaults,pages
def fixture_bytes(a,base,anchored,cases,*,use_anchors):
    need(a.git_sha==GIT and b.sha_file(a.git)==GIT,'exact read-only Git executable differs')
    need(git(a,a.switchblade,'rev-parse','HEAD').decode().strip()==SW and git(a,a.blood,'rev-parse','HEAD').decode().strip()==b.COMPILER,'pinned Git source revisions differ')
    defaults,pages=ordered_cases(cases);test,sites,names=test_source(defaults,pages)
    need(b.sha(test)==base['authored_test_sha256']==anchored['authored_test_sha256'] and sites==base['authored_assertion_and_mut_call_spans']==anchored['authored_assertion_and_mut_call_spans'] and names==base['authored_test_names']==anchored['authored_test_names']==cases['authored_test_names'],'reconstructed original authored tests/source spans differ')
    bs={}
    for name,row in base['exact_original_files'].items():
        src=git(a,a.switchblade,'cat-file','blob',SW+':'+b.u(row['original_file']))
        need(b.sha(src)==row['original_sha256']and len(src)==row['original_source_bytes']and b.sha(src[:row['actual_namespace_prefix_end']])==row['namespace_prefix_sha256'],'actual exact original source bytes differ')
        prefix=row['actual_namespace_prefix_end'];data=bytearray(x if x in (10,13)else 32 for x in src);data[:prefix]=src[:prefix];prev=prefix
        for z in sorted(row['preserved_exact_items'],key=lambda z:z['actual_item_anchor']):
            lo,hi=z['actual_item_anchor'];need(prev<=lo<hi<=len(src)and b.sha(src[lo:hi])==z['original_anchor_sha256']and z['visibility_not_rewritten']is True,'actual source anchor changed')
            data[lo:hi]=src[lo:hi];prev=hi
        need(b.sha(data)==row['masked_sha256']==base['all_source_files'][name],'reconstructed source mask differs');bs[name]=bytes(data)
    bs.update({TEST:test,'workspace.blood':b'Workspace { toolchain: "0.0.28", members: ["std", "app"] }\n',
               'app/package.blood':b'Package { name: "switchblade", version: "0.1.0" }\n'})
    exact_std={}
    for line in git(a,a.blood,'ls-tree','-r','--full-tree','-z',b.COMPILER,'--','std').split(b'\0'):
        if not line:continue
        m,n=line.split(b'\t',1);mode,kind,oid=m.split(b' ');name=n.decode()
        if not name.endswith('.blood'):continue
        need(mode in (b'100644',b'100755')and kind==b'blob'and name.startswith('std/')and name not in exact_std,'unexpected official std source entry')
        raw=b.pinned(a.blood/b.u(name),base['all_source_files'][name]);need(hashlib.sha1(b'blob '+str(len(raw)).encode()+b'\0'+raw).hexdigest().encode()==oid,'official std blob identity changed')
        exact_std[name]=raw
    need(len(exact_std)==681,'exact pinned std source count differs');bs.update(exact_std)
    need({f:b.sha(raw)for f,raw in bs.items()}==base['all_source_files'],'reconstructed entire base source map differs')
    if not use_anchors:return bs
    x=b.decode(b.pinned(a.base_refusal,REFUSAL));r=anchored['anchor_revision']
    need(x['schema']=='onboarding-original-normal-all-actual-no-semantic-facts-refusal-v1'and x['accepted']is False and x['actual_original_reader_exit']==1 and x['guard']is None and x['host_executed']is False and x['source_plan_sha256']==PLAN and x['workspace_sha256']==base['intended_workspace_sha256'] and x['actual_refused_file']=='app/app_types.blood'and 'no semantic facts'in x['actual_normal_all_diagnostic'] and '0 bodies'in x['actual_normal_all_diagnostic'],'exact historical derive-only reader refusal absent')
    need(r['actual_original_normal_all_refusal_sha256']==REFUSAL and r['prior_source_plan_sha256']==PLAN and r['prior_workspace_sha256']==base['intended_workspace_sha256'] and r['original_decl_test_case_bytes_unchanged']is True and len(r['appended_unused_receipt_anchors'])==6,'exact historical appended-source proof plan differs')
    for f,z in r['appended_unused_receipt_anchors'].items():
        n='b2r_cli_onboarding_receipt_anchor_'+Path(f).stem;add=('\npriv fn '+n+'() -> u64 { 0u64 }\n').encode()
        need(z['canonical']=='switchblade.'+n and z['append_start']==len(bs[f]) and z['append_end']==len(bs[f])+len(add) and z['appended_source_sha256']==b.sha(add) and z['prior_all_source_bytes_unchanged']is True,'append-only source receipt anchor differs')
        bs[f]+=add
    need({f:b.sha(raw)for f,raw in bs.items()}==anchored['all_source_files'],'reconstructed full anchored source map differs')
    return bs
def verify_workspace(root,bs):
    need(root.is_absolute()and root.resolve(strict=True)==root and root.is_dir(),'canonical actual source workspace')
    files={}
    for base,dirs,names in os.walk(root,followlinks=False):
        d=Path(base)
        if d==root and '.git'in dirs:dirs.remove('.git')
        for n in dirs:need(not (d/n).is_symlink(),'linked source directory')
        for n in names:
            p=d/n;f=p.relative_to(root).as_posix();need(f in bs and b.pinned(p,b.sha(bs[f]))==bs[f],'actual fixture bytes differ '+f);files[f]=b.sha(bs[f])
    need(set(files)==set(bs)and len(files)==692 and b.workspace_digest(root)==b.cj(files),'actual source set missing/extra')
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('revision',choices=('base','anchored'))
    for n in ('switchblade','blood','git','base-refusal','verify-existing','workspace-out','out'):p.add_argument('--'+n,type=Path)
    p.add_argument('--git-sha',required=True);a=p.parse_args();need(all((a.switchblade,a.blood,a.git,a.out)),'explicit pinned source inputs')
    if a.revision=='anchored':need(a.base_refusal is not None,'separate historical refusal required')
    base,anchored,cases=plans();use=a.revision=='anchored';bs=fixture_bytes(a,base,anchored,cases,use_anchors=use)
    if a.verify_existing:verify_workspace(a.verify_existing,bs)
    if a.workspace_out:
        root=a.workspace_out;need(root.is_absolute()and root.parent.resolve(strict=True)==root.parent and not root.exists() and not root.is_symlink() and not any(root.is_relative_to(z)or z.is_relative_to(root)for z in (a.switchblade,a.blood,HERE)),'fresh isolated source output required')
        root.mkdir(mode=0o700)
        for f,raw in bs.items():
            path=root/b.u(f);path.parent.mkdir(parents=True,exist_ok=True)
            with path.open('xb')as o:o.write(raw)
        verify_workspace(root,bs)
    q={'schema':'onboarding-portable-source-reconstruction-v1','source_plan_sha256':ANCHORED if use else PLAN,'workspace_sha256':b.cj({f:b.sha(raw)for f,raw in bs.items()}),'source_count':len(bs),'std_source_count':681,'original_declarations_preserved':10,'appended_unused_receipt_anchors':6 if use else 0,'authored_test_count':5,'authored_assertions':265,'exact_existing_workspace_replayed':bool(a.verify_existing),'fresh_source_only_workspace_written':bool(a.workspace_out),'compiler_or_test_executed':False,'host_executed':False}
    print(b.write(a.out,q))
if __name__=='__main__':main()
