#!/usr/bin/env python3
"""Require actual old-v2.2 and new ValueBody batches; compare all rows."""
import argparse
import collections
import importlib.util
import json
from pathlib import Path

_spec=importlib.util.spec_from_file_location("batch_value",Path(__file__).with_name("run-v2.3-value-batch.py"))
_b=importlib.util.module_from_spec(_spec);_spec.loader.exec_module(_b)
PIN,require,sha,parse_json=_b.PIN,_b.require,_b.sha,_b.parse_json
OLD_EXE="3b87be7d6ba8234893a9d0f23e3fcff842780a671a3c66e592e561913608c44e"
OLD_PATCH="b36a2f6be208d9b9b8583d19b78f441045488e010c6b33218e0d4e30459bf749"
WORKSPACE="7dfc4faa52834eee2ddf01a08a91e616512e73a5895e80b3d1752b1043c56b17"
NAMES=["src/search/matcher.blood","src/search/matcher_tests.blood","src/search/search.blood"]
TARGET="switchblade.match_class_is_contiguous"
TABLES=("calls","bodies","checked_bodies","expressions","conditions","declarations","references")
GROW={"checked_bodies","expressions","declarations"}

def obj(path):return parse_json(path.read_bytes())
def canon(value):return json.dumps(value,sort_keys=True,separators=(",",":"),ensure_ascii=False)
def rows(xs):return collections.Counter(map(canon,xs))
def added(before,after):
    return [json.loads(s) for s,n in (rows(after)-rows(before)).items() for _ in range(n)]

def manifest(root,exe,patch):
    data=obj(root/"reports.json")
    require(data["schema"]==1 and data["compiler_sha"]==PIN and data["workspace_sha256"]==WORKSPACE and
            data["exporter_sha256"]==exe and data["adapter_patch_sha256"]==patch,"manifest identity mismatch")
    require([r["relative"] for r in data["files"]]==NAMES,"wrong exact selected sources")
    result={}
    for ent in data["files"]:
        for kind in ("facts","syntax"):
            p=root/ent[kind]
            require(p.is_file() and not p.is_symlink() and p.resolve().is_relative_to(root) and
                    sha(p)==ent[kind+"_sha256"],f"report hash mismatch: {p}")
        result[ent["relative"]]=ent
    return result

def raw(root):
    require((root/"batch.exit").read_text().strip()=="0","native batch did not return success")
    with (root/"batch.stdout.jsonl").open("rb") as stream:
        return {(n,k):r for n,k,r in _b.decode_stream(stream,NAMES)}

