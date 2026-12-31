#!/usr/bin/env python3
"""Exercise the actual target CLI's refusal paths using a trusted real export.

The copied report caches are deliberately corrupted negative controls,
not new compiler output. Original source, export and reader stay unchanged.
No calls to the exporter are necessary.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

HERE=Path(__file__).resolve().parents[1]

def save(p,v):
    p.write_text(json.dumps(v,sort_keys=True,indent=2)+"\n")

def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()

def copied_export(old,new):
    old=old.resolve()
    new.mkdir()
    shutil.copytree(old/"pinned",new/"pinned")
    shutil.copytree(old/"native",new/"native")
    shutil.copyfile(old/"receipt.json",new/"receipt.json")
    manifest=json.loads((new/"native/manifest.json").read_bytes())
    receipt=json.loads((new/"receipt.json").read_bytes())
    manifest["workspace_root"]=str(new/"pinned")
    for entry in manifest["files"]:
        rel=entry["relative"]
        entry["source"]=str(new/"pinned"/rel)
        for kind in ("syntax","facts"):
            path=new/"native"/rel/(kind+".json")
            if sha(path)!=entry[kind+"_sha256"]:
                raise RuntimeError("trusted input report digest mismatch before creating negative control")
            entry[kind]=str(path)
    save(new/"native/manifest.json",manifest)
    return manifest,receipt

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for k in ("source","target","blood","compiler","exporter","adapter-patch","export","cache","out"):
        p.add_argument("--"+k,required=True,type=lambda x:Path(x).resolve())
    a=p.parse_args()
    if a.out.exists() or any(a.out.is_relative_to(x) for x in (a.source,a.blood,a.export,HERE.parent.parent)):
        p.error("fresh output outside input and translator repositories required")
    a.out.mkdir(parents=True)
    results={}
    for case in ("stale-workspace","changed-wire","contradictory-intrinsic"):
        bad=a.out/(case+"-negative-control")
        manifest,receipt=copied_export(a.export,bad)
        if case=="stale-workspace":
            row=manifest["files"][0]
            path=Path(row["source"]);path.write_bytes(path.read_bytes()+b"\n// deliberately stale negative control\n")
            expected="reused workspace changed"
        elif case=="changed-wire":
            path=Path(manifest["files"][0]["facts"])
            path.write_bytes(path.read_bytes()+b"\n")
            expected="reused facts bytes or path differ"
        else:
            mutated=False
            for row in manifest["files"]:
                path=Path(row["facts"])
                report=json.loads(path.read_bytes())
                hit=next((x for x in report["expressions"] if x.get("phase")=="checked"
                        and x.get("intrinsic")=="f32_sqrt" and x.get("status")=="exact"
                        and x.get("args") and x["args"][0].get("ty")=="f32"),None)
                if hit is None:continue
                hit["args"][0]["ty"]="f64"
                save(path,report)
                row["facts_sha256"]=sha(path)
                receipt["facts"][row["relative"]]["facts_sha256"]=sha(path)
                mutated=True
                results[case]={"deliberate_change":{"file":row["relative"],"start":hit["start"],
                    "end":hit["end"],"intrinsic":hit["intrinsic"],"argument_type":"f32 -> f64"}}
                break
            if not mutated:raise RuntimeError("input must contain an actual checked f32_sqrt record")
            # Refresh local cache digests deliberately, to check that a
            # semantically contradictory but internally hash-consistent
            # negative control cannot authorize lowering.
            save(bad/"native/manifest.json",manifest)
            save(bad/"receipt.json",receipt)
            expected="intrinsic argument contract mismatch"
        target_out=a.out/(case+"-result")
        log=a.out/(case+".log")
        cmd=[sys.executable,str(HERE/"target.py"),"--source",str(a.source),"--target",str(a.target),
             "--blood",str(a.blood),"--compiler",str(a.compiler),"--exporter",str(a.exporter),
             "--adapter-patch",str(a.adapter_patch),"--cache",str(a.cache),"--reuse-export",str(bad),
             "--out",str(target_out)]
        with log.open("wb") as f:
            res=subprocess.run(cmd,env={**os.environ,"B2R_FACTS_STRICT":"1","B2R_JOBS":"1"},
                               stdout=f,stderr=subprocess.STDOUT)
        generated=list((target_out/"crate/src").rglob("*.rs"))
        accepted=(res.returncode!=0 and not generated and expected in log.read_text())
        results.setdefault(case,{}).update({"exit":res.returncode,"expected_diagnostic":expected,
                                           "generated_rust_files":len(generated),"refused":accepted})
        save(a.out/"summary.json",results)
        if not accepted:
            print("unexpected negative-control result:",case,file=sys.stderr)
            return 1
    print("3/3 actual-export corruption controls refused; 0 generated Rust files")
    return 0

if __name__=="__main__":raise SystemExit(main())
