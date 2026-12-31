#!/usr/bin/env python3
"""Compare an actual Blood compiler C derive with a Rust concrete storage layout.

The initial supported scope is a scalar-only, non-generic original ABI
type in a package declaring its pure local abi dependency. Preserve the
declaration and namespace byte slices and the entire pinned abi package.
Only the compiler's official offline check/show-expanded commands and
C/Rust declaration-only compiler checks run; never a generated or host
program. This is distinct from checking a committed host header or a
callable FFI ABI.
"""
import argparse
from collections import defaultdict
import json
import os
from pathlib import Path
import re
import subprocess

import bparse
from abi_layout import Layouts, abi_declarations, assertions, compare, SIZE, ALIGN, OFF
from checked_facts import workspace_digest
from parser_expansion import requested_targets, _impl
from target import BLOOD, VERSION, leaf_manifest, run, save
from target_closure import TargetError, declarations, digest, mask, relative, snapshot, wire
from target_workspace import fields, records, string


def pure_stage(source, revision, package, target, out):
    package=relative(package)
    if not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_.]*",target):
        raise TargetError("expected exact qualified ABI type")
    src=snapshot(source,revision,package)
    abi=snapshot(source,revision,"libs/abi")
    abi_manifest=abi["libs/abi/package.blood"]
    # The vendored deriver library is the literal original capability-free
    # leaf package; no foreign code, entry or additional dependencies.
    class Abi:
        namespace="abi"
    leaf_manifest(Abi,abi_manifest)
    for p in abi:
        if not p.endswith(".blood"):
            raise TargetError("unreviewed abi source file")
    manifest=fields(bparse.lex(src[package+"/package.blood"].decode()),"Package")
    name=string(manifest,"name")
    if name=="abi" or not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_.]*",name):
        raise TargetError("unsupported selected package")
    deps=[dep for dep in records(manifest,"deps","Dep") if string(dep,"name")=="abi"]
    if len(deps)!=1 or set(deps[0])!={"name"}:
        raise TargetError("original package does not have the reviewed local abi dependency")
    all_types=abi_declarations(src)
    if target not in all_types or not target.startswith(name+"."):
        raise TargetError("ABI target not declared in this original package")
    layouts=Layouts(all_types);layout=layouts.layout(target)
    if set(layouts.done)!={target} or layouts.vectors:
        raise TargetError("initial ABI derive gate requires one scalar-only layout with no nominal dependencies")
    path,item=all_types[target]
    ns,index=declarations(path,src[path])
    selected=[d for d in index if d.kind==item.k and d.name==item.name and
              (d.start,d.end)==(item.start,item.end)]
    if len(selected)!=1:
        raise TargetError("ABI target source range is not unique")
    chosen=mask(src[path],[*ns,(item.start,item.end)])
    staged=abi|{path:chosen}
    staged[package+"/package.blood"]=(f'Package {{ name: "{name}", version: "0.1.0", caps: [], '
        f'deps: [Dep {{ name: "abi" }}] }}\n').encode()
    staged["workspace.blood"]=(f'Workspace {{ toolchain: "{VERSION}", members: ["libs/abi", "{package}"] }}\n').encode()
    root=out/"pinned"
    root.mkdir()
    subprocess.run(["git","init","-q",str(root)],check=True)
    for p,data in staged.items():
        f=root/p;f.parent.mkdir(parents=True,exist_ok=True);f.write_bytes(data)
    receipt=dict(status="staged",revision=revision,package=package,namespace=name,target=target,
                 compiler_sha=BLOOD,source_file=path,original_source_sha256=digest(src[path]),
                 staged_source_sha256=digest(chosen),original_span=[item.start,item.end],
                 abi_original_package_sha256=digest(abi_manifest),
                 source_files={p:digest(data)for p,data in sorted(staged.items())},
                 workspace_sha256=workspace_digest(root),
                 layout=dict(size=layout["size"],align=layout["align"],
                             offsets=layout["offsets"],variants=layout["variants"]),
                 scope="official generated C storage declaration versus Rust; not tracked-host ABI")
    save(out/"receipt.json",receipt)
    return root,receipt,layout,layouts.rust_names[target],chosen,staged


