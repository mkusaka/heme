#!/usr/bin/env python3
"""Strict sidecar shape tests; old actual reports replayed, no new proof invented."""
import importlib.util
import sys
from pathlib import Path
import copy

spec=importlib.util.spec_from_file_location("new",Path(__file__).with_name("run-v2.3-value-batch.py"))
n=importlib.util.module_from_spec(spec);spec.loader.exec_module(n)
old=Path(sys.argv[1]).resolve(strict=True)
root=Path(sys.argv[2]).resolve(strict=True)
m=n.parse_json((old/"reports.json").read_bytes())
r=next(x for x in m["files"] if x["relative"]=="src/search/matcher.blood")
name=r["relative"]
with (old/"batch.stdout.jsonl").open("rb") as stream:
    raw=next(v for k,t,v in n.decode_stream(stream,[x["relative"] for x in m["files"]]) if k==name and t=="facts")
data=(root/name).read_bytes()
caller="switchblade.match_class_is_contiguous"
assert len([x for x in raw["expressions"] if x["caller"]==caller and x["phase"]=="typed"])==14
assert not any(x["caller"]==caller for x in raw["checked_bodies"])
assert "value_checked_bodies" not in raw

def validate(value):
    n.validate_facts(value,root,name,data,m["workspace_sha256"],m["exporter_sha256"],m["adapter_patch_sha256"])

def refuses(label,fn):
    try:fn()
    except ValueError:
        print("PASS refusal:",label);return
    raise AssertionError("accepted invalid "+label)

refuses("old v2.2 raw cannot be interpreted as ValueBody-aware proof",lambda:validate(copy.deepcopy(raw)))
for bad,label in [(None,"null provenance"),([caller,caller],"duplicate receipt"),([42],"invalid receipt type"),
                  ([caller],"typed-only target hallucinated as checked"),(["absent.fn"],"absent function receipt")]:
    x=copy.deepcopy(raw);x["value_checked_bodies"]=bad;x["access_body_kinds"]=[]
    refuses(label,lambda:validate(x))

# Unit-only compatibility shape: empty provenance does not promote any old
# typed row. This object is NOT written or presented as a real reader output.
x=copy.deepcopy(raw);x["value_checked_bodies"]=[];x["access_body_kinds"]=[]
validate(x)
assert not any(r["caller"]==caller for r in x["checked_bodies"])
print("PASS empty receipt does not manufacture checked bodies (unit only)")
# Unit-only contradictory checked declaration/receipt shape.
checked=next(d["caller"] for d in raw["declarations"]
             if d["phase"]=="checked" and any(b["caller"]==d["caller"] for b in raw["checked_bodies"]))
def observation(who):
    # Synthetic shape only, never a real compiler classification.
    return {"file":name,"caller":who,"body":who+"#cfg","id_hi":1,"id_lo":1,
            "kind":"value","identity_match":True,"facts_complete":True}
x=copy.deepcopy(raw);x["value_checked_bodies"]=[checked];x["access_body_kinds"]=[observation(checked)]
x["declarations"]=[d for d in x["declarations"] if not (d["caller"]==checked and d["phase"]=="checked")]
refuses("receipt without actual checked declaration",lambda:validate(x))
x=copy.deepcopy(raw);x["value_checked_bodies"]=[checked];x["access_body_kinds"]=[observation(checked)]
x["checked_bodies"].append(copy.deepcopy(next(b for b in x["checked_bodies"] if b["caller"]==checked)))
refuses("receipt with duplicate checked body",lambda:validate(x))


x=copy.deepcopy(raw);x["value_checked_bodies"]=[];x["access_body_kinds"]=[observation(caller)]
refuses("complete actual Value observation without receipt",lambda:validate(x))
x=copy.deepcopy(raw);x["value_checked_bodies"]=[checked];x["access_body_kinds"]=[observation(checked)]
x["access_body_kinds"][0]["facts_complete"]=False
refuses("incomplete Value observation cannot support receipt",lambda:validate(x))
x=copy.deepcopy(raw);x["value_checked_bodies"]=[checked];x["access_body_kinds"]=[observation(checked)]
x["access_body_kinds"].append({**observation(checked),"kind":"solved_concrete"})
refuses("contradictory AccessUnit discriminant",lambda:validate(x))
