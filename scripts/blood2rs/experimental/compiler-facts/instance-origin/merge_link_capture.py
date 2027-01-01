#!/usr/bin/env python3
"""Merge the accounting of independently accepted static capture shards.

This deliberately does not synthesize a new compiler report, invent source
owners, or emit Rust. The output points at the exact accepted source/report
and gate for each observed product. A whole Link inventory means the compiler's
static selected products, not a runtime execution trace.
"""
from __future__ import annotations

import argparse
from collections import Counter
import json
from pathlib import Path, PurePosixPath
from plan_link_capture import (PIN, FULL_GATE, canonical, decode, hash64, identity,
                               pinned, product, require, sha, source_relative)


def same(a,b):
    # Do not equate True with 1, or 1 with 1.0.
    return type(a) is type(b) and (
        (a.keys()==b.keys() and all(same(a[k],b[k]) for k in a)) if isinstance(a,dict)
        else (len(a)==len(b) and all(same(x,y) for x,y in zip(a,b))) if isinstance(a,list)
        else a==b)


def canonical_inventory(report, run_root, source_map):
    out = []
    for i,row in enumerate(report["link_products"]):
        require(row["row_index"] == i and type(row["selected_source_def"]) is bool,
                "non-dense inventory")
        q = {k:v for k,v in row.items() if k not in ("selected_source_def","source_file")}
        raw=row["source_file"];origin=row["source_origin"]
        prefix=str(run_root)+"/"
        # Compare the exact projected path, allowing only the private run-root
        # prefix to change. A mounted path is still mounted; this comparison
        # never admits it as a local source to capture.
        if type(raw) is str and raw.startswith(prefix):
            rel=raw[len(prefix):]
            require(PurePosixPath(rel).as_posix()==rel and
                    not rel.startswith("/") and all(x not in ("",".","..") for x in rel.split("/")),
                    "noncanonical actual run source site")
            q["source_site_identity"]=["exact_run_root_relative",rel]
        else:
            site,cls=source_relative(raw,origin,run_root,source_map)
            q["source_site_identity"]=(["exact_run_root_relative",site] if site is not None
                                       else ["literal_site",raw])
        out.append(q)
    return out


def gate_bind(report,gate,projection,raw_sha,scope):
    expected_schema=(FULL_GATE if scope=="full" else "origin-proof-expanded-capture-independent-actual-v1")
    require(gate["schema"] == expected_schema and gate["scope"] == scope
            and gate["actual"]["stdout_sha256"] == raw_sha
            and gate["actual"]["actual_clean_static_compiler_exit"] is True
            and gate["build"]["actual_build_exit_zero"] is True
            and gate["build"]["actual_check_diagnostics_zero"] is True
            and gate["host_executed"] is False and gate["native_linked"] is False
            and gate["complete_application_conversion_claim"] is False,
            "not a matching actual independent capture receipt")
    require(report["compiler_sha"] == PIN and report["schema"] == 1
            and report["proof_scope"] == "closed_instance_query"
            and projection["compiler_pin"] == PIN
            and report["entry"] == projection["entry"]
            and gate["actual"]["workspace_sha256"] == projection["workspace_sha256"],
            "capture workspace/root differs")
    selected=[r["file"] for r in report["source_files"]]
    require(selected==projection["files"] and len(set(selected))==len(selected),
            "capture source selection differs")
    require(all(projection["frozen_source_files"].get(r["file"])==r["sha256"]
                for r in report["source_files"]), "capture source digest differs")
    dg=gate["data_gate"];inv=dg["inventory"]
    require(inv["actual_link_inventory_rows"]==len(report["link_products"])
            and inv["all_ready_calls_packed_sha_recomputed"] is True,
            "inventory proof differs")
    o={product(r):r for r in report["instances"]}
    g={product(r):r for r in dg["rows"]}
    require(len(o)==len(report["instances"]) and len(g)==len(dg["rows"])
            and set(o)==set(g) and len(o)==inv["distinct_selected_observations"],
            "capture row coverage differs")
    counts=Counter()
    for key,r in o.items():
        x=g[key]
        require(r["status"]==x["producer_status"] and r["reason"]==x["reason"],
                "producer/independent status differs")
        checked=independently_checked(r,x,scope)
        counts["checked_instance" if checked and r["status"]=="checked_instance"
               else "checked_plain" if checked else "not_independently_checked"]+=1
    require(counts["checked_instance"]==dg["checked_instance_independent_count"]
            and counts["checked_plain"]==dg["checked_plain_independent_count"],
            "independent checked counts differ")
    return o,g


