#!/usr/bin/env python3
"""Summarize and gate observed compiler-fact evidence. Never synthesize rows."""
from __future__ import annotations
import argparse, hashlib, json
from collections import Counter, defaultdict
from pathlib import Path

def compact(row,source):
    a,b=row["start"],row["end"]
    return {**{k:row.get(k) for k in ("caller","body","expr_id","phase","kind","start","end","ty",
                "expected_ty","op","status","intrinsic","callee_kind","callee","trait_name","member","args","evidence","definition")},
            "source":source[a:b].decode("utf-8")}

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--checkout",type=Path,required=True)
    p.add_argument("--report",type=Path,required=True)
    p.add_argument("--expect-sqrt",action="store_true")
    p.add_argument("--legacy-calls",type=int)
    p.add_argument("--legacy-bodies",type=int)
    a=p.parse_args()
    r=json.loads(a.report.read_bytes())
    source=(a.checkout/r["source_file"]).read_bytes()
    if hashlib.sha256(source).hexdigest()!=r["source_sha256"]:
        raise SystemExit("source hash mismatch")
    expressions=r["expressions"]
    source_values=[e for e in expressions if e["kind"]=="expression_value"]
    exact_vals=[e for e in source_values if e["status"]=="exact" and isinstance(e["ty"],str)]
    by_span=defaultdict(set)
    for e in exact_vals:
        by_span[(e["caller"],e["start"],e["end"])].add(e["ty"])
    sqrt=[compact(e,source) for e in expressions
          if e["kind"]=="intrinsic" and e.get("intrinsic")=="f32_sqrt"]
    traits=[compact(e,source) for e in expressions if e.get("callee_kind")=="trait_op"]
    function_values=[compact(e,source) for e in expressions if e["kind"] in ("function_value","const")]
    calls=[compact(e,source) for e in expressions if e["kind"]=="call"
           and e["phase"]=="checked" and any(x.get("mode") in ("mut","move") for x in (e.get("args") or []))]
    status=Counter(e["status"] for e in expressions)
    checked_uses=Counter((x.get("release"),x.get("mode")) for e in expressions if e["phase"]=="checked" for x in (e.get("args") or []))
    # A late failing gate still emits full evidence; it does not conceal rows.
    summary={"report":a.report.name,"source":r["source_file"],"source_sha256":r["source_sha256"],
             "workspace_sha256":r.get("workspace_sha256"),"compiler_sha":r.get("compiler_sha"),
             "expressions":len(expressions),"phase":dict(Counter(e["phase"] for e in expressions)),
             "kind":dict(Counter(e["kind"] for e in expressions)),"status":dict(status),
             "source_values":len(source_values),"exact_source_values":len(exact_vals),
             "unique_exact_source_spans":len(by_span),
             "contradictory_source_spans":[{"caller":q[0],"start":q[1],"end":q[2],"types":sorted(v)} for q,v in by_span.items() if len(v)>1],
             "legacy_calls":len(r["calls"]),"legacy_bodies":len(r["bodies"]),
             "checked_bodies":len(r["checked_bodies"]),"declarations":len(r["declarations"]),"references":len(r["references"]),
             "checked_use_modes":[[x,y,c] for (x,y),c in checked_uses.items()],
             "sqrt":sqrt,"trait_calls":traits,"function_or_const_values":function_values,"mut_move_calls":calls}
    errors=[]
    if a.legacy_calls is not None and len(r["calls"])!=a.legacy_calls:
        errors.append(f"legacy call count changed: expected {a.legacy_calls}")
    if a.legacy_bodies is not None and len(r["bodies"])!=a.legacy_bodies:
        errors.append(f"legacy body count changed: expected {a.legacy_bodies}")
    if a.expect_sqrt:
        matches=[x for x in sqrt if x["status"]=="exact" and x["ty"]=="f32" and x.get("args")
                 and x["args"][0]["ty"]=="f32" and x["args"][0]["mode"]=="view" and "std.f32.sqrt(" in x["source"]]
        if not matches:
            errors.append("no source-coordinate typed f32_sqrt(f32) -> f32 fact")
        if not any(x["phase"]=="checked" for x in matches):
            errors.append("no matching complete Access graph sqrt fact")
    summary["gate_errors"]=errors
    print(json.dumps(summary,ensure_ascii=False,indent=2))
    raise SystemExit(1 if errors else 0)

if __name__=="__main__":
    main()
