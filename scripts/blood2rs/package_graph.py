#!/usr/bin/env python3
"""Stage a checked pure multi-package Blood dependency graph and translate it.

The real source blobs and package manifests are never rewritten. A
temporary workspace selects exactly the requested package and its declared
dependencies. FFI, capabilities, native artifacts, entries and locked
external packages require their own adapter and are refused in this
mode. Failed dependencies block dependent Rust crates. No test code runs
unless --verify explicitly opts in to execution of trusted pure tests.
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib

import bparse
from target_closure import TargetError,digest,snapshot,wire
from target_workspace import array,fields,inventory,records
from checked_facts import workspace_digest

HERE=Path(__file__).resolve().parent
REPO=HERE.parent.parent
PIN=tomllib.loads((REPO/"conformance/upstream.toml").read_text())
BLOOD=PIN["commit"]
VERSION=PIN["tag"].removeprefix("v")


def crate_name(package):
    return "blood2rs_"+re.sub(r"[^A-Za-z0-9_]","_",package)


def graph_plan(files,root_package):
    graph=inventory(files,root_package)
    if graph["toolchain"]!=VERSION:raise TargetError("workspace requires a different Blood toolchain")
    order=graph["declared_dependency_order"]
    if graph["unresolved"]:raise TargetError(f"unknown package dependencies: {graph['unresolved']}")
    plan={}
    used=set()
    for name in order:
        if name in graph["locked"]:raise TargetError(f"{name}: external locked package requires its own checked adapter")
        member=graph["members"][name]
        path=member["path"]
        if (path.split("/")[0] in ("std","pkg") or any(
                f.startswith(path+"/") and f.endswith("/package.blood") and f!=path+"/package.blood"
                for f in files)):
            raise TargetError(f"{name}: nested or reserved source tree")
        tokens=bparse.lex(files[path+"/package.blood"].decode())
        manifest=fields(tokens,"Package")
        if (tokens[0].v!="Package" or manifest.keys()-{"name","version","caps","batches","deps"}
                or any(dep.keys()!={"name"} for dep in records(manifest,"deps","Dep"))):
            raise TargetError(f"{name}: unsupported package or dependency settings")
        if ("caps" not in manifest or array(manifest,"caps") or
                member["declares_ffi"] or member["allows_ffi"] or member["native_files"]):
            raise TargetError(f"{name}: entry, capability, FFI or native boundary is not a pure package")
        namespace=crate_name(name)
        if namespace in used:raise TargetError(f"generated crate-name collision: {name}")
        used.add(namespace)
        # Include transitive type/signature dependencies of declared dependencies.
        transitive=set()
        for dep in member["deps"]:
            if dep not in plan:raise TargetError(f"missing earlier package {dep}")
            transitive.add(dep)
            transitive.update(plan[dep]["dependencies"])
        plan[name]={"path":member["path"],"crate":namespace,
                    "direct_dependencies":member["deps"],
                    "dependencies":[d for d in order if d in transitive]}
    return graph,plan


def check_graph_report(status, plan):
    """A clean report must cover every staged package, not just one root."""
    if (not isinstance(status,dict) or status.get("ok") is not True
            or status.get("diagnostics") != [] or not isinstance(status.get("packages"),list)
            or any(not isinstance(x,str) for x in status["packages"])
            or len(set(status["packages"])) != len(status["packages"])
            or set(status["packages"]) != set(plan)
            or not isinstance(status.get("bindings"),str)
            or not re.fullmatch(r"[0-9a-f]{64}",status["bindings"])):
        raise TargetError("official graph check is partial, ambiguous or not clean")


def save(path,data):path.write_text(json.dumps(data,sort_keys=True,indent=2)+"\n")


def command(log,args,cwd,env):
    with log.open("wb") as file,log.with_suffix(".stderr").open("wb") as err:
        r=subprocess.run(list(map(str,args)),cwd=cwd,env=env,stdout=file,stderr=err)
    return r.returncode


def emit_one(config,out):
    """Separate process so the legacy generator's globals never leak packages."""
    import b2r,gen
    from target import output_paths
    from types import SimpleNamespace
    plan=json.loads(Path(config).read_text())
    pkg=plan["package"];deps=plan["dependencies"]
    b2r.CONF=b2r.Conf(pkg["crate"],pkg["path"],plan["name"],
                     {k:v["crate"] for k,v in deps.items()},zeroed=False)
    for name,entry in deps.items():
        b2r.EXTDIR[name]=(entry["path"],False,())
    gen.TOOLS[pkg["crate"]]=b2r.CONF
    paths={Path(f).relative_to(b2r.ROOT).as_posix():Path(f).read_bytes()
           for f in b2r.sources(pkg["path"],True)}
    expected={f.relative_to(b2r.ROOT).as_posix() for f in
              (Path(b2r.ROOT)/pkg["path"]).rglob("*.blood") if f.name!="package.blood"}
    if not expected or set(paths)!=expected:raise TargetError("partial or empty package source inventory")
    outputs=output_paths(SimpleNamespace(package=pkg["path"]),paths,gen.out_name)
    sys.argv=["gen.py",pkg["crate"],str(out)]
    gen.main()
    for path,data in paths.items():
        if (Path(b2r.ROOT)/path).read_bytes()!=data:raise TargetError(f"source changed: {path}")
    for name in ("messages.txt","omitted.txt"):
        if (out/name).read_text().strip():raise TargetError(f"translation not clean: {out/name}")
    for path,name in outputs.items():
        if not (out/name).is_file():raise TargetError(f"missing translated file: {path}")
    save(out.parent/"source-outputs.json",outputs)


