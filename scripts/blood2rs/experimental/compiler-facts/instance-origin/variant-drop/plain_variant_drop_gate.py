"""Narrow source-backed Plain materialized VariantField drop-only proof."""
from pathlib import Path
import collections,hashlib
import exact_facts_offsets as offsets
from exact_facts_gate import exact_gate_type
MATERIALIZATION={
 'compiler/own/plan.blood':'f74b65d09ad5c55ef6d883b3904610d89a64412a7d49d9acc0817d5f35aa5d1f',
 'compiler/own/types/materialize.blood':'241f5b5309f7d5de1c5ec1eed736396781dae6ac112bd70c8f83a75255e2e85c',
 'compiler/cfg/cfg.blood':'4079e31178f204b01e81a02a45aee343aa1be7ab45f07118da8c62a788df00f9',
}
need=offsets.need
def materialization_pin(root):
    root=Path(root);need(root.is_absolute() and root.resolve(strict=True)==root,'canonical materializer source required')
    for n,h in MATERIALIZATION.items():
        p=root/n;need(p.is_file() and not p.is_symlink() and p.resolve(strict=True)==p and hashlib.sha256(p.read_bytes()).hexdigest()==h,'materializer source drift '+n)
    return dict(MATERIALIZATION)
def uint(x,n):return type(x) is int and 0<=x<n
def drop_only_paths(g,owners,ops,wire):
    """No source parent or access proof is manufactured. Applicable solely
    to a complete Plain graph with actual appended paired VariantField leaf.
    Exact packed CFG and Facts binding are performed independently by caller.
    """
    need(g['phase']=='plain_checked' and g['facts_complete'] is True,'detached VariantField proof scope differs')
    found={t:[x for x in g[t] if x['up'] is None and x['steps']] for t in ('paths','places')}
    n=len(found['paths']);need(n>0 and len(found['places'])==n,'unpaired materialized Plain variant suffix')
    starts={t:len(g[t])-n for t in found};ids={t:set(range(starts[t],len(g[t]))) for t in found}
    need(any(s['kind']=='variant_field' for x in found['paths'] for s in x['steps']),'no detached variant row')
    for t in found:
        need([x['id'] for x in found[t]]==list(range(starts[t],len(g[t]))),'not an exact trailing materializer suffix')
        for x in found[t]:
            need(x['root_kind']=='local' and uint(x['root_id'],g['local_count']) and all(s['kind'] in ('field','variant_field') for s in x['steps']),'unsupported detached projection remains refused')
            wire.steps(x['steps'],t=='paths',g['temp_count'])
            prefix=[z['id'] for z in g[t] if (z['root_kind'],z['root_id'],z['steps'])==(x['root_kind'],x['root_id'],x['steps'][:-1])]
            eq=[z['id'] for z in g[t] if (z['root_kind'],z['root_id'],z['steps'])==(x['root_kind'],x['root_id'],x['steps'])]
            need(len(prefix)==1 and prefix[0]<starts[t] and eq==[x['id']],'ambiguous same-root existing prefix')
        need(all(x['up'] not in ids[t] for x in g[t]),'detached row used as actual source parent')
    drops_by=collections.defaultdict(list)
    for d in owners['drops']:
        need(uint(d['place'],g['place_count']),'actual drop outside graph')
        wire.wire_point(d['at'],g['op_count'],g['block_count']);drops_by[d['place']].append(d)
    receipts=[]
    for q,p in zip(found['paths'],found['places']):
        need(p['path_id']==q['id'] and uint(p['type_id'],g['type_count']) and (p['root_kind'],p['root_id'],wire.erase(p['steps']))==(q['root_kind'],q['root_id'],q['steps']),'detached path/place actual erasure/type differs')
        need(sum(x['path_id']==q['id'] for x in g['places'])==1,'detached path not uniquely paired')
        ds=drops_by[p['id']]
        if any(s['kind']=='variant_field' for s in p['steps']):need(bool(ds),'detached variant lacks actual drop-only receipt')
        need(len(ds)==len({d['at'] for d in ds}),'duplicate detached actual drop point')
        receipts.append({'place':p['id'],'path':q['id'],'root_kind':p['root_kind'],'root_id':p['root_id'],'actual_steps':p['steps'],'actual_drops':ds,'up':None,'eligible_as_source_parent_proof':False})
    need(all(x['path_id'] not in ids['paths'] for x in g['places'][:starts['places']]),'earlier syntactic place points into detached suffix')
    need(all(x['place'] not in ids['places'] for x in g['uses']) and all(x['target_place'] not in ids['places'] for x in g['transfers']) and all(a.get('place') not in ids['places'] for o in ops for a in o['args']),'detached variant projection used by actual source op')
    need(all(x['holder'] not in ids['places'] and not any(y in ids['places'] for y in x['lenders']) for x in owners['loans']),'detached variant projection used by actual loan')
    return ids,receipts
def variant_gate_type(base,compiler_source):
    source=materialization_pin(compiler_source);Exact=exact_gate_type(base,compiler_source)
    class VariantGate(Exact):
        def plain_detached(self,g,owners,ops):
            if not any(s['kind']=='variant_field' for x in g['paths'] if x['up'] is None for s in x['steps']):
                return super().plain_detached(g,owners,ops)
            ids,recs=drop_only_paths(g,owners,ops,self.g)
            self.active_materialized_variant_receipt=recs
            return ids
        def plain_graph(self,p,r,src,cfg,facts,source_evidence):
            self.active_materialized_variant_receipt=None
            result=super().plain_graph(p,r,src,cfg,facts,source_evidence)
            recs=self.active_materialized_variant_receipt
            if recs is not None:
                need(result['packed_nontrivial_projection_bound'] is True and result['packed_nonempty_cfg_rows_bound'] is True and result['packed_nonempty_ownership_rows_bound'] is True and len(recs)==result['detached_paths']==result['detached_places'],'complete exact packed graph binding missing')
                result['detached_variant_drop_only_receipt']={'actual_pairs':recs,'materialization_source_sha256':source,'packed_cfg_sha256':p['cfg_sha256'],'packed_facts_sha256':p['facts_sha256'],'parent_inferred':False}
            return result
    return VariantGate
