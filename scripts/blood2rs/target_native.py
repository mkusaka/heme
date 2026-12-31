#!/usr/bin/env python3
"""Translate a checked target export with the Blood-native emitter, without Python code generation.

The Python part only validates receipts, optionally runs the pinned parser
projection, prepares a Cargo manifest, and verifies the original test
identities. The checked source is never modified and emitted Rust is never
rewritten. This is a bounded pure target workflow, not a host app runner.
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys

from checked_facts import FactsError, workspace_digest
from target import (BLOOD, HERE, REPO, VERSION, leaf_manifest, read_export,
                    run, save, validate_surface, verify_native, verify_rust)
from target_closure import TargetError, digest, relative, wire

NATIVE = HERE / "native"
RUNTIME = {"heme-math", "heme-rt"}


def regular(path):
    if path.resolve() != path or not path.is_file():
        raise TargetError(f"invalid or linked file: {path}")
    return path.read_bytes()


def sources_for_export(export):
    receipt = wire(regular(export / "receipt.json"))
    if (type(receipt) is not dict or receipt.get("compiler_sha") != BLOOD
            or receipt.get("status") != "exported" or receipt.get("checked") is not True
            or type(receipt.get("files")) is not dict or not receipt["files"]):
        raise TargetError("native translation requires a checked target export, not arbitrary JSON")
    root = export / "pinned"
    sources = {}
    for path, info in receipt["files"].items():
        data = regular(root / relative(path))
        if not isinstance(info, dict) or info.get("staged_sha256") != digest(data):
            raise TargetError(f"source changed since the checked export: {path}")
        sources[path] = data
    # This independently checks all report bytes, exact selected-file set,
    # original workspace and identity fields in the existing target receipt.
    reports = read_export(export, sources, receipt)
    if not reports or set(reports) != set(sources):
        raise TargetError("incomplete checked export")
    return receipt, sources


def validate_projection(original, projected, source_bytes, new_reader_sha=None):
    """A refreshed parser report may not change any semantic report identity."""
    if (type(projected) is not dict
            or type(projected.get("version")) is not int or projected["version"] != 1
            or any(projected.get(k) != original.get(k) for k in
                   ("workspace_root", "workspace_sha256", "exporter_sha256"))
            or projected.get("semantic_exporter_sha256", projected["exporter_sha256"]) != original["exporter_sha256"]
            or projected.get("syntax_exporter_sha256", projected["exporter_sha256"]) !=
               (new_reader_sha or original["exporter_sha256"])
            or type(projected.get("files")) is not list
            or len(projected["files"]) != len(source_bytes)):
        raise TargetError("native parser projection identity differs from the checked export")
    keys = ("relative", "source", "facts", "facts_sha256")
    for old, new, path in zip(original["files"], projected["files"], sorted(source_bytes), strict=True):
        if (type(new) is not dict or old.get("relative") != path
                or any(new.get(k) != old.get(k) for k in keys)):
            raise TargetError(f"{path}: parser projection changed semantic report identity")
        semantic = regular(Path(new["facts"]))
        syntax = regular(Path(new["syntax"]))
        if (digest(semantic) != new["facts_sha256"] or digest(syntax) != new.get("syntax_sha256")
                or regular(Path(new["source"])) != source_bytes[path]):
            raise TargetError(f"{path}: source or report bytes changed")
        validate_surface(wire(syntax), path, source_bytes[path])


def audit_roots(audit, manifest):
    decls = sum(len(wire(regular(Path(row["syntax"])))["declarations"])
                for row in manifest["files"])
    if (type(audit) is not dict or type(audit.get("schema")) is not int or audit["schema"] != 1
            or audit.get("emission_ok") is not True or audit.get("rust_verified") is not False
            or audit.get("diagnostics") != [] or audit.get("source_files") != len(manifest["files"])
            or audit.get("all_declarations") != decls or not decls
            or audit.get("workspace_sha256") != manifest["workspace_sha256"]
            or audit.get("semantic_exporter_sha256") !=
               manifest.get("semantic_exporter_sha256", manifest["exporter_sha256"])
            or audit.get("syntax_exporter_sha256") !=
               manifest.get("syntax_exporter_sha256", manifest["exporter_sha256"])):
        raise TargetError("native emitter did not report a complete audited declaration set")
    roots = audit.get("requested_roots")
    def labels(values):
        return (type(values) is list and len(values)==decls and
                all(isinstance(root,str) and root and "\n" not in root and "\0" not in root
                    for root in values) and len(set(values))==decls)
    if (not labels(roots) or not labels(audit.get("selected")) or not labels(audit.get("emitted"))
            or set(audit["selected"])!=set(roots) or set(audit["emitted"])!=set(roots)):
        raise TargetError("native emitter did not emit every requested original declaration")
    runtime = audit.get("runtime_crates")
    if (type(runtime) is not list or any(not isinstance(k, str) or k not in RUNTIME for k in runtime)
            or len(set(runtime)) != len(runtime)):
        raise TargetError("native emitter requires unreviewed runtime crates")
    return roots, runtime



def allocation_projection(manifest, source_bytes):
    """Independent raw-source/Surface proof: an older report must never drop a budget."""
    from budget_projection import verify_source
    receipts=[]
    for row in manifest["files"]:
        path=row["relative"]
        audit=verify_source(path,source_bytes[path],wire(regular(Path(row["syntax"]))))
        if audit["diagnostics"]:
            raise TargetError(f"{path}: incomplete original allocation-budget projection: {audit['diagnostics']}")
        for result in audit["receipts"]:
            if result.get("policy")!="supported":
                raise TargetError(f"{path}: unsupported original allocation-budget policy")
            receipts.append((path,result))
    return receipts


def validate_budget_audit(audit, expected):
    budgets=audit.get("test_budgets", [])
    if type(budgets) is not list or len(budgets)!=len(expected):
        raise TargetError("native emitter omitted original allocation-budget guards")
    found={}
    labels=set(audit["emitted"])
    for path,row in expected:
        name=row["canonical"] or row["name"]
        label=name if name in labels else path+"::"+name
        if label not in labels or label in found:
            raise TargetError("ambiguous native allocation-budget owner")
        found[label]=row["max_heap_allocs"]
    observed={}
    for row in budgets:
        if (type(row) is not dict or set(row)!={"item","rust_name","max_heap_allocs"}
                or not isinstance(row["item"],str) or row["item"] in observed
                or not isinstance(row["rust_name"],str) or not row["rust_name"]
                or type(row["max_heap_allocs"]) is not int):
            raise TargetError("invalid or ambiguous native allocation-budget audit")
        observed[row["item"]]=row["max_heap_allocs"]
    if observed!=found:
        raise TargetError("native allocation-budget audit differs from original projection")
    return len(expected)


def oracle(out, export, source, files, tests, compiler, *, release):
    """Independent original Blood test execution, as in the Python target path."""
    package = relative(source["package"])
    root = export / "pinned"
    stage = out / "oracle"
    stage.mkdir()
    subprocess.run(["git", "init", "-q", str(stage)], check=True)
    manifest = regular(root / package / "package.blood")
    if digest(manifest) != source["package_manifest"]["sha256"]:
        raise TargetError("original package manifest changed")
    # A target source slice is checked as a capability-free library.
    # Do not run the normal GUI/host entry or arbitrary package commands.
    from target_workspace import fields, string
    import bparse
    record = fields(bparse.lex(manifest.decode()), "Package")
    class Leaf:
        namespace = string(record, "name")
    leaf_manifest(Leaf, manifest)
    for rel, data in [*files.items(), (package + "/package.blood", manifest)]:
        if regular(root / rel) != data:
            raise TargetError(f"original source changed: {rel}")
        dest = stage / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
    (stage / "workspace.blood").write_text(
        f'Workspace {{ toolchain: "{VERSION}", members: ["{package}"] }}\n')
    env = dict(os.environ, BLOOD_DIR=str(out), BLOOD_CACHE_DIR=str(out / "oracle-cache"),
               BLOOD_TOOLCHAIN="local", BLOOD_TOOLCHAIN_AUTO="0",
               BLOOD_STD_STORE=str(compiler.parent / "std-store"), BLOOD_NO_VERDICT_CACHE="1",
               BLOOD_JOBS="1", BLOOD_THREADS="1", BLOOD_QUERY_CACHE_MB="128")
    profile = ["--release"] if release else []
    raw = run(out, "blood-test", [compiler, "test", "--offline", "--engine", "native",
                                  *profile, "--json", "--no-color", "--db", out / "oracle-db"], stage, env)
    return verify_native(tests, wire(raw), release=release)


def runtime_snapshot():
    """Hash the local pinned runtime sources (not build outputs or arbitrary caches)."""
    roots=("heme-rt","heme-math","heme-alloc","heme-blake3","heme-simd")
    files={"Cargo.toml":digest(regular(REPO/"Cargo.toml")),
           "Cargo.lock":digest(regular(REPO/"Cargo.lock"))}
    for name in roots:
        top=REPO/"crates"/name
        for directory,dirs,paths in os.walk(top,followlinks=False):
            base=Path(directory)
            dirs[:]=sorted(d for d in dirs if d not in ("target",".git","__pycache__"))
            if any((base/d).is_symlink() for d in dirs):
                raise TargetError("linked runtime source tree")
            for filename in sorted(paths):
                path=base/filename
                files[path.relative_to(REPO).as_posix()]=digest(regular(path))
    return digest(json.dumps(files,sort_keys=True,separators=(",",":")).encode())


def run_target(args, out, result):
    source, files = sources_for_export(args.export_run)
    source_receipt_sha=digest(regular(args.export_run/"receipt.json"))
    original_manifest_path = args.export_run / "native" / "manifest.json"
    original_manifest = wire(regular(original_manifest_path))
    exe_sha = digest(args.native_emitter.read_bytes())
    runtime_sha=runtime_snapshot()
    if (args.compiler.name != "blood" or digest(args.compiler.read_bytes()) != source["compiler_sha256"]
            or not re.fullmatch(rf"blood {re.escape(VERSION)}(?:\s+.*)?",
                                run(out,"version",[args.compiler,"--version"],out).strip())):
        raise TargetError(f"expected the same official Blood {VERSION} toolchain used to check the source")
    result.update(target=source["target"],revision=source["revision"],
                  compiler_sha=BLOOD,compiler_sha256=source["compiler_sha256"],
                  workspace_sha256=source["workspace_sha256"],spec_sha256=source["spec_sha256"],
                  prior_export_manifest_sha256=digest(regular(original_manifest_path)),
                  adapter_patch_sha256=source["adapter_patch_sha256"],native_emitter_sha256=exe_sha,
                  runtime_source_sha256=runtime_sha,
                  source_files=source["files"],verify_profile="release" if args.release else "dev",
                  dependency_workspace_sha256=source["workspace_sha256"],checked=True,
                  source_export_receipt_sha256=source_receipt_sha)
    if source.get("native_stage"):
        if source.get("stage_engine")!="blood-native" or source["native_stage"].get("origin")!="fresh-blood-native-prepare":
            raise TargetError("unrecognized native staging origin")
        result["stage_engine"]="blood-native"
        result["native_stage"]=source["native_stage"]
    manifest_path=original_manifest_path
    syntax_sha=None
    if args.syntax_reader:
        syntax_sha=digest(args.syntax_reader.read_bytes())
        run(out,"reproject",[sys.executable,"-E","-B",NATIVE/"compiler/reproject_syntax.py",
                             "--manifest",original_manifest_path,"--reader",args.syntax_reader,
                             "--out",out/"syntax"],out)
        manifest_path=out/"syntax/manifest.json"
    projected=wire(regular(manifest_path))
    validate_projection(original_manifest,projected,files,syntax_sha)
    # Preserve the actual new solver receipt in a user-visible run ledger,
    # independently of whether the native emitter uses a particular fact.
    # Never report a ValueBody as checked from a typed-only declaration.
    from checked_facts import value_body_provenance,is_value_body_patch
    from collections import Counter
    actual_value_bodies={}
    for row in projected["files"]:
        facts=wire(regular(Path(row["facts"])))
        markers=value_body_provenance(facts,row["relative"],files[row["relative"]],
                                     required=is_value_body_patch(source["adapter_patch_sha256"]))
        if "access_body_kinds" in facts:
            actual_value_bodies[row["relative"]]={
                "facts_sha256":row["facts_sha256"],
                "value_checked_bodies":markers,
                "access_observation_counts":dict(sorted(Counter(
                    o["kind"] for o in facts["access_body_kinds"]).items()))}
    if actual_value_bodies:
        result["actual_value_body_evidence"]=actual_value_bodies
    result.update(manifest_sha256=digest(regular(manifest_path)),
                  semantic_exporter_sha256=projected.get("semantic_exporter_sha256",projected["exporter_sha256"]),
                  syntax_exporter_sha256=projected.get("syntax_exporter_sha256",projected["exporter_sha256"]))
    expected_budgets=allocation_projection(projected,files)
    result["original_allocation_budget_count"]=len(expected_budgets)
    save(out/"receipt.json",result)
    run(out,"native-audit",[args.native_emitter,"--audit",manifest_path,out/"audit.json"],out)
    audited=wire(regular(out/"audit.json"))
    roots,runtime=audit_roots(audited,projected)
    budget_count=validate_budget_audit(audited,expected_budgets)
    result.update(all_declarations=len(roots),runtime_crates=runtime,
                  native_allocation_budget_guards=budget_count,
                  native_audit_sha256=digest(regular(out/"audit.json")))
    crate=out/"crate"
    (crate/"src").mkdir(parents=True)
    generated=crate/"src/lib.rs"
    run(out,"native-generate",[args.native_emitter,"--manifest",manifest_path,generated,*roots],out)
    raw=regular(generated)
    if (not raw or not raw.startswith(b"// Blood-native blood2rs output;")
            or raw.splitlines()[1:2]!=[b"#![forbid(unsafe_code)]"]):
        raise TargetError("native converter did not produce the expected unsafe-forbidden Rust module")
    result.update(emitted_declarations=len(roots),generated_rust_sha256=digest(raw),
                  status="translated")
    deps="".join(f"{name} = {{ path = {json.dumps(str(REPO/'crates'/name))} }}\n" for name in runtime)
    (crate/"Cargo.toml").write_text(
        f'[workspace]\n[package]\nname = "native-blood2rs-target"\nversion = "0.0.0"\n'
        f'edition = "2024"\npublish = false\n[dependencies]\n{deps}')
    save(out/"receipt.json",result)
    # Resolve only against the exact pinned Heme lock. Offline alone does
    # not prevent selecting a newer compatible crate from an existing cache.
    from cargo_lock_provenance import verify as verify_cargo_lock
    base_lock=regular(REPO/"Cargo.lock")
    (crate/"Cargo.lock").write_bytes(base_lock)
    metadata=wire(run(out,"cargo-resolve",["cargo","metadata","--offline","--format-version","1"],crate))
    lock_bytes=regular(crate/"Cargo.lock")
    lock_receipt=verify_cargo_lock(base_lock,lock_bytes,metadata,crate,REPO)
    save(out/"cargo-lock-provenance.json",lock_receipt)
    result["cargo_lock_provenance_sha256"]=digest(regular(out/"cargo-lock-provenance.json"))
    result["workspace_cargo_lock_sha256"]=lock_receipt["workspace_lock_sha256"]
    result["all_cargo_dependencies_pinned"]=True
    save(out/"receipt.json",result)
    profile=["--release"] if args.release else []
    run(out,"cargo-check",["cargo","check","--offline","--locked","--all-targets",*profile],crate)
    result["cargo_check"]=True
    save(out/"receipt.json",result)
    if args.verify:
        # The Rust test listing and actual pass list are checked against
        # the original compiler Surface names, spans and checked bodies.
        command=["cargo","test","--offline","--locked","--lib",*profile,"--"]
        run(out,"rust-list",[*command,"--list"],crate)
        rust=run(out,"rust-test",[*command,"--format","pretty","--color","never","--test-threads=1"],crate)
        run(out,"test-identities",[sys.executable,"-E","-B",NATIVE/"tests/verify_test_identities.py",
                                  manifest_path,generated,out/"rust-list.stdout",out/"rust-test.stdout",
                                  out/"test-identities.json"],out)
        ids=wire(regular(out/"test-identities.json"))
        if (ids.get("generated_rust_sha256")!=result["generated_rust_sha256"]
                or ids.get("checked_workspace_sha256")!=source["workspace_sha256"]):
            raise TargetError("native test identity report differs")
        tests=[dict(source=t["source_file"],blood=t["canonical_test_name"],rust=t["rust_test_id"])
               for t in ids["tests"]]
        verify_rust(tests,rust)
        run(out,"budget-identities",[sys.executable,"-E","-B",NATIVE/"tests/verify_budget_identities.py",
                                    manifest_path,out/"audit.json",generated,out/"rust-test.stdout",
                                    out/"budget-identities.json"],out)
        budgets=wire(regular(out/"budget-identities.json"))
        if (budgets.get("workspace_sha256")!=source["workspace_sha256"]
                or budgets.get("generated_sha256")!=result["generated_rust_sha256"]
                or budgets.get("projected_budget_guards")!=budget_count
                or budgets.get("actual_original_rust_tests_passed")!=len(tests)):
            raise TargetError("native allocation-budget identity report differs")
        result.update(verified_allocation_budget_guards=budget_count,
                      allocation_budget_audit_sha256=digest(regular(out/"budget-identities.json")))
        result["native_counts"]=oracle(out,args.export_run,source,files,tests,args.compiler,release=args.release)
        result.update(verified_tests=len(tests),verified_test_identities=True,status="tested")
    validate_projection(original_manifest,projected,files,syntax_sha)
    if (workspace_digest(Path(projected["workspace_root"]))!=source["workspace_sha256"]
            or runtime_snapshot()!=runtime_sha
            or digest(args.native_emitter.read_bytes())!=exe_sha
            or (args.syntax_reader and digest(args.syntax_reader.read_bytes())!=syntax_sha)
            or digest(regular(generated))!=result["generated_rust_sha256"]
            or digest(regular(manifest_path))!=result["manifest_sha256"]
            or regular(crate/"Cargo.lock")!=lock_bytes or regular(REPO/"Cargo.lock")!=base_lock
            or digest(regular(args.export_run/"receipt.json"))!=source_receipt_sha
            or digest(args.compiler.read_bytes())!=source["compiler_sha256"]):
        raise TargetError("source, reader, manifest or emitted Rust changed during verification")
    result["cargo_manifest_sha256"]=digest(regular(crate/"Cargo.toml"))
    result["cargo_lock_sha256"]=digest(regular(crate/"Cargo.lock"))
    result["rust_verified"]=args.verify


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for flag in ("export-run","native-emitter","compiler","out"):
        p.add_argument("--"+flag,required=True,type=lambda s:Path(s).resolve())
    p.add_argument("--syntax-reader",type=lambda s:Path(s).resolve(),
                   help="trusted independent compiler parser (needed to project original test items)")
    p.add_argument("--verify",action="store_true",help="run only the explicitly checked pure target tests")
    p.add_argument("--release",action="store_true",help="check and, if requested, test both languages in release")
    args=p.parse_args()
    out=args.out
    if out.exists() or out.is_relative_to(REPO) or out.is_relative_to(args.export_run):
        p.error("choose a fresh output directory outside the Heme and checked workspaces")
    out.mkdir(parents=True)
    result={"status":"incomplete","checked":False,"rust_verified":False}
    try:
        run_target(args,out,result)
    except KeyboardInterrupt:
        result["status"]="interrupted"
        raise SystemExit(130) from None
    except (TargetError,FactsError,OSError,ValueError,KeyError,TypeError,subprocess.CalledProcessError) as exc:
        result.update(status="incomplete",error=str(exc),rust_verified=False)
        raise SystemExit(str(exc)) from exc
    finally:
        save(out/"receipt.json",result)
    print(result["target"],result["status"],result["emitted_declarations"],"declarations; receipt:",out/"receipt.json")


if __name__=="__main__":
    main()
