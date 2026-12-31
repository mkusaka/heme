#!/usr/bin/env python3
"""Inventory an app's real entry, package namespaces and host ABI boundaries.

This uses the pinned source blobs and strict parser. Nothing is built,
loaded as a dynamic library, linked, or executed. Namespace collisions
are potential limitations of the current flattening emitter, not Blood
errors. Compiler expansion/ABI generation remains a separate gate.
"""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import sys

import bparse
from target_closure import TargetError,digest,snapshot
from target_workspace import inventory,fields,string


def full(ns,name):
    return name if not ns or name==ns or name.startswith(ns+".") else ns+"."+name


def location(path,node):
    return {"file":path,"start":node.start,"end":node.end,"line":getattr(node,"line",None)}


def nodes(value):
    if isinstance(value,bparse.N):
        yield value
        for key,x in value.__dict__.items():
            if key not in ("com","trail","tail"):
                yield from nodes(x)
    elif isinstance(value,(list,tuple)):
        for x in value:yield from nodes(x)


def dotted(n):
    if not isinstance(n,bparse.N):return ""
    if n.k=="name":return n.v
    if n.k=="dot":
        prefix=dotted(n.e)
        return prefix+"."+n.name if prefix else ""
    return ""


def string_link(fn):
    link=getattr(fn,"link",None)
    if isinstance(link,bparse.N) and link.k=="str" and all(k=="s" for k,_ in link.parts):
        return "".join(v for _,v in link.parts)
    return None


def attr_values(it,name):
    return [a[1] for a in getattr(it,"attrs",()) if a[0]==name]


def derive_names(it):
    out=[]
    for attr in getattr(it,"attrs",()):
        if attr[0]!="derive":continue
        args=getattr(attr,"args",None)
        if args is not None:
            for arg in args:
                out.append(dotted(arg.e) or "<non-symbol derive>")
        else:
            for name in attr[1].strip("() ").split(","):
                value="".join(name.split())
                if value:out.append(value if re.fullmatch(r"[A-Za-z_]\w*(?:\.[A-Za-z_]\w*)*",value) else "<non-symbol derive>")
    return out


def decl_record(path,it):
    name=it.tr[1] if it.k=="trait" else it.name
    return {**location(path,it),"name":name,"namespace":it.ns,"full":full(it.ns,name),"kind":it.k}


def inventory_package(files,package):
    prefix=package["path"]+"/"
    metadata=fields(bparse.lex(files[prefix+"package.blood"].decode()),"Package")
    entry_name=string(metadata,"entry") if "entry" in metadata else None
    entry_candidates=[]
    items=Counter()
    derives=Counter()
    externs=[]
    layers=[]
    bundles=[]
    abi=[]
    exports=[]
    derivers=[]
    collisions=defaultdict(list)
    errors=[]
    source_count=0
    for path,raw in sorted(files.items()):
        if not path.startswith(prefix) or not path.endswith(".blood") or path.endswith("/package.blood"):continue
        source_count+=1
        try:
            ast,_=bparse.parse_src(raw.decode(),sig=True,strict=True)
        except bparse.UnsupportedSyntax as exc:
            # Templates may be parsed for inventory alone. Never pretend to
            # execute/expand them or make them a Rust source input.
            try:
                ast,_=bparse.parse_template_source(raw.decode())
            except (bparse.SyntaxErr,UnicodeError) as err:
                errors.append({"file":path,"error":str(err)})
                continue
            derivers.append({"file":path,"reason":str(exc),"mode":"static-template-only"})
        except (bparse.SyntaxErr,UnicodeError) as exc:
            errors.append({"file":path,"error":str(exc)})
            continue
        for it in ast:
            items[it.k]+=1
            if it.k=="fn" and entry_name and full(it.ns,it.name)==entry_name:
                entry_candidates.append(path)
            names=derive_names(it)
            derives.update(names)
            if any(n.startswith("abi.") for n in names):
                abi.append({**decl_record(path,it),"derives":names,
                            "repr":attr_values(it,"repr"),"align":attr_values(it,"align"),
                            "requires_compiler_expansion":True})
            if attr_values(it,"deriver"):
                derivers.append({**decl_record(path,it),"attributes":attr_values(it,"deriver"),
                                 "mode":"definition-not-executed"})
            if it.k=="service" and it.ext:
                externs.append({**decl_record(path,it),"test_file":path.endswith("_tests.blood"),"methods":[
                    {"name":fn.name,"symbol":string_link(fn),"arity":len(fn.params),
                     "param_modes":[p.mode or "view" for p in fn.params],
                     "parameter_types":[repr(p.ty) for p in fn.params],
                     "result_type":repr(fn.ret),"failure_types":[repr(x) for x in fn.fails]}
                    for fn in it.fns]})
            if it.k=="layer":
                layers.append({**decl_record(path,it),"provides":it.svcs,"needs":it.needs})
            if it.k=="bundle":
                bundles.append({**decl_record(path,it),"layers":it.layers})
            if it.k=="fn" and any(attr_values(it,a) for a in ("export","c_symbol","c_fn","link")):
                exports.append({**decl_record(path,it),"attributes":[list(a) for a in it.attrs if a[0] in ("export","c_symbol","c_fn","link")]})
            if path.endswith("_tests.blood"):continue
            if it.k in ("struct","enum","alias","const","fn","trait"):
                rec=decl_record(path,it)
                # Method definitions have a type owner; compare only top-level
                # names that the legacy emitter flattens at package scope.
                parts=rec["name"].split(".")
                if it.k=="fn" and len(parts)>1 and parts[-2][:1].isupper():continue
                group="value" if it.k in ("fn","const") else "type"
                collisions[(group,parts[-1])].append(rec)
        del ast,_
    duplicates=[{"rust_namespace":group,"short_name":name,"declarations":rows}
                for (group,name),rows in sorted(collisions.items())
                if len({r["full"] for r in rows})>1]
    return {"source_files":source_count,"entry_candidates":sorted(entry_candidates),"declaration_counts":dict(items),
            "derive_uses":dict(derives),"extern_services":externs,"abi_derives":abi,
            "compiler_templates":derivers,"ffi_exports":exports,"layers":layers,"bundles":bundles,
            "potential_flatten_collisions":duplicates,"parse_errors":errors}


