#!/usr/bin/env python3
"""Separate exact source-backed revalidation of a Lifted blank *key*.
A blank lifted CanonInstKey is not a Plain origin and must retain actual
specialization memo and parent request. No ordinary proof gate is weakened.
"""
from pathlib import Path
import argparse,copy,sys
import verify_r3b_report as r
b=r.b;need=b.need
SOURCE_PINS={
'compiler/link/instances.blood':'2beb1b8edcc794694105ef4f45c8e8680f8a2393c84ac29337783a463e9e97eb',
'compiler/ir/sig.blood':'6f94123f110be2c42a7fe0b7c152c63fc2d9965635a538496e56f0fa2a500657',
'compiler/ir/hash.blood':'5ff868d5fc1d05483c26093e538fc67a82ba3cfa58975ca5c78ac027fb79b953',
'compiler/query/stage_inst.blood':r.source.CHANGED[r.source.STAGE],
}
FIRST_REASON='special actual nonplain request identity differs'
def source_pin(root):
    src={k:b.pinned(root/k,h).decode()for k,h in SOURCE_PINS.items()}
    key=r.source.old.function_text(src['compiler/link/instances.blood'],'CanonInstKey.is_plain')
    need('def: _' in key and 'op is .None && nodes.len() == 0 && defs.len() == 0' in key and 'args.len() == 0 && impls.len() == 0 && bounds.len() == 0' in key,'actual CanonInstKey blank-key semantics differs')
    inst=r.source.old.function_text(src['compiler/link/instances.blood'],'inst_hash_canonical')
    need('if c.is_plain() { blood.DefSubject.id(c.def) }' in inst,'actual blank key derives from its own subject')
    ids=r.source.old.function_text(src['compiler/ir/sig.blood'],'DefSubject.id')
    need('DefSubject.Lifted { parent, ordinal }' in ids and '"literal-callback"' in ids and 'derived_def_hash(parent' in ids,'actual Lifted subject id derivation absent')
    stage=src['compiler/query/stage_inst.blood']
    m0=stage.index('\nfn inst_memo_of(raw: [u8]) -> blood_core.ContentDigest {');m1=stage.index('\n}',m0)+2;memo=stage[m0:m1]
    need('priv const INSTANCE_DOMAIN: str = "b2.query.instance.v6"' in stage and 'blood_core.digest(INSTANCE_DOMAIN, raw)' in memo,'actual instance request memo domain absent')
    req=r.source.old.function_text(stage,'exporter_lifted_parameter_matches')
    need(all(x in req for x in ('key.specialization??return false','inst_memo_of(raw)!=memo','blood_core.packed(req.key)!=blood_core.packed(special.analysis.request_key)','cb.parent_id!=r.parent_id','cb.ordinal!=r.ordinal','cb.target!=r.target')),'actual lifted request/parent/target memo matching source differs')
    return dict(SOURCE_PINS)
def lifted_blank_common(row,p,src,gate,link,kind,body,generated):
    # This narrow revalidation is limited to the observed empty-key Lifted
    # class; it cannot make an ordinary nonplain requirement optional.
    need(kind=='lifted' and generated is True,'blank lifted repair only applies to generated callback graph')
    cap=row['capture_observation'];o=row['observed_origin'];k=p['request_key'];slot=(row['id_hi'],row['id_lo'])
    need(p['facts_complete'] is True and b.hash64(p['source_def_hash']) and (p['source_hi'],p['source_lo'])==slot==(cap['source_hi'],cap['source_lo']) and p['source_def_hash']==cap['source_def_hash'],'actual lifted source owner/hash differs')
    need(cap['lifted'] is True and cap['reason']=='capture_lifted' and cap['access_kind']=='missing' and cap['access_checked_unit_sha256'] is None and cap['request_op'] is None and o['kind']=='lifted' and o['key'] is None and p['origin_key'] is None,'actual Lifted class/capture/origin differs')
    need(type(row['specialization']) is str and b.hash64(row['specialization']) and k['canonical_id']==row['unit_id'] and k['is_plain'] is True and cap['request_plain'] is True and k['op'] is None and k['type_count']==0 and not k['args'] and not k['defs'] and not k['impls'] and not k['bounds'],'actual lifted blank key and distinct request memo must both be present')
    sub=k['def'];need(sub['kind']=='lifted' and sub['parent']==o['parent'] and sub['ordinal']==o['ordinal'] and sub['hi'] is sub['lo'] is None and sub['hash']==row['unit_id'],'actual Lifted subject is not ordinary definition/Plain origin')
    gate.key_diag(k);r.special.env(p,gate)
    need(b.eq(p['calls'],link['calls']) and link['calls_status']=='ready' and gate.calls_hash(p['calls'])==link['calls_sha256'],'actual lifted Link Calls differs')
    return r.graph.verify_projection(p,row,src,gate,phase='lifted_checked',body=body,generated=True,authored_span=None)
