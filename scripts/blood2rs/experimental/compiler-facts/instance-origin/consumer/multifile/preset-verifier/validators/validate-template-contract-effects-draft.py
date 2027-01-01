#!/usr/bin/env python3
"""Additional graph-scope check for the combined, uncompiled draft."""
import argparse,importlib.util,json
from pathlib import Path
def module(name,fn):
    q=importlib.util.spec_from_file_location(name,Path(__file__).with_name(fn));m=importlib.util.module_from_spec(q);q.loader.exec_module(m);return m
tc=module("tc","validate-template-contract-draft.py")
ef=module("ef","validate-effects-draft.py")
def validate(r,src):
    stats=tc.validate(r)
    # Existing effects validator enforces unchanged public typed/checked table scope.
    ef.validate(r,src)
    n=0
    for t in r["open_template_proofs"]:
        for k in ("fallible_terms","closure_graphs","closure_makes","spliced_call_sites"):
            tc.need(isinstance(t.get(k),list),"missing open-template effects")
            for row in t[k]:
                o=row["origin"]
                tc.need((o["file"],o["caller"],o["body"],o["phase"])==(t["file"],t["caller"],t["body"],"template_checked"),"open-template effect mixed with closed graph")
                want={"root":"complete_open_template_access","closure":"nested_facts_unavailable","capture_facts":"retained_snapshot_not_executable"}
                tc.need(o["graph_kind"] in want and o["ownership"]==want[o["graph_kind"]],"false effect ownership")
                if o["graph_kind"]=="root":tc.need(o["graph_index"] is None,"root carries nested index")
                else:tc.need(tc.word(o["graph_index"]),"nested graph index absent")
                n+=1
    return {**stats,"open_template_effect_rows":n}
if __name__=="__main__":
    p=argparse.ArgumentParser();p.add_argument("report",type=Path);p.add_argument("source",type=Path)
    a=p.parse_args();print(json.dumps(validate(json.loads(a.report.read_text()),a.source.read_bytes()),sort_keys=True))
