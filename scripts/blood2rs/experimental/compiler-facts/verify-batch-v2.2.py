#!/usr/bin/env python3
"""Require full canonical equality to actual independent v2.1 single-file outputs."""
import argparse
import collections
import importlib.util
import json
from pathlib import Path

_spec=importlib.util.spec_from_file_location("batch",Path(__file__).with_name("run-v2.2-batch.py"))
_batch=importlib.util.module_from_spec(_spec);_spec.loader.exec_module(_batch)
PIN,require,sha,parse_json=_batch.PIN,_batch.require,_batch.sha,_batch.parse_json
OLD_EXE="37151d24debd1df410379b9fbc1de25b2652504b76d559bcaae4a024969b2884"
OLD_PATCH="af6b5631772afd3eab4e0b30c2b41bc02d7093c0d7815d94d262d0952b02af56"
WORKSPACE="3ed4e3912b2d8524093dae68b8f081746bf8707fa68db06f05c1fe45b82f903e"
SPRING=["libs/ui/"+n+".blood" for n in ["motion","motion_tests","motion_tokens","spring","spring_tests"]]
FIELDS=_batch.FACT_FIELDS

def obj(path):
    return parse_json(path.read_bytes())

def canonical(x):
    return json.dumps(x,sort_keys=True,separators=(",",":"),ensure_ascii=False)
def rows(xs):
    return collections.Counter(map(canonical,xs))
def differences(old,new):
    missing=set(old)^set(new)
    errors=[f"key presence differs: {sorted(missing)}"] if missing else []
    for key in sorted(set(old)&set(new)):
        if key in FIELDS:
            a,b=rows(old[key]),rows(new[key])
            if a!=b:
                errors.append(f"{key}: old-only {sum((a-b).values())}, new-only {sum((b-a).values())}")
        elif old[key]!=new[key]:
            errors.append(f"{key}: value differs")
    return errors

def verify_manifest(root,exe,patch):
    data=obj(root/"reports.json")
    require(data["schema"]==1 and data["compiler_sha"]==PIN and data["workspace_sha256"]==WORKSPACE and
            data["exporter_sha256"]==exe and data["adapter_patch_sha256"]==patch,
            f"manifest provenance mismatch: {root}")
    require([ent["relative"] for ent in data["files"]]==SPRING,"wrong exact five-file selection")
    entries={}
    for ent in data["files"]:
        name=ent["relative"]
        for kind in ("facts","syntax"):
            p=(root/ent[kind])
            require(p.is_file() and not p.is_symlink() and p.resolve().is_relative_to(root) and
                    sha(p)==ent[kind+"_sha256"],f"manifest payload hash mismatch: {p}")
        entries[name]=ent
    return entries

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--old",type=Path,required=True)
    p.add_argument("--candidate",type=Path,required=True)
    p.add_argument("--source",type=Path,required=True)
    p.add_argument("--reader",type=Path,required=True)
    p.add_argument("--patch",type=Path,required=True)
    a=p.parse_args()
    old,new,root=(x.resolve(strict=True) for x in (a.old,a.candidate,a.source))
    exe,patch=sha(a.reader),sha(a.patch)
    require(exe!=OLD_EXE and patch!=OLD_PATCH,"candidate must be independently built batch reader")
    require(_batch.workspace_digest(root)==WORKSPACE,"wrong staged workspace")
    prior=verify_manifest(old,OLD_EXE,OLD_PATCH)
    candidate=verify_manifest(new,exe,patch)
    require((new/"batch.exit").read_text().strip()=="0","actual batch reader did not exit 0")
    raw={}
    with (new/"batch.stdout.jsonl").open("rb") as stream:
        for name,kind,report in _batch.decode_stream(stream,SPRING):
            raw[name,kind]=report
    stats={};errors=[]
    for name in SPRING:
        old_ent,new_ent=prior[name],candidate[name]
        orig_dir=(old/old_ent["facts"]).parent
        require(all((orig_dir/(k+".exit")).read_text().strip()=="0" for k in ("facts","syntax")),
                f"old actual native process failed: {name}")
        data=(root/name).read_bytes()
        old_fact=obj(orig_dir/"facts.stdout")
        old_syn=obj(orig_dir/"syntax.stdout")
        new_fact=raw[name,"facts"]
        new_syn=raw[name,"syntax"]
        diff=differences(old_fact,new_fact)
        if old_syn!=new_syn:diff.append("syntax report differs")
        # Report wrappers also checked every received record, including
        # declaration reference anchors, and normalized the same raw paths.
        _batch.validate_facts(new_fact,root,name,data,WORKSPACE,exe,patch)
        _batch.validate_syntax(new_syn,name,data)
        wrapped=obj(new/new_ent["facts"])
        normal_diff=differences(new_fact,wrapped)
        if normal_diff:diff.extend("normalized: "+e for e in normal_diff)
        if new_syn!=obj(new/new_ent["syntax"]):diff.append("wrapped syntax differs from raw")
        _batch.validate_facts(old_fact,root,name,data,WORKSPACE,OLD_EXE,OLD_PATCH)
        old_wrapped=obj(old/old_ent["facts"])
        if differences(old_fact,old_wrapped):diff.append("old normalized fact payload differs")
        require(old_syn==obj(old/old_ent["syntax"]),f"old syntax wrapper differs: {name}")
        stats[name]={"source_sha256":_batch.source_identity(data),
                     "expression_records":len(new_fact["expressions"]),"legacy_calls":len(new_fact["calls"]),
                     "references":len(new_fact["references"]),"conditions":len(new_fact["conditions"]),
                     "syntax_expressions":len(new_syn["expressions"]),
                     "raw_canonical_equal":not diff,"differences":diff}
        errors.extend(f"{name}: {x}" for x in diff)
    result={"old_adapter_patch_sha256":OLD_PATCH,"old_exporter_sha256":OLD_EXE,
            "new_adapter_patch_sha256":patch,"new_exporter_sha256":exe,
            "workspace_sha256":WORKSPACE,"actual_batch_exit":0,"results":stats,"gate_errors":errors}
    print(json.dumps(result,indent=2,ensure_ascii=False))
    if errors:raise SystemExit(1)

if __name__=="__main__":
    main()

