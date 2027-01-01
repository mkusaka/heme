#!/usr/bin/env python3
"""Account independent R3b proof shards without constructing a compiler report.

Proof-only captures are not Rust generation, runtime execution, or app readiness.
The previous R1 merger stays unchanged.
"""
from __future__ import annotations
import argparse
from collections import Counter
import json
from pathlib import Path
from plan_link_capture import PIN,canonical,decode,hash64,identity,pinned,product,require,sha
from merge_link_capture import canonical_inventory,same

PROOF_FIELDS={"checked_layer_op":"layer_proof","checked_derived_op":"derived_proof","checked_lifted":"lifted_proof"}
ORDINARY={"checked_instance","checked_plain"}
COVERAGE={"checked_instance":"independently_checked_instance","checked_plain":"independently_checked_plain",
          **{k:"independently_checked_"+k.removeprefix("checked_") for k in PROOF_FIELDS}}
UNVERIFIED="captured_not_independently_checked"
NOT_CAPTURED="not_yet_captured"

def independent_coverage(row,claim):
    status=row["status"]
    require(status==claim["producer_status"] and row["reason"]==claim["producer_reason"],"producer independent status differs")
    boundary=claim["pack_boundary"]
    require(boundary["old_prefix_preserved"] is boundary["old_r1_appended_suffix_exact_reconstructed"] is True
        and boundary["actual_old_checked_unit_prefix_sha256"]==row["r1_checked_unit_sha256"],"old checked prefix proof differs")
    if status in ORDINARY:
        require(claim["independent_special_proof"] is claim["independent_special_refusal"] is None,"ordinary relabeled special")
        if claim["old_independent_proof_preserved"] is True:
            require(isinstance(claim["old_actual_packed_graph_revalidated"],dict)
                    and claim["old_actual_packed_graph_revalidated"]["all_raw_ops_places_uses_transfers_bound"] is True
                    and boundary["new_r3b_suffix_exact_reconstructed"] is True,"ordinary packed graph/suffix not verified")
            return COVERAGE[status]
        return UNVERIFIED
    if status in PROOF_FIELDS:
        require(claim["old_independent_proof_preserved"] is False and row[PROOF_FIELDS[status]] is not None
            and row[PROOF_FIELDS[status]]["conversion_eligibility"]=="proof_only","special incorrectly promoted")
        if claim["independent_special_proof"] is not None:
            require(isinstance(claim["independent_special_proof"],dict) and claim["independent_special_refusal"] is None
                    and boundary["new_r3b_suffix_exact_reconstructed"] is True
                    and boundary["new_r3b_suffix_refusal"] is None,"special independent refusal or pack mismatch")
            return COVERAGE[status]
        require(claim["independent_special_refusal"] is not None,"special lacks proof and explicit refusal")
        return UNVERIFIED
    require(status=="unavailable" and claim["independent_special_proof"] is None
        and claim["old_independent_proof_preserved"] is False,"unexpected producer status or acceptance")
    return UNVERIFIED

def bind(item,scope):
    d,g,p=item["report"],item["gate"],item["projection"]
    require(g["schema"]=="r3b-special-origin-independent-actual-v1" and g["scope"]==scope
      and g["actual"]["stdout_sha256"]==item["raw_sha"]
      and g["actual"]["actual_clean_static_compiler_exit"] is True
      and g["build"]["actual_build_exit_zero"] is g["build"]["actual_check_diagnostics_zero"] is True
      and g["source"]["actual_source_only_review"] is True
      and g["native_linked"] is g["host_executed"] is g["complete_application_conversion_claim"] is False,
      "not a matching actual independent R3b proof receipt")
    require(d["compiler_sha"]==p["compiler_pin"]==PIN and d["schema"]==1 and d["proof_scope"]=="closed_instance_query"
      and d["entry"]==p["entry"] and g["actual"]["workspace_sha256"]==p["workspace_sha256"],
      "actual root/contract differs")
    files=[r["file"] for r in d["source_files"]]
    require(files==p["files"] and len(set(files))==len(files)
        and all(p["frozen_source_files"].get(r["file"])==r["sha256"] for r in d["source_files"]),
        "actual source selection or hash differs")
    q=g["data_gate"];rows=q["rows"];idx={product(r):r for r in rows};actual={product(r):r for r in d["instances"]}
    require(len(idx)==len(rows)==len(actual)==len(d["instances"])==q["actual_new_selected_rows"]
        and set(idx)==set(actual) and q["actual_old_prefix_boundaries_exact"]==len(rows)
        and q["actual_old_r1_suffixes_exact_reconstructed"]==len(rows)
        and q["all_old_ordered_source_link_identities_exact"] is q["old_ordinary_proof_payloads_exact"] is True,
        "actual prior prefix or selected proof coverage differs")
    inv=q["inventory"];parity=q["full_inventory_parity"]
    require(inv["actual_link_inventory_rows"]==len(d["link_products"])
        and inv["all_ready_calls_packed_sha_recomputed"] is True
        and parity["all_ordered_full_inventory_rows_exact"]==len(d["link_products"])
        and parity["actual_static_calls_inventory_unchanged"] is True,
        "actual complete Link proof differs")
    rows_status={}
    for k,r in actual.items():
        claim=idx[k];require(claim["file"]==r["file"] and claim["caller"]==r["caller"],"actual proof source differs")
        rows_status[k]=independent_coverage(r,claim)
    counts=Counter(rows_status.values())
    require(sum(n for k,n in counts.items() if k!=UNVERIFIED)==q["independent_total_count"],"actual independent totals differ")
    for k,n in q["prior_independent_ordinary_proof_counts"].items():
        require(k in ORDINARY and counts[COVERAGE[k]]==n,"ordinary independent count differs")
    for k,n in q["new_independently_checked_special_counts"].items():
        require(k in PROOF_FIELDS and counts[COVERAGE[k]]==n,"special independent count differs")
    return actual,rows_status