def entry_details(files,package,all_packages):
    manifest=fields(bparse.lex(files[package["path"]+"/package.blood"].decode()),"Package")
    entry=string(manifest,"entry")
    found=all_packages[string(manifest,"name")]["entry_candidates"]
    if len(found)!=1:raise TargetError(f"expected one exact entry declaration for {entry}; found {found}")
    path=found[0]
    ast,_=bparse.parse_src(files[path].decode(),strict=True)
    it=next(it for it in ast if it.k=="fn" and full(it.ns,it.name)==entry)
    known=defaultdict(list)
    for pkg,report in all_packages.items():
        for kind in ("extern_services","layers","bundles"):
            for decl in report[kind]:
                row={"package":pkg,"kind":kind,"file":decl["file"]}
                if kind=="bundles":row["layers"]=decl["layers"]
                known[decl["full"]].append(row)
    providers=[]
    calls=[]
    for node in nodes(it.body):
        if node.k=="provide":
            entries=[]
            for name,_ in node.lays:
                match=known.get(name) or known.get(full(it.ns,name)) or []
                entries.append({"name":name,"matches":match,"classification":"stdlib" if name.startswith("std.") else
                                match[0]["kind"] if len(match)==1 else "unresolved-or-ambiguous"})
            providers.append({**location(path,node),"layers":entries})
        if node.k=="call":
            calls.append({**location(path,node),"written_callee":dotted(node.f) or None})
    return {**decl_record(path,it),"provided_layers":providers,"written_calls":calls,
            "source_sha256":digest(files[path]),"compiler_resolved":False}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--source",required=True,type=Path)
    p.add_argument("--revision",required=True)
    p.add_argument("--entry-package",required=True)
    p.add_argument("--out",required=True,type=Path)
    a=p.parse_args()
    source=a.source.resolve()
    out=a.out.resolve()
    if out.exists() or out.is_relative_to(source):p.error("choose a fresh report outside the checkout")
    if not re.fullmatch(r"(?:[0-9a-f]{40}|[0-9a-f]{64})",a.revision):p.error("expected exact commit")
    try:
        files=snapshot(source,a.revision,None)
        graph=inventory(files,a.entry_package)
        packages={}
        for name in graph["declared_dependency_order"]:
            if name in graph["members"]:
                packages[name]=inventory_package(files,graph["members"][name])
        entry=entry_details(files,graph["members"][a.entry_package],packages)
        priority=[]
        for name,row in packages.items():
            member=graph["members"][name]
            priority.append({"package":name,"path":member["path"],"dependencies":member["deps"],
                "native_files":sum(member["native_files"].values()),
                "extern_services":len(row["extern_services"]),"ffi_operations":sum(len(r["methods"]) for r in row["extern_services"]),
                "abi_derive_sites":len(row["abi_derives"]),"flatten_collision_groups":len(row["potential_flatten_collisions"]),
                "template_sites":len(row["compiler_templates"]),"parse_errors":len(row["parse_errors"]),
                "pure_package_candidate":not(member["deps"] or member["declares_ffi"] or member["native_files"] or row["extern_services"] or row["abi_derives"] or row["compiler_templates"] or row["parse_errors"] or row["potential_flatten_collisions"])})
        report={"scope":"static source and declared package inventory; no app execution, no Rust app generated",
                "revision":a.revision,"entry":entry,"workspace":graph,"packages":packages,"priorities":priority,
                "blockers":{"unresolved_packages":graph["unresolved"],"parser_error_files":sum(len(r["parse_errors"]) for r in packages.values()),
                            "compiler_template_files":sum(sum(x["mode"]=="static-template-only" for x in r["compiler_templates"]) for r in packages.values()),
                            "deriver_declarations":sum(sum(x["mode"]=="definition-not-executed" for x in r["compiler_templates"]) for r in packages.values()),
                            "extern_service_declarations":sum(len(r["extern_services"]) for r in packages.values()),
                            "extern_services_outside_test_files":sum(sum(not x["test_file"] for x in r["extern_services"]) for r in packages.values())},
                "rust_ready":False}
        out.parent.mkdir(parents=True,exist_ok=True)
        out.write_text(json.dumps(report,ensure_ascii=False,indent=2,sort_keys=True)+"\n")
        print(f"{entry['full']}: {len(packages)} local reachable packages; inventory only")
        return int(bool(report["blockers"]["unresolved_packages"] or report["blockers"]["parser_error_files"]))
    except (TargetError,bparse.SyntaxErr,UnicodeError,OSError) as err:
        print(str(err),file=sys.stderr);return 1


if __name__=="__main__":raise SystemExit(main())
