"""Separate stronger Plain Pack gate. Does not alter the old strict Instance gate."""
import exact_facts_offsets as offsets

def exact_gate_type(base,compiler_source):
    reviewed=offsets.source_pin(compiler_source)
    class ExactFactsGate(base):
        def plain_graph(self,p,r,src,cfg,facts,source_evidence):
            offsets.need(source_evidence is True,'exact Facts source review missing')
            g=p['place_graph'];ownership=p['ownership']
            # Full structural decode; never search a byte fragment as the
            # ownership start. Even empty release/loans/drops must be decoded.
            receipt=offsets.verify_facts(g,ownership,facts)
            prior=self.g.bind_facts_projection
            try:
                # Temporary override confined to the Plain branch. Old
                # Instance validation uses the unchanged old function.
                self.g.bind_facts_projection=lambda graph,ow,raw: receipt['ownership_span'][0] if graph is g and ow is ownership and raw==facts else offsets.verify_facts(graph,ow,raw)['ownership_span'][0]
                result=super().plain_graph(p,r,src,cfg,facts,source_evidence)
            finally:self.g.bind_facts_projection=prior
            result['exact_facts_pack_fields']=receipt
            return result
        exact_facts_source_evidence=reviewed
    return ExactFactsGate
