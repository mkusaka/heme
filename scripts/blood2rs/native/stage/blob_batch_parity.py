#!/usr/bin/env python3
"""Compare executed old per-blob and new native streaming-Git proof routes.

No source staging or compiler run is done by this comparison. The accepted
assertions measure exact original/catalog/selected stage/test/lock and
official compiler semantic receipts, not resource-timing fields.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from native_workspace_import import all_files


def sha(data):
    return hashlib.sha256(data).hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def normalized_check(path):
    raw=read(path)
    return {k:raw.get(k) for k in ("ok","stage","packages","diagnostics","bindings","defs")}


def fields_equal(old,new,names):
    return {k:old.get(k)==new.get(k) for k in names}


def compare_slice(old,new,old_catalog,new_catalog):
    ro,rn=read(old/"receipt.json"),read(new/"receipt.json")
    co,cn=read(old_catalog),read(new_catalog)
    equal=fields_equal(ro,rn,("spec","compiler_sha","compiler_sha256","git_sha256","revision",
        "workspace_sha256","package_manifest_sha256","package_manifest_original","rounds","files","test_selection"))
    equal["actual_catalog_json_values"]=co==cn
    equal["catalog_receipt_identity"]=ro["catalog_sha256"]==sha(old_catalog.read_bytes()) and rn["catalog_sha256"]==sha(new_catalog.read_bytes())
    equal["both_live_checked"]=ro["checked_live"] is rn["checked_live"] is True
    equal["full_selected_stage_bytes"]=all_files(old/"pinned",source_stage=True)==all_files(new/"pinned",source_stage=True)
    equal["check_round_count"]=len(ro["checks"])==len(rn["checks"])
    rounds=[]
    if equal["check_round_count"]:
        for a,b in zip(ro["checks"],rn["checks"],strict=True):
            name=f'check-{a["index"]}.json'
            ao,bo=old/name,new/name
            same=(a["index"],a["exit_code"],a["stage_files"])==(b["index"],b["exit_code"],b["stage_files"])
            correct_hash=(sha(ao.read_bytes())==a["check_sha256"] and sha(bo.read_bytes())==b["check_sha256"])
            check=normalized_check(ao)==normalized_check(bo)
            rounds.append({"index":a["index"],"stage_file_identities":same,"raw_hashes_valid":correct_hash,
                           "semantic_status_equal":check,"old_raw_sha256":sha(ao.read_bytes()),"new_raw_sha256":sha(bo.read_bytes())})
        equal["all_actual_checker_semantic_rounds"]=all(x["stage_file_identities"] and x["raw_hashes_valid"] and x["semantic_status_equal"] for x in rounds)
    else:
        equal["all_actual_checker_semantic_rounds"]=False
    return equal,{"catalog_source_files":len(cn["files"]),"selected_files":len(rn["files"]),"official_check_rounds":rounds,
                 "original_selected_declarations":sum(len(f["declarations"]) for f in rn["files"])}


def compare_graph(old,new):
    ro,rn=read(old/"receipt.json"),read(new/"receipt.json")
    equal=fields_equal(ro,rn,("root_package","revision","compiler_sha","compiler_sha256","git_sha256",
        "package_order","plan","original_workspace_sha256","original_file_sha256","original_package_manifest_sha256",
        "checked_packages","bindings","workspace_sha256","staged_tree_sha256"))
    equal["both_live_checked"]=ro["checked_live"] is rn["checked_live"] is True
    equal["selected_original_stage_bytes"]=all_files(old/"pinned",source_stage=True)==all_files(new/"pinned",source_stage=True)
    equal["actual_compiler_status"]=normalized_check(old/"check.json")==normalized_check(new/"check.json")
    equal["actual_raw_check_hashes"]=sha((old/"check.json").read_bytes())==ro["checker_sha256"] and sha((new/"check.json").read_bytes())==rn["checker_sha256"]
    return equal,{"checked_packages":rn["checked_packages"],"original_files":rn["original_file_count"],"bindings":rn["bindings"]}


def compare_full(old,new):
    ro,rn=read(old/"receipt.json"),read(new/"receipt.json")
    io,inn=read(old/"inputs.json"),read(new/"inputs.json")
    equal={"all_committed_input_metadata":io==inn,
           "original stage file bytes":all_files(old/"pinned",source_stage=True)==all_files(new/"pinned",source_stage=True),
           "actual_compiler_status":normalized_check(old/"workspace-check.json")==normalized_check(new/"workspace-check.json"),
           "both_live_checked":ro["checked_live"] is rn["checked_live"] is True}
    equal.update(fields_equal(ro,rn,("workspace","revision","compiler_sha","compiler_sha256","git_sha256",
        "archive_index_sha256","tracked_files","blood_files","workspace_sha256","staged_tree_sha256","mirror_key",
        "native_slots","frozen_packages","checked_packages","bindings","definitions")))
    equal["actual_raw_check_hashes"]=sha((old/"workspace-check.json").read_bytes())==ro["checker_sha256"] and sha((new/"workspace-check.json").read_bytes())==rn["checker_sha256"]
    if len(ro["fetch_checks"])!=len(rn["fetch_checks"]):
        equal["all_frozen_fetch_semantic_statuses"]=False
    else:
        equal["all_frozen_fetch_semantic_statuses"]=all(a["name"]==b["name"] and a["frozen"]==b["frozen"] and
            read(old/(a["name"]+".json"))==read(new/(b["name"]+".json")) and
            sha((old/(a["name"]+".json")).read_bytes())==a["stdout_sha256"] and
            sha((new/(b["name"]+".json")).read_bytes())==b["stdout_sha256"]
            for a,b in zip(ro["fetch_checks"],rn["fetch_checks"],strict=True))
    return equal,{"checked_packages":rn["checked_packages"],"original_files":rn["tracked_files"],
                  "official_defs":rn["definitions"],"bindings":rn["bindings"]}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--mode",choices=("slice","graph","full"),required=True)
    p.add_argument("--old",type=Path,required=True)
    p.add_argument("--new",type=Path,required=True)
    p.add_argument("--old-catalog",type=Path)
    p.add_argument("--new-catalog",type=Path)
    a=p.parse_args();old=a.old.resolve();new=a.new.resolve()
    if a.mode=="slice":
        if a.old_catalog is None or a.new_catalog is None:p.error("slice proof needs exact old and new catalog files")
        equal,details=compare_slice(old,new,a.old_catalog.resolve(),a.new_catalog.resolve())
    elif a.mode=="graph":
        equal,details=compare_graph(old,new)
    else:
        equal,details=compare_full(old,new)
    report={"pass":all(equal.values()),"scope":"comparison of executed native Git-blob transport stage evidence; no new compiler/runtime",
        "mode":a.mode,"old_receipt_sha256":sha((old/"receipt.json").read_bytes()),
        "new_receipt_sha256":sha((new/"receipt.json").read_bytes()),"assertions":equal,"details":details}
    print(json.dumps(report,indent=2,sort_keys=True))
    raise SystemExit(0 if report["pass"] else 1)


if __name__=="__main__":main()