def literal_c_decl(source, raw, target):
    # The requested concrete source type and actual generated C member must
    # agree. This focused gate does not rely on or claim other derived traits.
    if requested_targets(source,source_sha256=digest(source),require=["abi.C"])!={target:{"abi.C"}}:
        raise TargetError("original ABI derive target does not match")
    report=wire(raw)
    if type(report) is dict and "ok" in report:
        if (report.get("ok") is not True or report.get("missing",[])!=[]
                or type(report.get("count")) is not int or report["count"]!=1
                or type(report.get("items")) is not list or len(report["items"])!=1):
            raise TargetError("partial multi-target ABI expansion")
        report=report["items"][0]
    if (type(report) is not dict or report.get("target")!=target or report.get("binding")!=target
            or type(report.get("count")) is not int or type(report.get("items")) is not list
            or report["count"]!=len(report["items"]) or not report["items"]):
        raise TargetError("compiler expansion target or count mismatch")
    expected=target.rpartition(".")[0]+".C_for_"+target.rpartition(".")[2]
    rows=report["items"]
    if (any(type(r) is not dict or not isinstance(r.get("binding"),str) or r.get("binding")!=r.get("name") for r in rows)
            or len({r["binding"] for r in rows})!=len(rows)):
        raise TargetError("duplicate or invalid compiler expansion item")
    found=[r for r in rows if r["binding"]==expected]
    if len(found)!=1:
        raise TargetError("missing exact generated abi.C.c_decl method")
    generated=_impl(target,found[0])
    if generated.trait!="abi.C" or generated.methods!=("c_decl",):
        raise TargetError("compiler generated unexpected C contract")
    items,_=bparse.parse_src(generated.source,strict=True)
    method=items[0].fns[0]
    body=method.body
    stmts=getattr(body,"stmts",[])
    if len(stmts)!=1 or stmts[0].k not in ("expr","return"):
        raise TargetError("generated C declaration is not a single literal")
    literal=getattr(stmts[0],"e",None)
    if (not isinstance(literal,bparse.N) or literal.k!="str" or not literal.parts
            or any(k!="s" or not isinstance(v,str) for k,v in literal.parts)):
        raise TargetError("generated abi.C declaration is not static text")
    # The parser stores the string's original escape spelling; decode it
    # with the same strict literal decoder used for compiler test titles.
    # Interpolation has already been disallowed above.
    from types import SimpleNamespace
    c=bparse._test_title(SimpleNamespace(k="str",v=literal.parts,holes=[],line=literal.line))
    if not c or "\x00" in c or any(line.lstrip().startswith("#") for line in c.splitlines()):
        raise TargetError("initial scalar-only ABI derive has unsupported C directives")
    return c,generated.source


def extracted_contract(c,name,layout):
    # Check the compiler's own assertions, including *every* field, against
    # the independent Rust storage projection. A C header absent from the
    # application does not turn this into a host-header check.
    def values(regex):
        return {int(n) for t,n in regex.findall(c) if t==name}
    offsets=defaultdict(set)
    for t,f,n in OFF.findall(c):
        if t==name:offsets[f].add(int(n))
    contract=dict(size=values(SIZE),align=values(ALIGN),offsets=offsets)
    if set(offsets)!=set(layout["offsets"]):
        raise TargetError("generated C layout omits or adds a field assertion")
    compare(layout,name,contract)


