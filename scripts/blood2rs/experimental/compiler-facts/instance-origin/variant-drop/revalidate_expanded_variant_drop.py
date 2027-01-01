"""Separate revalidation of actual refused Plain variant materialized leaves."""
import argparse,copy,collections,sys
from pathlib import Path
import baseline_core as b
import plain_variant_drop_gate as variant
import origin_gate as v
import expanded_syntax
need=b.need
def main():
    ap=argparse.ArgumentParser(description=__doc__)
    for n in ('prior-gate','raw','compiler-source','validator-dir','old-compiler-source','source-root','plan','projection','source-syntax-manifest','syntax-reader','out'):ap.add_argument('--'+n,type=Path,required=True)
    for n in ('prior-gate-sha','raw-sha','plan-sha','projection-sha','source-syntax-manifest-sha'):ap.add_argument('--'+n,required=True)
    a=ap.parse_args();res=b.guard(a.out.parent);prior=b.decode(b.pinned(a.prior_gate,a.prior_gate_sha));report=b.decode(b.pinned(a.raw,a.raw_sha));proj=b.decode(b.pinned(a.projection,a.projection_sha));b.pinned(a.plan,a.plan_sha)
    need(prior['schema']=='origin-proof-expanded-capture-independent-actual-v1' and prior['actual']['stdout_sha256']==a.raw_sha and prior['actual']['actual_clean_static_compiler_exit'] is True and prior['projection_sha256']==a.projection_sha and prior['plan_sha256']==a.plan_sha and prior['source']['reviewed_candidate_patch_sha256']=='f2e31c466e6e8fe9d10251a89f1138aec5fa26e9d094b980203dada6ee5765c2' and prior['source']['reviewed_source_manifest_sha256']=='c882661c15092a1cee8d161537ef594e6a3b30b35e7eabd5b1bdc5c9ef4de692' and not prior['host_executed'] and not prior['native_linked'] and not prior['complete_application_conversion_claim'],'prior actual expanded receipt differs')
    need(b.workspace_digest(a.source_root)==proj['workspace_sha256'],'exact prior actual source workspace differs')
    src=b.selected_sources(report,a.source_root)
    anchors,syntax=expanded_syntax.anchors(a.source_syntax_manifest,a.source_syntax_manifest_sha,a.syntax_reader,a.source_root,proj,a.projection_sha,a.plan_sha)
    need(b.eq(syntax,prior['actual_source_anchor_crosswalk']),'actual prior source anchors differ')
    source=variant.materialization_pin(a.compiler_source);raws={b.product(r):r for r in report['instances']}
    links={b.product(r):r for r in report['link_products']};data=copy.deepcopy(prior['data_gate']);rows=data['rows']
    need(len(raws)==len(rows)==len(report['instances']) and set(raws)=={b.product(r) for r in rows},'actual expanded receipt identities differ')
    for r in rows:
        q=raws[b.product(r)];need(r['producer_status']==q['status'] and r['reason']==q['reason'] and r['caller']==q['caller'] and r['file']==q['file'],'actual prior row identity differs')
    Gate=variant.variant_gate_type(v.Gate,a.compiler_source);g=Gate(a.validator_dir,a.old_compiler_source,expanded_anchors=anchors)
    recovered=[];kinds=collections.Counter(data['checked_plain_analysis_kind_counts'])
    for r in rows:
        if r['independent_plain_refusal']!='unsupported Plain detached projection':continue
        q=raws[b.product(r)];need(q['status']=='checked_plain' and r['independent_plain_proof'] is None,'unrelated proof refusal')
        proof=g.plain(q,src[q['file']],links[b.product(q)],True)
        proof['source_anchor_receipt']=v.anchor_check(q,q['plain_proof'],src[q['file']],anchors)
        d=proof['graph']['detached_variant_drop_only_receipt'];need(d['actual_pairs'] and all(not x['eligible_as_source_parent_proof'] for x in d['actual_pairs']),'exact variant receipt absent')
        recovered.append({'caller':r['caller'],'id_hi':r['id_hi'],'id_lo':r['id_lo'],'unit_id':r['unit_id'],'prior_refusal':r['independent_plain_refusal'],'actual_variant_drop_only_proof':d})
        r['independent_plain_proof']=proof;r['independent_plain_refusal']=None;kinds[proof['actual_plain_analysis_kind']]+=1
    need(recovered,'no actual prior detached variant refusal resolved')
    n=len(recovered);data['checked_plain_independent_count']+=n;data['checked_plain_producer_only_or_refused']-=n;data['checked_plain_analysis_kind_counts']=dict(kinds)
    comp=copy.deepcopy(prior['comparison']);need(comp['extra_actual_products_beyond_plan']==0 and comp['planned_products_still_outside_actual_capture']==0 and comp['planned_products_actually_captured']==len(rows),'actual prior plan complete coverage required')
    comp['planned_products_independently_checked']+=n;comp['planned_products_captured_but_proof_unresolved']-=n
    note={'schema':'plain-materialized-variant-drop-only-revalidation-v1','prior_expanded_independent_gate_sha256':a.prior_gate_sha,'prior_refusal_preserved':True,'unchanged_prior_rows':len(rows)-n,'actual_recovered_rows':recovered,'source_evidence':source,'new_gate_sha256':b.sha_file(Path(variant.__file__)),'old_closed_gate_unchanged':True,'new_packed_cfg_and_full_facts_verified':True,'parent_inferred':False,'compiler_invoked':False}
    out=dict(prior,data_gate=data,comparison=comp,revalidation=note,resource_before=res,resource_after=b.guard(a.out.parent))
    need(b.sha_file(a.raw)==a.raw_sha and b.sha_file(a.prior_gate)==a.prior_gate_sha,'immutable actual raw or prior gate changed')
    print('actual separate expanded variant drop-only receipt',b.write(a.out,out))
if __name__=='__main__':
    try:main()
    except (ValueError,KeyError,TypeError,IndexError,AssertionError,OSError) as exc:print('REFUSED:',exc,file=sys.stderr);raise SystemExit(2)
