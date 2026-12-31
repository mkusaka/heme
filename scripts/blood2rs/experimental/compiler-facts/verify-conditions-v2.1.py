#!/usr/bin/env python3
"""Gate a future branch-condition reader against the actual verified v2 outputs.

Inventory mode inspects only the actual baseline; it does not claim a new
compiler result. Comparison mode requires actual candidate reports (no synthetic
condition rows) and verifies old graph/use facts remain unchanged.
"""
from __future__ import annotations
import argparse,json
from collections import Counter,defaultdict
from pathlib import Path

NAMES=("spring-tests","spring-prod")
EXPECTED={"spring-tests":Counter({"and":7,"is":4}),
          "spring-prod":Counter({"and":12,"or":6,"is":1})}

def read_pair(root,name):
    return (json.loads((root/name/"facts.json").read_bytes()),
            json.loads((root/name/"syntax.json").read_bytes()))

def inventory(report,syntax):
    # Source spans and compiler caller/expr IDs originate in actual reports.
    syntax_by=defaultdict(set)
    for r in syntax["expressions"]:
        kind={"&&":"and","||":"or"}.get(r.get("text")) if r["kind"]=="binary" else ("is" if r["kind"]=="is" else None)
        if kind: syntax_by[(r["start"],r["end"])].add(kind)
    groups=defaultdict(list)
    for r in report["expressions"]:
        if r["phase"]=="typed":
            groups[(r["caller"],r["start"],r["end"])].append(r)
    expected=[]
    for (caller,a,b),rows in sorted(groups.items()):
        if any(r["kind"]=="expression_value" and r["status"]=="exact" for r in rows):
            continue
        kinds=syntax_by[(a,b)]
        if len(kinds)==1:
            expected.append({"caller":caller,"start":a,"end":b,"kind":next(iter(kinds)),
                             "expr_ids":sorted({r["expr_id"] for r in rows})})
    return expected

def canonical_rows(rows):
    return Counter(json.dumps(r,sort_keys=True,separators=(",",":"),ensure_ascii=False) for r in rows)

def compare(old,old_s,new,new_s,expected):
    errors=[]
    def require(ok,why):
        if not ok:errors.append(why)
    require(new.get("schema_revision")==1 and isinstance(new.get("conditions"),list),"not a v2.1 condition report")
    for field in ("version","schema","compiler_sha","source_file","source_sha256","workspace_sha256"):
        require(old.get(field)==new.get(field),f"identity changed: {field}")
    # Observation patch must not perturb existing executable/ownership facts.
    for field in ("calls","bodies","checked_bodies","expressions","references","declarations"):
        left,right=canonical_rows(old[field]),canonical_rows(new[field])
        require(left==right,f"{field} changed: old-only {sum((left-right).values())}, new-only {sum((right-left).values())}")
    conditions=defaultdict(list)
    for r in new.get("conditions",[]):
        require(r.get("materialized") is False and r.get("value_id") is None,"branch fact fabricated materialized value")
        require(r.get("type_origin") in ("checker_bool_materialization_rule","checker_dead_first_value"),f"unobserved rule {r.get('type_origin')}")
        conditions[(r["caller"],r["start"],r["end"],r["kind"])].append(r)
    missing=[]
    for item in expected:
        key=(item["caller"],item["start"],item["end"],item["kind"])
        matches=[r for r in conditions[key] if r["expr_id"] in item["expr_ids"] and r["status"]=="branch_checked"
                 and r["result_ty"]=="bool" and r.get("type_origin")=="checker_bool_materialization_rule"
                 and r.get("continues_on_true")== (item["kind"]!="or")]
        if not matches:missing.append(item)
    require(not missing,f"{len(missing)} baseline condition locations lack actual checked branch result")
    old_unsupported={(r["id"],r["start"],r["end"]) for r in old_s["expressions"] if r["kind"]=="unsupported"}
    new_at=defaultdict(set)
    for r in new_s["expressions"]:new_at[(r["id"],r["start"],r["end"])].add(r["kind"])
    projected={k for k in old_unsupported if new_at[k].intersection({"loop","continue","assert","tail_loop","recur"})}
    require(projected==old_unsupported,f"{len(old_unsupported-projected)} prior loop/continue/assert source locations remain unprojected")
    return {"candidate_conditions":len(new.get("conditions",[])),"covered_expected":len(expected)-len(missing),
            "missing":missing,"old_unsupported":len(old_unsupported),"new_projected":len(projected),"gate_errors":errors}

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--baseline",type=Path,required=True)
    p.add_argument("--candidate",type=Path)
    a=p.parse_args()
    result={}
    fail=False
    for name in NAMES:
        old,old_s=read_pair(a.baseline,name)
        items=inventory(old,old_s)
        observed=Counter(r["kind"] for r in items)
        if observed!=EXPECTED[name]:
            raise SystemExit(f"baseline unexpected coverage: {name}: {observed}, expected {EXPECTED[name]}")
        r={"baseline_missing":dict(observed),"expected_source_locations":items}
        if a.candidate is not None:
            r.update(compare(old,old_s,*read_pair(a.candidate,name),items))
            fail |= bool(r["gate_errors"])
        result[name]=r
    print(json.dumps({"mode":"actual_candidate_comparison" if a.candidate else "actual_baseline_inventory_only",
                      "results":result},ensure_ascii=False,indent=2))
    raise SystemExit(1 if fail else 0)

if __name__=="__main__":
    main()