def verify(args,root,receipt,layout,rname,source_bytes,staged):
    compiler=args.compiler
    if compiler.name!="blood" or not re.fullmatch(rf"blood {re.escape(VERSION)}(?:\s+.*)?",
            run(args.out,"version",[compiler,"--version"],args.out).strip()):
        raise TargetError(f"expected official Blood {VERSION}")
    receipt["compiler_sha256"]=digest(compiler.read_bytes())
    env=dict(os.environ,BLOOD_DIR=str(args.out),BLOOD_CACHE_DIR=str(args.out/"cache"),
             BLOOD_TOOLCHAIN="local",BLOOD_TOOLCHAIN_AUTO="0",BLOOD_OFFLINE="1",BLOOD_STD_STORE=str(compiler.parent/"std-store"),
             BLOOD_JOBS="1",BLOOD_THREADS="1",BLOOD_QUERY_CACHE_MB="128")
    status=wire(run(args.out,"blood-check",[compiler,"--db",args.out/"db","check","--offline",
        "--all-errors","--json"],root,env))
    if (status.get("ok") is not True or status.get("stage")!="check" or status.get("diagnostics")!=[]
            or type(status.get("packages")) is not list or set(status["packages"])!={"abi",receipt["namespace"]}):
        raise TargetError("pure ABI derive workspace not checked")
    receipt["checked"]=True
    # Blood v0.0.28 show accepts no --offline flag; the verified offline
    # environment above controls toolchain/native archive policy (check still
    # takes the explicit flag). This isolated stage has only local members.
    raw=run(args.out,"expanded",[compiler,"--db",args.out/"db","show","--expanded",
        "--json",args.type],root,env).encode()
    if raw!=(args.out/"expanded.stdout").read_bytes():
        raise TargetError("expanded wire newline encoding differs")
    c,impl=literal_c_decl(source_bytes,raw,args.type)
    cname=args.type.rsplit(".",1)[-1]
    extracted_contract(c,cname,layout)
    ca,ra=assertions(layout,cname,rname)
    cfile=args.out/"derived.c";rsfile=args.out/"storage.rs"
    cfile.write_text("#include <stddef.h>\n#include <stdint.h>\n#include <stdbool.h>\n"+c+"\n"+"\n".join(ca)+"\n")
    rsfile.write_text("#![allow(non_camel_case_types)]\n"+layout["rust"]+"\n".join(ra)+"\n")
    (args.out/"original-expanded-impl.blood").write_text(impl)
    run(args.out,"clang",[args.clang,"-std=c11","--target=x86_64-unknown-linux-gnu","-fsyntax-only",cfile],args.out)
    run(args.out,"rustc",[args.rustc,"--edition=2024","--target=x86_64-unknown-linux-gnu",
        "--crate-type=lib","--emit=metadata","-o",args.out/"layout.rmeta",rsfile],args.out)
    if (workspace_digest(root)!=receipt["workspace_sha256"] or
            any((root/p).read_bytes()!=data for p,data in staged.items()) or
            digest(compiler.read_bytes())!=receipt["compiler_sha256"]):
        raise TargetError("original ABI stage or official compiler changed")
    receipt.update(status="derived-layout-verified",actual_expanded_sha256=digest(raw),
                   expanded_impl_sha256=digest(impl.encode()),c_declaration_sha256=digest(c.encode()),
                   clang_checked=True,rustc_checked=True,host_linked=False,host_executed=False)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--source",required=True,type=lambda x:Path(x).resolve())
    p.add_argument("--revision",required=True);p.add_argument("--package",required=True);p.add_argument("--type",required=True)
    p.add_argument("--compiler",type=lambda x:Path(x).resolve())
    p.add_argument("--clang",default="clang");p.add_argument("--rustc",default="rustc")
    p.add_argument("--out",required=True,type=lambda x:Path(x).resolve())
    p.add_argument("--verify",action="store_true",help="trusted pinned official compiler expansion; no native app execution")
    a=p.parse_args()
    if a.verify and not a.compiler:p.error("--verify requires official --compiler")
    if a.out.exists() or a.out.is_relative_to(a.source):p.error("fresh output outside source checkout required")
    a.out.mkdir(parents=True)
    root,receipt,layout,rname,src,staged=pure_stage(a.source,a.revision,a.package,a.type,a.out)
    if a.verify:
        try:verify(a,root,receipt,layout,rname,src,staged)
        except (TargetError,OSError,ValueError,KeyError) as exc:
            receipt.update(status="incomplete",error=str(exc))
            raise SystemExit(str(exc)) from exc
        finally:save(a.out/"receipt.json",receipt)
    print(a.type,receipt["status"],"receipt:",a.out/"receipt.json")


if __name__=="__main__":main()
