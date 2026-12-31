#!/usr/bin/env python3
"""Run the selected Switchblade acceptance targets, recording all failures.

This drives target.py, never edits generated Rust, and never equates a
slice pass with a complete app port. All compiler and Cargo work is
sequential; every target has a separate checked source/output receipt.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys

HERE=Path(__file__).resolve().parent
REPO=HERE.parent.parent
DEFAULT_SLICES=("matcher","color","spring","calc")
SLICES=DEFAULT_SLICES+("handoff","render-plan","doc","authority","plugin","bwasm")


def fresh(path, exclusions):
    path=Path(path).resolve()
    if path.exists() or any(path.is_relative_to(x) for x in exclusions):
        raise ValueError("choose a fresh output directory outside source/compiler/translator repositories")
    return path


def accepted(receipt, returncode, stage_only=False, *, profile=None):
    """Only explicit successful stage or complete verified slice receipts."""
    if returncode!=0 or receipt.get("checked") is not True:
        return False
    if stage_only:
        return receipt.get("status") in ("checked","complete","staged")
    count=receipt.get("test_count")
    return (
        type(count) is int and count>0
        and receipt.get("cargo_check") is True
        and receipt.get("verified_tests")==count
        and receipt.get("verified_test_identities") is True
        and receipt.get("status")=="tested"
        and (profile is None or receipt.get("verify_profile")==profile)
    )


def save_summary(path, summary):
    tmp=path.with_suffix(".tmp")
    tmp.write_text(json.dumps(summary,ensure_ascii=False,indent=2,sort_keys=True)+"\n")
    tmp.replace(path)


def run_target(args, name, out, extra):
    command=[sys.executable,str(HERE/"target.py"),
             "--source",str(args.source),"--blood",str(args.blood),
             "--compiler",str(args.compiler),"--target",str(HERE/"targets"/f"switchblade-{name}.json"),
             "--out",str(out),*extra]
    log=out.parent/(name+".log")
    with log.open("wb") as f:
        result=subprocess.run(command,stdout=f,stderr=subprocess.STDOUT,
                              cwd=REPO,env={**os.environ,"B2R_JOBS":"1"})
    receiptfile=out/"receipt.json"
    try: receipt=json.loads(receiptfile.read_text())
    except (OSError,ValueError): receipt={}
    return result.returncode,receipt


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for n in ("source","blood","compiler","out"):
        p.add_argument("--"+n,required=True,type=lambda s:Path(s).resolve())
    p.add_argument("--slice",dest="slices",action="append",choices=SLICES,
                   help="repeat to select individual feature slices; default all four")
    p.add_argument("--stage-only",action="store_true")
    p.add_argument("--release",action="store_true",help="verify both Blood and Rust in release mode")
    p.add_argument("--exporter",type=lambda s:Path(s).resolve())
    p.add_argument("--adapter-patch",type=lambda s:Path(s).resolve())
    p.add_argument("--workspace-check",action="store_true",
                   help="also ask Blood to check the original workspace, without running the app")
    p.add_argument("--native-cache",type=lambda s:Path(s).resolve(),
                   help="trusted compiler-native package archive cache for the workspace check")
    a=p.parse_args()
    if a.stage_only and a.release:
        p.error("--release is for test verification, not --stage-only")
    if a.stage_only and a.exporter:
        p.error("--stage-only excludes exporter")
    if a.adapter_patch and not a.exporter:
        p.error("--adapter-patch requires --exporter")
    if a.native_cache and not a.workspace_check:
        p.error("--native-cache requires --workspace-check")
    try: out=fresh(a.out,(REPO,a.source,a.blood))
    except ValueError as ex:p.error(str(ex))
    out.mkdir(parents=True)
    summary={"scope":"selected feature slices and workspace inventory/check; NOT a full application Rust port",
             "mode":"stage-only" if a.stage_only else "verify",
             "verify_profile":None if a.stage_only else "release" if a.release else "dev",
             "status":"incomplete","targets":{}}
    save_summary(out/"summary.json",summary)
    # The workspace inventory describes the real package graph but is
    # never counted as Rust translation or test execution.
    workspace_arg=["--workspace-check"] if a.workspace_check else ["--workspace-inventory"]
    if a.native_cache:workspace_arg+=["--native-cache",str(a.native_cache)]
    rc,receipt=run_target(a,"app",out/"app",workspace_arg)
    expected="workspace-checked" if a.workspace_check else "inventory"
    workspace_ok=(rc==0 and receipt.get("status")==expected
                  and (not a.workspace_check or receipt.get("checked") is True))
    summary["workspace"]={"returncode":rc,"accepted":workspace_ok,"receipt":"app/receipt.json",
                          "status":receipt.get("status"),"checked":receipt.get("checked"),
                          "error":receipt.get("error")}
    save_summary(out/"summary.json",summary)
    failures=not workspace_ok
    cache=out/"parser-cache"
    for name in dict.fromkeys(a.slices or DEFAULT_SLICES):
        opts=["--stage-only"] if a.stage_only else ["--verify","--cache",str(cache)]
        if a.release:opts+=["--release"]
        if a.exporter:
            opts+=["--exporter",str(a.exporter)]
            if a.adapter_patch:opts+=["--adapter-patch",str(a.adapter_patch)]
        rc,receipt=run_target(a,name,out/name,opts)
        ok=accepted(receipt,rc,a.stage_only,profile=summary["verify_profile"])
        summary["targets"][name]={"returncode":rc,"accepted":ok,
            "receipt":name+"/receipt.json","status":receipt.get("status"),
            "root_files":receipt.get("root_files"),"selected_files":receipt.get("selected_files"),
            "added_declarations":receipt.get("added_declarations"),
            "source_tests":receipt.get("test_count"),"verified_tests":receipt.get("verified_tests"),
            "verify_profile":receipt.get("verify_profile"),
            "cargo_check":receipt.get("cargo_check"),"verified_test_identities":receipt.get("verified_test_identities"),
            "error":receipt.get("error")}
        failures|=not ok
        save_summary(out/"summary.json",summary)
    summary["status"]="failed" if failures else "selected-stages-passed" if a.stage_only else "selected-slices-verified"
    save_summary(out/"summary.json",summary)
    print(out/"summary.json")
    return int(failures)


if __name__=="__main__":
    raise SystemExit(main())