def main():
    if len(sys.argv)==4 and sys.argv[1]=="--emit-one":
        try:emit_one(sys.argv[2],Path(sys.argv[3]))
        except (TargetError,bparse.SyntaxErr) as ex:raise SystemExit(str(ex)) from ex
        return 0
    p=argparse.ArgumentParser(description=__doc__)
    for item in ("source","blood","compiler","out"):p.add_argument("--"+item,type=lambda x:Path(x).resolve(),required=True)
    p.add_argument("--revision",required=True)
    p.add_argument("--root-package",required=True)
    p.add_argument("--stage-only",action="store_true")
    p.add_argument("--verify",action="store_true",
                   help="run trusted pure Blood and Rust test suites; requires tests in every package")
    p.add_argument("--release",action="store_true",
                   help="use native release and Cargo release consistently with --verify")
    p.add_argument("--cache",type=lambda x:Path(x).resolve(),
                   help="trusted external parser cache (contains pickle files)")
    p.add_argument("--cargo-target-dir",type=lambda x:Path(x).resolve(),
                   help="local Cargo target cache for reuse, outside inputs")
    a=p.parse_args()
    if a.stage_only and a.verify:p.error("--stage-only conflicts with --verify")
    if a.release and not a.verify:p.error("--release requires --verify")
    cargo_flags=["--release"] if a.release else []
    if a.out.exists() or any(a.out.is_relative_to(d) for d in (REPO,a.source,a.blood)):
        p.error("choose a fresh directory outside the inputs")
    if not re.fullmatch(r"(?:[0-9a-f]{40}|[0-9a-f]{64})",a.revision):p.error("need an exact source commit")
    a.out.mkdir(parents=True)
    summary={"status":"incomplete","scope":"pure declared package graph; check and Rust compilation only; no app/host execution",
             "revision":a.revision,"compiler_sha":BLOOD,"packages":{}}
    if a.verify:
        summary.update(scope="trusted pure graph and its unit tests only; no app or host execution",
                       verify_profile="release" if a.release else "dev")
    save(a.out/"receipt.json",summary)
    try:
        if not re.fullmatch(rf"blood {re.escape(VERSION)}(?:\s+.*)?",
               subprocess.check_output([str(a.compiler),"--version"],text=True).strip()):
            raise TargetError("wrong official compiler version")
        summary["compiler_sha256"]=digest(a.compiler.read_bytes())
        files=snapshot(a.source,a.revision,None)
        graph,plan=graph_plan(files,a.root_package)
        summary["package_order"]=list(plan)
        summary["plan"]=plan
        root=a.out/"pinned"
        root.mkdir()
        paths={path:data for path,data in files.items()
               if any(path.startswith(pkg["path"]+"/") for pkg in plan.values())}
        for path,data in paths.items():
            dest=root/path
            dest.parent.mkdir(parents=True,exist_ok=True)
            dest.write_bytes(data)
        members=[pkg["path"] for pkg in plan.values()]
        def write_workspace(std=False):
            ms=(["std"]+members) if std else members
            (root/"workspace.blood").write_text(f'Workspace {{ toolchain: "{VERSION}", members: {json.dumps(ms)} }}\n')
        write_workspace()
        workspace=(root/"workspace.blood").read_bytes()
        subprocess.run(["git","init","-q",str(root)],check=True)
        summary["original_file_sha256"]={k:digest(v) for k,v in sorted(paths.items())}
        save(a.out/"receipt.json",summary)
        env={**os.environ,"BLOOD_CACHE_DIR":str(a.out/"check-cache"),"BLOOD_TOOLCHAIN":"local","BLOOD_TOOLCHAIN_AUTO":"0",
             "BLOOD_STD_STORE":str(a.compiler.parent/"std-store"),"BLOOD_JOBS":"1","BLOOD_THREADS":"1","BLOOD_QUERY_CACHE_MB":"128",
             "B2R_JOBS":"1","CARGO_BUILD_JOBS":"1"}
        clean=command(a.out/"blood-check.log",[a.compiler,"check","--offline","--all-errors","--json",
            "--db",a.out/"check-db"],root,env)
        if clean:raise TargetError("official compiler refused the staged graph; see blood-check.log")
        status=wire((a.out/"blood-check.log").read_bytes())
        if ((root/"workspace.blood").read_bytes()!=workspace
                or any((root/path).read_bytes()!=data for path,data in paths.items())):
            raise TargetError("the official checker changed a tracked source blob")
        check_graph_report(status,plan)
        summary["checked_packages"]=status["packages"]
        summary["bindings"]=status["bindings"]
        summary["checked"]=True
        summary["status"]="checked"
        save(a.out/"receipt.json",summary)
        if a.stage_only:return 0
        for path,data in snapshot(a.blood,BLOOD,"std").items():
            dest=root/path;dest.parent.mkdir(parents=True,exist_ok=True);dest.write_bytes(data)
        write_workspace(True)
        (root/"pkg/html").mkdir(parents=True,exist_ok=True)
        (a.out/"toolchain").symlink_to(a.compiler.parent,target_is_directory=True)
        staged_sha=workspace_digest(root)
        summary["staged_workspace_sha256"]=staged_sha
        crates=a.out/"crates";crates.mkdir()
        failures=False
        for name,pkg in plan.items():
            row={"status":"incomplete"};summary["packages"][name]=row
            if any(summary["packages"][dep]["status"]!="checked-rust" for dep in pkg["dependencies"]):
                row.update(status="blocked",reason="dependency did not produce checked Rust");failures=True
                save(a.out/"receipt.json",summary);continue
            crate=crates/pkg["crate"];crate.mkdir()
            config=crate/"config.json"
            deps={n:plan[n] for n in pkg["dependencies"]}
            save(config,{"name":name,"package":pkg,"dependencies":deps})
            child={k:v for k,v in env.items() if not k.startswith("B2R_")}
            child.update(BLOOD_STD_STORE="0",BLOOD_DIR=str(a.out),B2R_WORK=str(crate/"work"),
                         B2R_CACHE=str(a.cache or a.out/"parser-cache"),B2R_MADE=str(a.out),B2R_STRICT_SOURCE="1",B2R_JOBS="1")
            result=command(crate/"generate.log",[sys.executable,Path(__file__).resolve(),"--emit-one",config,crate/"src"],REPO,child)
            if result:
                row.update(status="translation-refused",exit=result);failures=True
            else:
                template=(HERE/"root.rs.in").read_text().split("\n",1)[1]
                (crate/"src/lib.rs").write_text(f"//! Generated from {name}.\n#![forbid(unsafe_code)]\n"+template)
                manifest=f'[package]\nname="{pkg["crate"]}"\nversion="0.0.0"\nedition="2024"\npublish=false\n[workspace]\n[dependencies]\nheme-rt={{path={json.dumps(str(REPO/"crates/heme-rt"))}}}\n'
                for dep in deps.values():
                    manifest+=f'{dep["crate"]}={{path="../{dep["crate"]}"}}\n'
                (crate/"Cargo.toml").write_text(manifest)
                cargo=command(crate/"cargo-check.log",["cargo","check","--offline","--all-targets",*cargo_flags],crate,
                              {**env,"CARGO_TARGET_DIR":str(a.cargo_target_dir or a.out/"cargo-target")})
                row["rust_sha256"]={p.relative_to(crate/"src").as_posix():digest(p.read_bytes())
                                      for p in sorted((crate/"src").rglob("*.rs"))}
                row["status"]="rust-refused" if cargo else "checked-rust"
                if not cargo:
                    row["manifest_sha256"]=digest((crate/"Cargo.toml").read_bytes())
                    row["lock_sha256"]=digest((crate/"Cargo.lock").read_bytes())
                    row["outputs_sha256"]=digest((crate/"source-outputs.json").read_bytes())
                failures|=bool(cargo)
            if workspace_digest(root)!=staged_sha:raise TargetError("staged sources changed during translation")
            save(a.out/"receipt.json",summary)
        summary["graph_compiled"]=not failures
        summary["status"]="incomplete" if failures else ("verifying" if a.verify else "checked-rust-graph")
        save(a.out/"receipt.json",summary)
        if not failures and a.verify:
            from graph_verify import verify_graph
            verify_graph(a,paths,workspace,env,summary,save)
        return int(failures)
    except KeyboardInterrupt:
        summary.update(status="incomplete",error="interrupted")
        save(a.out/"receipt.json",summary);return 130
    except (TargetError,bparse.SyntaxErr,subprocess.CalledProcessError,OSError,ValueError) as ex:
        summary.update(status="incomplete",error=str(ex));save(a.out/"receipt.json",summary)
        print(str(ex),file=sys.stderr);return 1


if __name__=="__main__":raise SystemExit(main())
