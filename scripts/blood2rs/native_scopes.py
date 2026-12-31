#!/usr/bin/env python3
"""One verified toolchain/driver for checked native Blood-to-Rust scopes.

The default four exact pinned Switchblade targets use the Blood-native
Git/Surface dependency stage, one actual semantic batch per target, and the
same Blood-native Rust emitter. The Python driver validates provenance,
prepares the build and matches original test identities; it does not select
source declarations or emit Rust. The full desktop app is not these scopes.
"""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import subprocess
import sys
import time

from target import BLOOD, HERE, REPO, VERSION, save
from target_closure import Target, TargetError, digest, relative, wire
from target_native import regular
from checked_facts import FactsError

DEFAULTS=("switchblade-spring","switchblade-matcher","switchblade-color","switchblade-calc")


def require(ok,message):
    if not ok:raise TargetError(message)


def read(path):
    return wire(regular(path))


def sha(path):
    return digest(regular(path))


def verify_scope(directory,spec,tool_hashes,verify_tests,release=False):
    """Independent use of the exact public child receipts and original IDs."""
    export=directory/"export";verified=directory/"verified"
    exp=read(export/"receipt.json");res=read(verified/"receipt.json")
    stage=exp.get("native_stage",{})
    require(exp.get("checked") is True and exp.get("status")=="exported"
            and exp.get("stage_engine")=="blood-native" and stage.get("origin")=="fresh-blood-native-prepare"
            and stage.get("executable_sha256")==tool_hashes["stage_exe"]
            and stage.get("syntax_indexer_sha256")==tool_hashes["syntax_reader"]
            and type(stage.get("actual_check_rounds")) is int and stage["actual_check_rounds"]>0
            and exp.get("exporter_sha256")==tool_hashes["semantic_reader"]
            and exp.get("adapter_patch_sha256")==tool_hashes["adapter_patch"]
            and exp.get("compiler_sha256")==tool_hashes["compiler"]
            and exp.get("compiler_sha")==BLOOD and exp.get("revision")==spec.revision
            and exp.get("target")==spec.name and exp.get("batch_timing",{}).get("reader_invocations")==1
            and exp.get("batch_timing",{}).get("file_count")==len(exp.get("files",{}))
            and not (export/"b2r-cache").exists(),
            f"{spec.name}: not a fresh fully checked Blood-native stage/batch")
    require(res.get("checked") is True and res.get("cargo_check") is True
            and res.get("stage_engine")=="blood-native" and res.get("native_stage")==stage
            and res.get("source_export_receipt_sha256")==sha(export/"receipt.json")
            and res.get("native_emitter_sha256")==tool_hashes["native_emitter"]
            and res.get("syntax_exporter_sha256")==tool_hashes["syntax_reader"]
            and res.get("semantic_exporter_sha256")==tool_hashes["semantic_reader"]
            and res.get("compiler_sha256")==tool_hashes["compiler"]
            and res.get("workspace_sha256")==exp["workspace_sha256"]
            and res.get("all_cargo_dependencies_pinned") is True
            and res.get("cargo_lock_provenance_sha256")==sha(verified/"cargo-lock-provenance.json")
            and res.get("workspace_cargo_lock_sha256")==tool_hashes["workspace_lock"]
            and res.get("cargo_lock_sha256")==sha(verified/"crate/Cargo.lock")
            and res.get("generated_rust_sha256")==sha(verified/"crate/src/lib.rs")
            and res.get("verify_profile")==("release" if release else "dev"),
            f"{spec.name}: native conversion or exact build dependency validation incomplete")
    audit=read(verified/"audit.json")
    require(res.get("native_audit_sha256")==sha(verified/"audit.json")
            and audit.get("emission_ok") is True and audit.get("diagnostics")==[]
            and audit.get("all_declarations")==res.get("all_declarations")==res.get("emitted_declarations"),
            f"{spec.name}: native declaration coverage incomplete")
    manifest=read(verified/"syntax/manifest.json")
    require(res.get("manifest_sha256")==sha(verified/"syntax/manifest.json")
            and manifest.get("workspace_sha256")==exp["workspace_sha256"]
            and manifest.get("syntax_exporter_sha256")==tool_hashes["syntax_reader"],
            f"{spec.name}: actual syntax manifest differs")
    files=exp["files"]
    decls=[]
    for row in manifest["files"]:
        file=relative(row["relative"]);info=files[file]
        data=regular(Path(row["source"]))
        require(digest(data)==info["staged_sha256"] and sha(Path(row["syntax"]))==row["syntax_sha256"],
                f"{spec.name}: selected source or parser report changed")
        for decl in read(Path(row["syntax"]))["declarations"]:
            a,b=decl["start"],decl["end"]
            name=decl.get("canonical")
            require(decl.get("kind")!="unsupported" and isinstance(name,str) and name
                    and type(a) is int and type(b) is int and 0<=a<b<=len(data),
                    f"{spec.name}: invalid emitted source declaration identity")
            data[a:b].decode("utf-8")
            decls.append((spec.revision,file,info["original_sha256"],a,b,decl["kind"],name))
    require(len(decls)==len(set(decls))==res["all_declarations"],"native declaration identity duplicates or count mismatch")
    tests=[];guards=[]
    if verify_tests:
        require(res.get("status")=="tested" and res.get("rust_verified") is True
                and res.get("verified_test_identities") is True and type(res.get("verified_tests")) is int
                and res["verified_tests"]>0,
                f"{spec.name}: original paired tests not complete")
        n=res["verified_tests"];counts=res["native_counts"]
        require(all(counts.get(k)==n for k in ("picked","executed","passed"))
                and all(counts.get(k)==0 for k in ("failed","refused","skipped")),
                f"{spec.name}: original native test result incomplete")
        ids=read(verified/"test-identities.json")
        require(ids.get("generated_rust_sha256")==res["generated_rust_sha256"]
                and ids.get("checked_workspace_sha256")==res["workspace_sha256"]
                and type(ids.get("identical_checked_names")) is int and ids["identical_checked_names"]==n
                and ids.get("actual_test_count")==n and ids.get("rust_passed")==n
                and len(ids.get("tests",[]))==n,
                f"{spec.name}: original test identities changed")
        for row in ids["tests"]:
            f=relative(row["source_file"]);info=files[f];a,b=row["source_span_utf8"]
            name=row["canonical_test_name"]
            key=(spec.revision,f,info["original_sha256"],a,b,"test",name)
            require(row.get("checked_source_sha256")==info["staged_sha256"] and row.get("rust_result")=="passed"
                    and key in set(decls),f"{spec.name}: test declaration not original identical")
            tests.append(key)
        budget=read(verified/"budget-identities.json")
        require(sha(verified/"budget-identities.json")==res.get("allocation_budget_audit_sha256")
                and budget.get("generated_sha256")==res["generated_rust_sha256"]
                and budget.get("workspace_sha256")==res["workspace_sha256"]
                and budget.get("projected_budget_guards")==res.get("original_allocation_budget_count")
                ==res.get("verified_allocation_budget_guards")==len(budget.get("guards",[])),
                f"{spec.name}: exact source allocation guard evidence differs")
        for g in budget["guards"]:
            f=relative(g["source_file"]);info=files[f];a,b=g["arg_span_utf8"]
            require(g.get("source_sha256")==info["staged_sha256"] and type(g["max_heap_allocs"]) is int
                    and type(a) is int and type(b) is int and 0<=a<b<=info["bytes"],
                    f"{spec.name}: invalid original budget identity")
            guards.append((spec.revision,f,info["original_sha256"],a,b,g["item"],g["max_heap_allocs"]))
        require(len(set(tests))==n and len(set(guards))==len(guards),f"{spec.name}: duplicate original tests/budget guards")
    else:
        require(res.get("status")=="translated" and res.get("rust_verified") is False,
                f"{spec.name}: no-test mode reported unexpected verification")
    return {"target":spec.name,"source_paths":sorted(files),"native_stage":stage,
            "semantic_batch_seconds":exp["batch_timing"]["wall_seconds"],
            "declarations":decls,"tests":tests,"guards":guards,
            "generated_rust_sha256":res["generated_rust_sha256"],
            "export_receipt_sha256":sha(export/"receipt.json"),
            "native_receipt_sha256":sha(verified/"receipt.json")}