def main():
    global WORKSPACE,NAMES
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--suite",choices=("matcher","spring"),default="matcher")
    p.add_argument("--old",type=Path,required=True)
    p.add_argument("--candidate",type=Path,required=True)
    p.add_argument("--source",type=Path,required=True)
    p.add_argument("--reader",type=Path,required=True)
    p.add_argument("--patch",type=Path,required=True)
    a=p.parse_args()
    if a.suite=="spring":
        WORKSPACE="3ed4e3912b2d8524093dae68b8f081746bf8707fa68db06f05c1fe45b82f903e"
        NAMES=["libs/ui/"+n+".blood" for n in ("motion","motion_tests","motion_tokens","spring","spring_tests")]
    old,new,root=(x.resolve(strict=True) for x in (a.old,a.candidate,a.source))
    exe,patch=sha(a.reader),sha(a.patch)
    require(exe!=OLD_EXE and patch!=OLD_PATCH,"not a distinct ValueBody native reader")
    require(_b.workspace_digest(root)==WORKSPACE,"wrong pinned staged workspace")
    prev=manifest(old,OLD_EXE,OLD_PATCH);cand=manifest(new,exe,patch)
    before,after=raw(old),raw(new)
    stats={};errors=[]
    for name in NAMES:
        x,y=before[name,"facts"],after[name,"facts"]
        diff=[]
        if set(y)-set(x)!={"value_checked_bodies","access_body_kinds"} or set(x)-set(y):
            diff.append("unexpected envelope field delta")
        if before[name,"syntax"]!=after[name,"syntax"]:
            diff.append("syntax report changed")
        data=(root/name).read_bytes()
        require(x["source_file"]==y["source_file"]==name and x["source_sha256"]==y["source_sha256"]==_b.source_identity(data),
                f"source identity mismatch: {name}")
        require("value_checked_bodies" not in x and "access_body_kinds" not in x,"old v2.2 unexpectedly includes receipts")
        _b.validate_value_provenance(y,name)
        origins=set(y["value_checked_bodies"])
        prev_checked={r["caller"] for r in x["checked_bodies"]}
        if origins&prev_checked:diff.append("ValueBody receipt duplicates previously concrete checked body")
        for key in set(x)&set(y)-set(TABLES):
            if x[key]!=y[key]:diff.append(f"{key}: metadata differs")
        additions={}
        for field in TABLES:
            missing=rows(x[field])-rows(y[field])
            delta=added(x[field],y[field])
            additions[field]=len(delta)
            if missing:diff.append(f"{field}: removed/changed old rows {sum(missing.values())}")
            if field not in GROW and delta:diff.append(f"{field}: unexpected additions")
            if field in GROW:
                for row in delta:
                    if row.get("caller") not in origins:
                        diff.append(f"{field}: new row outside ValueBody receipts")
                    if field!="checked_bodies" and (row.get("phase")!="checked" or row.get("file")!=name):
                        diff.append(f"{field}: new row not actual checked graph")
        new_body_names={r["caller"] for r in added(x["checked_bodies"],y["checked_bodies"])}
        if new_body_names!=origins:diff.append("ValueBody receipt set differs from added checked bodies")
        target_stats={}
        if name=="src/search/matcher.blood":
            if TARGET in prev_checked or TARGET not in origins:
                diff.append("target helper still has no distinct ValueBody proof")
            old_typed=[r for r in x["expressions"] if r.get("caller")==TARGET and r.get("phase")=="typed"]
            new_checked=[r for r in y["expressions"] if r.get("caller")==TARGET and r.get("phase")=="checked"]
            target_stats={"target_old_typed_rows":len(old_typed),"target_new_checked_rows":len(new_checked),
                          "target_access_observations":[a for a in y["access_body_kinds"] if a["caller"]==TARGET]}
            if len(old_typed)!=14 or not new_checked:diff.append("target's prior raw typed14/new checked expression proof mismatch")
        # Verify normalization of the new report and strict provenance receipt.
        _b.validate_facts(y,root,name,data,WORKSPACE,exe,patch)
        _b.validate_syntax(after[name,"syntax"],name,data)
        wrapped=obj(new/cand[name]["facts"])
        if set(y)!=set(wrapped):diff.append("normalized report key mismatch")
        for k in set(y)&set(wrapped):
            if (rows(y[k])!=rows(wrapped[k]) if k in TABLES else y[k]!=wrapped[k]):
                diff.append(f"normalized {k} differs")
        if after[name,"syntax"]!=obj(new/cand[name]["syntax"]):diff.append("normalized syntax differs")
        stats[name]={"source_sha256":_b.source_identity(data),"added":additions,
                     "value_checked_bodies":sorted(origins),"access_kind_counts":dict(collections.Counter(a["kind"] for a in y["access_body_kinds"])),
                     "gate_errors":diff,**target_stats}
        errors.extend(f"{name}: {d}" for d in diff)
    print(json.dumps({"suite":a.suite,"old_exporter_sha256":OLD_EXE,"new_exporter_sha256":exe,
                      "workspace_sha256":WORKSPACE,"results":stats,"gate_errors":errors},indent=2))
    if errors:raise SystemExit(1)

if __name__=="__main__":main()