def independently_checked(row,claim,scope):
    if row["status"]=="checked_instance":
        # The original full gate accepts the entire closed-proof cohort, or
        # refuses the report. Expanded capture retains separate closed refusals.
        return scope=="full" or claim["independent_instance_proof"] is not None
    return row["status"]=="checked_plain" and claim["independent_plain_proof"] is not None


def merge(base, shards):
    # Each record contains already explicitly pinned input bytes, independently
    # verified actual gate and caller-provided fresh run root.
    report,gate,projection=base["report"],base["gate"],base["projection"]
    original=projection["frozen_source_files"]
    root=canonical(base["root"],True)
    old_inventory=canonical_inventory(report,root,original)
    universe={product(x):x for x in report["link_products"]}
    require(len(universe)==gate["data_gate"]["inventory"]["distinct_actual_link_products"],
            "universe differs from original gate")
    all_selected={}; all_defs={}; evidence=[]
    base_build=(gate["build"]["candidate_exporter_sha256"],
                 gate["source"]["reviewed_candidate_patch_sha256"],
                 gate["source"]["reviewed_source_manifest_sha256"])
    require(all(hash64(x) for x in base_build),"missing exact source/producer identity")
    batches=set()
    selected_source_files=set()
    for at,x in enumerate([base,*shards]):
        d,g,p=x["report"],x["gate"],x["projection"]
        scope="full" if at==0 else "expanded"
        rows,claims=gate_bind(d,g,p,x["raw_sha"],scope)
        same_build=(g["build"]["candidate_exporter_sha256"],
                    g["source"]["reviewed_candidate_patch_sha256"],
                    g["source"]["reviewed_source_manifest_sha256"])
        require(same_build==base_build,"capture shards came from different producers")
        require(d["entry"]==report["entry"] and d["entry_hi"]==report["entry_hi"]
                and d["entry_lo"]==report["entry_lo"] and d["target"]==report["target"]
                and p["source_revision"]==projection["source_revision"]
                and p["workspace_sha256"]==projection["workspace_sha256"]
                and same(p["frozen_source_files"],original)
                and same(p["frozen_cache_files"],projection["frozen_cache_files"]),
                "capture shard root/source/cache identity differs")
        if at:
            require(p["capture_projection_parent_sha256"]==base["projection_sha"]
                    and hash64(p["capture_plan_sha256"])
                    and type(p["capture_plan_batch"]) is int
                    and g["parent_projection_sha256"]==base["projection_sha"]
                    and g["projection_sha256"]==x["projection_sha"]
                    and g["prior_actual_report_sha256"]==base["raw_sha"]
                    and g["prior_independent_gate_sha256"]==base["gate_sha"]
                    and g["plan_sha256"]==p["capture_plan_sha256"]
                    and g["batch"]==p["capture_plan_batch"],
                    "shard lacks reviewed capture plan ancestry")
            batch=(p["capture_plan_sha256"],p["capture_plan_batch"])
            require(batch not in batches,"duplicate shard batch")
            batches.add(batch)
        inv=canonical_inventory(d,canonical(x["root"],True),original)
        require(same(inv,old_inventory),"actual static Link inventory changed between captures")
        for row in d["selected_source_defs"]:
            k=(row["hi"],row["lo"])
            if k in all_defs:require(same(all_defs[k],row),"selected definition contradicted")
            else:all_defs[k]=row
        ev={"shard_index":at,"report_sha256":x["raw_sha"],"gate_sha256":x["gate_sha"],
            "projection_sha256":x["projection_sha"],"source_files":p["files"]}
        evidence.append(ev)
        selected_source_files.update(p["files"])
        for key,row in rows.items():
            require(key in universe,"selected product outside actual Link inventory")
            claim=claims[key]
            accepted=independently_checked(row,claim,scope)
            rec={"raw":row,"independent":claim,"accepted":accepted,"evidence":[at]}
            if key in all_selected:
                prev=all_selected[key]
                # Source-review detail can differ across independent gate
                # modes (original historical anchors versus additional paths).
                # The actual raw proof, reason/status and independent acceptance
                # must still agree exactly.
                require(same(prev["raw"],row) and
                        prev["accepted"] is accepted,"overlapping actual capture contradicts")
                prev["evidence"].append(at)
            else:all_selected[key]=rec
    counts=Counter({"independently_checked_instance":0,"independently_checked_plain":0,
                    "captured_not_independently_checked":0,"not_yet_captured":0})
    output=[]
    for key,row in universe.items():
        rec=all_selected.get(key)
        item=identity(row)|{"source_pkg":row["source_pkg"],"source_ns":row["source_ns"],
                "source_label":row["source_label"],"source_site":row["source_file"]}
        if rec is None:
            status="not_yet_captured"
            item.update({"evidence":[]})
        else:
            status=("independently_checked_instance" if rec["accepted"] and rec["raw"]["status"]=="checked_instance"
                    else "independently_checked_plain" if rec["accepted"]
                    else "captured_not_independently_checked")
            item.update({"evidence":rec["evidence"],"reason":rec["raw"]["reason"],
                         "file":rec["raw"]["file"],"producer_status":rec["raw"]["status"]})
        counts[status]+=1
        output.append(item|{"coverage":status})
    require(sum(counts.values())==len(universe),"capture accounting incomplete")
    return {"schema":"static-link-capture-accounting-v1","entry":report["entry"],
            "target":report["target"],"workspace_sha256":projection["workspace_sha256"],
            "source_revision":projection["source_revision"],"same_exact_producer":True,
            "source_manifest_sha256":base_build[2],"producer_sha256":base_build[0],
            "patch_sha256":base_build[1],"exact_static_link_inventory_equal":True,
            "total_actual_link_products":len(universe),"distinct_selected_definitions":len(all_defs),
            "source_files":sorted(selected_source_files),"counts":dict(counts),
            "evidence":evidence,"products":output,"new_compiler_execution":False,
            "application_conversion_claim":False,"host_executed":False,"native_linked":False}