def merge(base,shards):
    root=base["report"];pr=base["projection"];src=pr["frozen_source_files"]
    universe={product(x):x for x in root["link_products"]}
    require(len(universe)==len(root["link_products"]),"duplicate Link products")
    inventory=canonical_inventory(root,canonical(base["root"],True),src)
    all_rows={};all_defs={};evidence=[];files=set();batches=set()
    versions=lambda g:(g["build"]["candidate_exporter_sha256"],g["source"]["new_manifest_sha256"],g["source"]["new_patch_sha256"])
    producer=versions(base["gate"]);require(all(hash64(v) for v in producer),"invalid producer identity")
    for i,item in enumerate([base,*shards]):
        d,g,p=item["report"],item["gate"],item["projection"]
        actual,status=bind(item,"full" if i==0 else "expanded")
        require(versions(g)==producer and d["entry"]==root["entry"] and d["entry_hi"]==root["entry_hi"] and d["entry_lo"]==root["entry_lo"]
            and d["target"]==root["target"] and p["workspace_sha256"]==pr["workspace_sha256"]
            and p["source_revision"]==pr["source_revision"] and same(p["frozen_source_files"],src)
            and same(p["frozen_cache_files"],pr["frozen_cache_files"]),"actual producer/root/source/cache differs")
        if i:
            require(p["capture_projection_parent_sha256"]==base["projection_sha"] and hash64(p["capture_plan_sha256"])
                 and type(p["capture_plan_batch"]) is int and g["prior_expanded_revalidation_ancestry"] is not None,
                 "expanded source projection lacks exact prior ancestry")
            batch=(p["capture_plan_sha256"],p["capture_plan_batch"]);require(batch not in batches,"duplicate capture batch");batches.add(batch)
        require(same(canonical_inventory(d,canonical(item["root"],True),src),inventory),"actual ordered full Link differs")
        for row in d["selected_source_defs"]:
            k=(row["hi"],row["lo"])
            require(k not in all_defs or same(row,all_defs[k]),"selected definition conflict")
            all_defs[k]=row
        for k,r in actual.items():
            require(k in universe,"selected product outside observed Link")
            if k in all_rows:
                prior=all_rows[k];require(same(prior["raw"],r) and prior["coverage"]==status[k],
                    "selected proof conflict");prior["evidence"].append(i)
            else:all_rows[k]={"raw":r,"coverage":status[k],"evidence":[i]}
        files.update(p["files"])
        evidence.append({"shard_index":i,"report_sha256":item["raw_sha"],"gate_sha256":item["gate_sha"],
                       "projection_sha256":item["projection_sha"],"source_files":p["files"]})
    counts=Counter({k:0 for k in (*COVERAGE.values(),UNVERIFIED,NOT_CAPTURED)})
    products=[]
    for k,row in universe.items():
        item=all_rows.get(k);x=identity(row)|{"source_pkg":row["source_pkg"],"source_ns":row["source_ns"],
                                             "source_label":row["source_label"],"source_site":row["source_file"]}
        if item is None:
            status=NOT_CAPTURED;x["evidence"]=[]
        else:
            status=item["coverage"];r=item["raw"];x.update({"evidence":item["evidence"],"file":r["file"],
                "producer_status":r["status"],"reason":r["reason"],"special_conversion_eligibility":
                "proof_only" if r["status"] in PROOF_FIELDS else None})
        counts[status]+=1;products.append(x|{"coverage":status})
    require(sum(counts.values())==len(universe),"incomplete actual inventory accounting")
    return {"schema":"r3b-static-link-capture-accounting-v1","entry":root["entry"],"target":root["target"],
      "source_revision":pr["source_revision"],"workspace_sha256":pr["workspace_sha256"],
      "same_exact_producer":True,"actual_ordered_link_inventory_equal":True,
      "producer_sha256":producer[0],"source_manifest_sha256":producer[1],"patch_sha256":producer[2],
      "actual_static_link_products":len(universe),"distinct_selected_definitions":len(all_defs),
      "source_files":sorted(files),"counts":dict(counts),"evidence":evidence,"products":products,
      "all_special_bodies_proof_only":True,"host_executed":False,"native_linked":False,
      "application_conversion_claim":False,"new_compiler_execution":False}
def cli_item(v):
    r,rs,g,gs,p,ps,root=v
    return {"report":decode(pinned(Path(r),rs)),"raw_sha":rs,"gate":decode(pinned(Path(g),gs)),"gate_sha":gs,
      "projection":decode(pinned(Path(p),ps)),"projection_sha":ps,"root":Path(root)}
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--base",nargs=7,required=True,metavar=("RAW","RAW_SHA","GATE","GATE_SHA","PROJECTION","PROJECTION_SHA","RUN_ROOT"))
    p.add_argument("--shard",nargs=7,action="append",default=[],metavar=("RAW","RAW_SHA","GATE","GATE_SHA","PROJECTION","PROJECTION_SHA","RUN_ROOT"))
    p.add_argument("--out",required=True);a=p.parse_args()
    out=Path(a.out);require(out.is_absolute() and out.parent.resolve(strict=True)==out.parent and not out.exists() and not out.is_symlink(),"fresh output")
    result=merge(cli_item(a.base),[cli_item(v) for v in a.shard])
    with out.open("x",encoding="utf-8") as f:json.dump(result,f,sort_keys=True,indent=2,ensure_ascii=False);f.write("\n")
    print(json.dumps(result["counts"],sort_keys=True))
if __name__=="__main__":main()
