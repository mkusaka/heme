#!/usr/bin/env python3
"""Reject a deliberately contradictory real v2.1 report through target.py.

The copy is a negative control, never compiler output. Both report and manifest
digests are intentionally refreshed; the contradiction must still be refused.
"""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys

HERE=Path(__file__).resolve().parents[1]
sha=lambda p: hashlib.sha256(p.read_bytes()).hexdigest()


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for key in ("source","target","blood","compiler","exporter","adapter-patch","reports","out"):
        p.add_argument("--"+key,required=True,type=lambda s:Path(s).resolve())
    a=p.parse_args()
    if a.out.exists() or any(a.out.is_relative_to(x) for x in (a.source,a.blood,a.reports,HERE.parent.parent)):
        p.error("choose a fresh output directory outside the trusted inputs")
    a.out.mkdir(parents=True)
    raw=a.reports/"reports.json"
    manifest=json.loads(raw.read_bytes());before=sha(raw)
    copied=a.out/"negative-reports";copied.mkdir()
    for file in manifest["files"]:
        for kind in ("facts","syntax"):
            src=a.reports/file[kind]
            if src.resolve()!=src or not src.is_relative_to(a.reports) or sha(src)!=file[kind+"_sha256"]:
                p.error("untrusted raw report")
            dest=copied/file[kind]
            dest.parent.mkdir(parents=True,exist_ok=True)
            shutil.copyfile(src,dest)
    change=None
    for file in manifest["files"]:
        facts=copied/file["facts"]
        report=json.loads(facts.read_bytes())
        if report.get("schema_revision")!=1:
            p.error("requires real v2.1 reports")
        condition=next((row for row in report["conditions"]
                        if row["status"]=="branch_checked" and row["result_ty"]=="bool"
                        and row["type_origin"]=="checker_bool_materialization_rule"),None)
        if condition is None:continue
        condition["result_ty"]="f32"
        change=dict(file=file["relative"],caller=condition["caller"],start=condition["start"],
                    end=condition["end"],expr_id=condition["expr_id"],kind=condition["kind"],
                    deliberate_result_type="bool -> f32")
        facts.write_text(json.dumps(report,sort_keys=True,indent=2)+"\n")
        file["facts_sha256"]=sha(facts)
        break
    if change is None:p.error("requires an actual checked bool branch")
    (copied/"reports.json").write_text(json.dumps(manifest,indent=2)+"\n")
    stage=a.out/"negative-result"
    command=[sys.executable,str(HERE/"target.py"),"--source",str(a.source),
             "--target",str(a.target),"--blood",str(a.blood),"--compiler",str(a.compiler),
             "--exporter",str(a.exporter),"--adapter-patch",str(a.adapter_patch),
             "--out",str(stage),"--export-only","--import-checked",str(copied)]
    result=subprocess.run(command,capture_output=True)
    (a.out/"negative.stdout").write_bytes(result.stdout)
    (a.out/"negative.stderr").write_bytes(result.stderr)
    refusal=b"checked branch bool rule contradiction" in result.stderr
    no_output=not (stage/"native/manifest.json").exists() and not (stage/"crate").exists()
    unchanged=sha(raw)==before
    verified=bool(result.returncode and refusal and no_output and unchanged)
    summary=dict(verified_refusal=verified,exit=result.returncode,raw_original_manifest_sha256=before,
                 changed_equivalent_hashes=True,deliberate_change=change,no_native_manifest_or_rust=no_output,
                 original_manifest_unchanged=unchanged)
    (a.out/"summary.json").write_text(json.dumps(summary,indent=2,sort_keys=True)+"\n")
    print(json.dumps(summary))
    if not verified:raise SystemExit("expected a checked branch type contradiction before export")
if __name__=="__main__":main()