def load_bundle(fields):
    report,raw_sha,gate,gate_sha,projection,projection_sha,root=fields
    return {"report":decode(pinned(Path(report),raw_sha)),"raw_sha":raw_sha,
            "gate":decode(pinned(Path(gate),gate_sha)),"gate_sha":gate_sha,
            "projection":decode(pinned(Path(projection),projection_sha)),
            "projection_sha":projection_sha,"root":Path(root)}


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    names=("REPORT","REPORT_SHA","GATE","GATE_SHA","PROJECTION","PROJECTION_SHA","RUN_ROOT")
    ap.add_argument("--base",nargs=7,required=True,metavar=names)
    ap.add_argument("--shard",nargs=7,action="append",default=[],metavar=names)
    ap.add_argument("--out",type=Path,required=True)
    a=ap.parse_args()
    require(len(a.shard)<=128,"too many capture shards in one accounting invocation")
    base=load_bundle(a.base);shards=[load_bundle(x) for x in a.shard]
    result=merge(base,shards)
    require(a.out.is_absolute() and a.out.parent.resolve(strict=True)==a.out.parent
            and a.out.resolve()==a.out and all(not a.out.is_relative_to(x["root"])
                for x in [base,*shards]),"unsafe output")
    for fields in [a.base,*a.shard]:
        for i in (0,2,4):
            pinned(Path(fields[i]),fields[i+1])
    with a.out.open("x",encoding="utf-8") as f:json.dump(result,f,sort_keys=True,indent=2);f.write("\n")
    print(json.dumps(result["counts"],sort_keys=True))


if __name__=="__main__":
    try:main()
    except (ValueError,KeyError,TypeError,OSError) as exc:raise SystemExit("REFUSED: "+str(exc))