def aggregate(rows):
    decls=Counter();tests=Counter();guards=Counter();files=set();limits={}
    for row in rows:
        decls.update(map(tuple,row["declarations"]))
        tests.update(map(tuple,row["tests"]))
        for g in map(tuple,row["guards"]):
            key=g[:-1]
            if key in limits and limits[key]!=g[-1]:raise TargetError("same original budget has inconsistent limits")
            limits[key]=g[-1];guards.update([g])
        files.update(row["source_paths"])
    return {"scopes":len(rows),"source_file_executions":sum(len(r["source_paths"]) for r in rows),
            "distinct_original_source_files":len(files),"declaration_executions":sum(decls.values()),
            "distinct_original_declarations":len(decls),"paired_test_executions":sum(tests.values()),
            "distinct_original_tests":len(tests),"guard_mappings":sum(guards.values()),
            "distinct_original_guards":len(guards),
            "actual_stage_checks":sum(r["native_stage"]["actual_check_rounds"] for r in rows),
            "actual_semantic_batch_invocations":len(rows),
            "overlapping_original_tests":[{"identity":list(k),"executions":v} for k,v in sorted(tests.items()) if v>1]}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for flag in ("source","blood","compiler","stage-exe","syntax-reader","semantic-reader","adapter-patch","native-emitter","out"):
        p.add_argument("--"+flag,required=True,type=lambda x:Path(x).resolve())
    p.add_argument("--target",action="append",type=lambda x:Path(x).resolve(),
                   help="repeat exact target spec; default four pinned Switchblade scopes")
    p.add_argument("--verify",action="store_true",help="explicitly run original trusted pure tests and corresponding Rust tests")
    p.add_argument("--release",action="store_true")
    p.add_argument("--cargo-target-dir",type=lambda x:Path(x).resolve(),help="optional trusted local reusable Cargo target cache")
    a=p.parse_args()
    if a.out.exists() or any(a.out.is_relative_to(x) for x in (REPO,a.source,a.blood)):
        p.error("fresh output outside all source checkouts required")
    if a.release and not a.verify:p.error("release requires paired verification")
    a.out.mkdir(parents=True)
    summary={"status":"incomplete","scope":"selected original native target pipeline only; not full app",
             "verify":a.verify,"profile":"release" if a.release else "dev","completed":[]}
    began=time.monotonic()
    save(a.out/"summary.json",summary)
    try:
        specs=a.target or [HERE/"targets"/f"{n}.json" for n in DEFAULTS]
        parsed=[Target.parse(read(path)) for path in specs]
        require(len(parsed)==len({x.name for x in parsed}) and len({x.revision for x in parsed})==1,
                "same pinned source revision and unique scopes required")
        tools={k:getattr(a,k) for k in ("compiler","stage_exe","syntax_reader","semantic_reader","adapter_patch","native_emitter")}
        hashes={k:sha(v) for k,v in tools.items()};hashes["workspace_lock"]=sha(REPO/"Cargo.lock")
        summary.update(tool_hashes=hashes,revision=parsed[0].revision,
                       targets=[{"name":x.name,"spec_sha256":sha(p)} for x,p in zip(parsed,specs)])
        save(a.out/"summary.json",summary)
        env={**os.environ,"CARGO_TARGET_DIR":str(a.cargo_target_dir or a.out/"cargo-target"),
             "BLOOD_JOBS":"1","BLOOD_THREADS":"1","B2R_JOBS":"1","CARGO_BUILD_JOBS":"1"}
        rows=[]
        for target,spec in zip(parsed,specs,strict=True):
            require(all(sha(v)==hashes[k] for k,v in tools.items()) and sha(REPO/"Cargo.lock")==hashes["workspace_lock"],
                    "native toolchain input changed during unified run")
            scope=a.out/target.name;scope.mkdir()
            start=time.monotonic()
            commands=[
                [sys.executable,"-E","-B",HERE/"target.py","--source",a.source,"--target",spec,
                 "--blood",a.blood,"--compiler",a.compiler,"--out",scope/"export","--export-only","--batch-reader",
                 "--native-stage-exe",a.stage_exe,"--stage-indexer",a.syntax_reader,
                 "--exporter",a.semantic_reader,"--adapter-patch",a.adapter_patch],
                [sys.executable,"-E","-B",HERE/"target_native.py","--export-run",scope/"export",
                 "--native-emitter",a.native_emitter,"--syntax-reader",a.syntax_reader,
                 "--compiler",a.compiler,"--out",scope/"verified",
                 *(["--verify"] if a.verify else []),*(["--release"] if a.release else [])]]
            for tag,cmd in zip(("export","verify"),commands):
                with (scope/f"{tag}.stdout").open("wb") as stdout,(scope/f"{tag}.stderr").open("wb") as stderr:
                    child=subprocess.run(list(map(str,cmd)),cwd=REPO,env=env,stdout=stdout,stderr=stderr)
                require(child.returncode==0,f"{target.name} {tag} failed ({child.returncode}); see {scope}")
            row=verify_scope(scope,target,hashes,a.verify,a.release)
            row["wall_seconds"]=time.monotonic()-start;rows.append(row)
            save(scope/"verified-scope.json",row)
            summary["completed"]=[{k:v for k,v in r.items() if k not in ("declarations","tests","guards")} for r in rows]
            summary["report"]=aggregate(rows);summary["elapsed_seconds"]=time.monotonic()-began
            save(a.out/"summary.json",summary)
            print(target.name,"verified" if a.verify else "compiled",flush=True)
        require(all(sha(v)==hashes[k] for k,v in tools.items()) and sha(REPO/"Cargo.lock")==hashes["workspace_lock"],
                "native toolchain input changed")
        summary["status"]="tested" if a.verify else "checked-rust"
        print(json.dumps(summary["report"],sort_keys=True),flush=True)
    except (TargetError,FactsError,OSError,ValueError,KeyError,TypeError,subprocess.CalledProcessError) as exc:
        summary.update(status="incomplete",error=str(exc))
        raise SystemExit(str(exc)) from exc
    finally:
        summary["elapsed_seconds"]=time.monotonic()-began
        save(a.out/"summary.json",summary)


if __name__=="__main__":
    main()