def revalidate(a):
    source=source_pin(a.compiler_source);prior=b.decode(b.pinned(a.prior,a.prior_sha));new=b.decode(b.pinned(a.raw,a.raw_sha));old=b.decode(b.pinned(a.r1_raw,a.r1_raw_sha))
    need(prior['schema']=='r3b-special-origin-independent-actual-v1' and prior['scope']=='full' and prior['actual']['stdout_sha256']==a.raw_sha and prior['actual']['actual_clean_static_compiler_exit'] is True and prior['prior_actual_r1_report_sha256']==a.r1_raw_sha and prior['source']['new_patch_sha256']==r.source.PATCH and prior['source']['new_manifest_sha256']==r.source.MANIFEST and prior['host_executed'] is prior['native_linked'] is False,'prior actual full receipt does not bind exact source/raw')
    need(b.sha_file(a.elf)==prior['build']['candidate_exporter_sha256'] and prior['build']['actual_build_exit_zero'] is True,'actual reviewed compiled candidate unavailable')
    for f,h in prior['source']['wire_source_evidence'].items():b.pinned(a.compiler_source/f,h)
    data=copy.deepcopy(prior['data_gate']);ref=data['new_independent_proof_refusals'];need(len(ref)==1 and ref[0]['reason']==FIRST_REASON and ref[0]['status']=='checked_lifted','not exact prior actual blank-lifted refusal')
    rows={b.product(z):z for z in new['instances']};oldrows={b.product(z):z for z in old['instances']};pr={b.product(z):z for z in data['rows']};links={b.product(z):z for z in new['link_products']}
    need(set(rows)==set(oldrows)==set(pr) and len(rows)==len(new['instances'])==data['actual_new_selected_rows'] and new['entry']==old['entry'],'actual prior/new selected identity differs')
    for k,z in rows.items():need(pr[k]['producer_status']==z['status'] and pr[k]['producer_reason']==z['reason'] and pr[k]['caller']==z['caller'] and pr[k]['file']==z['file'],'actual prior row identity/status differs')
    found=[k for k,z in pr.items() if z['independent_special_refusal']==FIRST_REASON]
    need(len(found)==1,'prior exact lifted refusal identity ambiguous')
    k=found[0];z=rows[k];prr=pr[k]
    need(z['status']=='checked_lifted' and prr['independent_special_proof'] is None and all(z[j]==ref[0][j]for j in ('caller','id_hi','id_lo','specialization','status')),'prior lifted refusal actual identity differs')
    src=b.selected_sources(new,a.source_root);sp=b.decode(b.pinned(a.surface_manifest,a.surface_manifest_sha))
    sur,surface_pins=r.read_surfaces([(f,x['path'],x['sha256'])for f,x in sp.items()],src);need(surface_pins==prior['prior_actual_surface_sha256'],'actual exact prior source Surface pins differ')
    gate=r.v.Gate(a.validator_dir,a.old_compiler_source)
    prefix=r.row_prefix(oldrows[k],z,gate,r.known_reasons(a.compiler_source));need(b.eq(prefix,prr['pack_boundary']) and prefix['new_r3b_suffix_exact_reconstructed'] is True,'actual lifted old/new CheckedUnit Pack boundary differs')
    p=z['lifted_proof'];r.special_schema(p,'checked_lifted',prior['source']['projected_special_schemas'])
    got=r.special.lifted(z,p,src[z['file']],gate,links[k],rows,links,sur,common_gate=lifted_blank_common)
    got['actual_blank_lifted_key']=True;got['actual_lifted_request_specialization_memo']=z['specialization'];got['plain_origin_claimed']=False
    prr['independent_special_proof']=got;prr['independent_special_refusal']=None
    counts=data['new_independently_checked_special_counts'];need(counts.get('checked_lifted',0)==0,'prior proof already accepted');counts['checked_lifted']=1
    data['new_independent_proof_refusals']=[];data['independent_total_count']+=1
    note={'schema':'actual-r3b-lifted-blank-key-source-backed-revalidation-v1','prior_independent_receipt_sha256':a.prior_sha,'prior_refusal_preserved':True,'source_evidence':source,'actual_recovered_product':{'id_hi':z['id_hi'],'id_lo':z['id_lo'],'unit_id':z['unit_id'],'specialization':z['specialization'],'caller':z['caller']},'actual_blank_key_predicate_ignores_subject':True,'actual_Lifted_subject_hash_recomputed':True,'actual_distinct_request_memo_recomputed':True,'actual_new_special_pack_unchanged':True,'unrelated_rows_preserved':len(rows)-1,'old_ordinary_or_other_special_gate_unchanged':True,'no_Plain_origin_relabel':True,'no_compiler_invoked':True}
    need(b.sha_file(a.prior)==a.prior_sha and b.sha_file(a.raw)==a.raw_sha,'immutable original actual evidence drift')
    out=dict(prior,data_gate=data,revalidation=note,resource_after=b.guard(a.out.parent))
    print('actual separate lifted-key revalidation',b.write(a.out,out),'accepted',data['independent_total_count'])
def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('compiler-source','prior','raw','r1-raw','source-root','surface-manifest','validator-dir','old-compiler-source','elf','out'):p.add_argument('--'+n,type=Path,required=True)
    for n in ('prior-sha','raw-sha','r1-raw-sha','surface-manifest-sha'):p.add_argument('--'+n,required=True)
    revalidate(p.parse_args())
if __name__=='__main__':
    try:main()
    except (ValueError,TypeError,KeyError,IndexError,AssertionError,OSError)as e:print('REFUSED:',e,file=sys.stderr);raise SystemExit(2)
