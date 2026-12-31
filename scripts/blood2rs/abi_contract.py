#!/usr/bin/env python3
"""Check reviewed C ABI declaration shapes against pinned real headers.

No host library is loaded, linked or called. This is a conservative
prototype conformance check, not a generated Rust FFI adapter, runtime
calling-convention proof or reentrancy/lifetime/capability verification.
The slice rule is reviewed against Blood v0.0.28 compiler/bir/types.blood
c_param_arg_count and compiler/check/foreign/{screen,types}.blood.
"""
import argparse
from collections import defaultdict
import json
from pathlib import Path,PurePosixPath
import re
import subprocess
import sys

import bparse
from abi_layout import IDENT,abi_declarations,Layouts,assertions
from host_inventory import string_link,full
from target_closure import TargetError,digest,snapshot,relative,wire
from target_workspace import inventory

C_SCALARS={"u8":"uint8_t","i8":"int8_t","u16":"uint16_t","i16":"int16_t",
           "u32":"uint32_t","i32":"int32_t","u64":"uint64_t","i64":"int64_t",
           "f32":"float","f64":"double"}


def literal(node):
    if isinstance(node,bparse.N) and node.k=="str" and all(k=="s" for k,_ in node.parts):
        return "".join(v for _,v in node.parts)
    return None


def attr_symbol(item,kind):
    attrs=[a for a in getattr(item,"attrs",[]) if a[0]==kind]
    if not attrs:return None
    if len(attrs)!=1:raise TargetError("ambiguous foreign symbol attribute")
    args=getattr(attrs[0],"args",None)
    if not args or len(args)!=1 or args[0].name or args[0].mode:
        raise TargetError("nonliteral foreign symbol attribute")
    symbol=literal(args[0].e)
    if not symbol or not IDENT.fullmatch(symbol):raise TargetError("unsupported foreign symbol name")
    return symbol


def callback_marker(t,ns):
    if not t or t[0]!="path" or len(t[2])!=1:return None
    if t[1] in ("Option","std.Option"):
        inner=t[2][0]
        if not inner or inner[0]!="path" or inner[1]!="std.ffi.CFn" or len(inner[2])!=1:return None
        t=inner
    elif t[1]!="std.ffi.CFn":return None
    marker=t[2][0]
    if not marker or marker[0]!="path" or marker[2]:return None
    return marker[1] if "." in marker[1] else full(ns,marker[1])


def foreign_items(files,prefixes):
    services=[];exports=defaultdict(list);providers=defaultdict(list)
    for path,raw in sorted(files.items()):
        if path.endswith("_tests.blood") or PurePosixPath(path).name in ("package.blood","workspace.blood") or not path.endswith(".blood"):
            continue
        if not any(path.startswith(p) for p in prefixes) or not re.search(rb"\bextern\s+service\b|@c_fn\s*\(",raw):continue
        try:its,_=bparse.parse_src(raw.decode(),sig=True,strict=True)
        except bparse.UnsupportedSyntax:
            # A compile-time template may mention a foreign declaration in
            # quotes/comments. Inventory only literal top-level declarations;
            # neither evaluate a deriver nor count a quoted declaration.
            its,_=bparse.parse_template_source(raw.decode())
        for it in its:
            if it.k=="service" and it.ext:
                services.append((path,it))
                for fn in it.fns:
                    symbol=attr_symbol(fn,"c_symbol")
                    if symbol is None:continue
                    marker=callback_marker(fn.ret,it.ns)
                    if marker and not fn.params and not fn.fails:
                        providers[marker].append((path,it,fn,symbol))
            elif it.k=="fn":
                symbol=attr_symbol(it,"c_fn")
                if symbol:exports[symbol].append((path,it))
    return services,exports,providers


def verified_layouts(files,receipt,revision):
    if receipt.get("revision")!=revision or receipt.get("c_and_rust_compiled") is not True:
        raise TargetError("need successful C/Rust declaration-layout receipt for exact revision")
    for path,sha in receipt["header_sha256"].items():
        if path not in files or digest(files[path])!=sha:raise TargetError("stale layout header")
    layouts={}
    for key,row in receipt["types"].items():
        if row["status"]!="layout-verified":continue
        if row["source"] not in files or digest(files[row["source"]])!=row["source_sha256"]:
            raise TargetError("stale layout declaration")
        cname=row["c_type"]
        if not IDENT.fullmatch(cname):raise TargetError("unsupported C layout name")
        layouts[key]=cname
    return layouts


def pointer_type(t,ns,layouts):
    if t and t[0]=="path" and not t[2]:
        name=t[1]
        if name in C_SCALARS:return C_SCALARS[name]
        key=name if "." in name else full(ns,name)
        if key in layouts:return layouts[key]
    raise TargetError("unverified slice element or flat borrowed record")


def ret_type(t):
    if t==("tup",[]):return "void"
    if t and t[0]=="path" and not t[2] and t[1] in C_SCALARS:return C_SCALARS[t[1]]
    raise TargetError("unsupported foreign return shape")


def contract(fn,ns,layouts,callbacks=None):
    if fn.fails or getattr(fn,"gen",None):raise TargetError("foreign failure/generic ABI requires compiler projection")
    params=[]
    for p in fn.params:
        if p.mode not in ("","mut"):raise TargetError("foreign move/other binder unsupported")
        raw_attrs=[a[0] for a in getattr(p,"attrs",[])]
        attrs=set(raw_attrs)
        if attrs-{"ptr"} or len(raw_attrs)!=len(attrs):raise TargetError("unsupported foreign parameter attributes")
        t=p.ty
        mode=p.mode
        if t and t[0]=="slice":
            c=pointer_type(t[1],ns,layouts)
            params.append(("" if mode=="mut" else "const ")+c+" *")
            if "ptr" not in attrs:params.append("size_t")
        elif attrs:raise TargetError("pointer attribute without reviewed slice")
        elif t and t[0]=="path" and not t[2] and t[1] in C_SCALARS:
            params.append(C_SCALARS[t[1]]+(" *" if mode=="mut" else ""))
        elif callback_marker(t,ns) and mode=="" and callbacks is not None:
            marker=callback_marker(t,ns)
            if marker not in callbacks:raise TargetError("unresolved compiler callback marker")
            rt,args=callbacks[marker]
            params.append(f"{rt} (*)({', '.join(args) or 'void'})")
        elif t and t[0]=="path" and not t[2] and (t[1] in layouts or full(ns,t[1]) in layouts):
            params.append(("" if mode=="mut" else "const ")+pointer_type(t,ns,layouts)+" *")
        else:raise TargetError("unreviewed foreign parameter shape")
    return ret_type(fn.ret),params


def c_assert(symbol,rt,args):
    if not IDENT.fullmatch(symbol):raise TargetError("invalid C symbol")
    return f'_Static_assert(__builtin_types_compatible_p(__typeof__(&{symbol}), {rt} (*)({", ".join(args) or "void"})), "{symbol} prototype");'


def clang(log,cc,headers,cfile,*extra):
    result=subprocess.run([cc,"--target=x86_64-unknown-linux-gnu","-std=c11",
        "-I",str(headers),"-fsyntax-only",*extra,str(cfile)],stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    log.write_bytes(result.stderr)
    return result


def functions(node):
    if isinstance(node,dict):
        if node.get("kind")=="FunctionDecl" and isinstance(node.get("name"),str):yield node
        for x in node.get("inner",[]):yield from functions(x)


def split_c_types(text):
    """Split only the reviewed generated C type syntax, not arbitrary C."""
    if text=="void":return []
    depth=0;start=0;out=[]
    for i,c in enumerate(text):
        if c=="(":depth+=1
        elif c==")":depth-=1
        elif c=="," and depth==0:
            out.append(text[start:i].strip());start=i+1
        if depth<0:raise TargetError("unbalanced callback parameter type")
    if depth:raise TargetError("unbalanced callback parameter type")
    out.append(text[start:].strip())
    if any(not x for x in out):raise TargetError("empty C parameter type")
    return out


def rust_foreign_type(ctype,records):
    scalars={v:k for k,v in C_SCALARS.items()}
    scalars.update(size_t="usize",void="()")
    if ctype in scalars:return scalars[ctype]
    if ctype in records:return records[ctype]
    m=re.fullmatch(r"(const )?([A-Za-z_][A-Za-z0-9_]*) \*",ctype)
    if m:
        base=rust_foreign_type(m[2],records)
        if base=="()":raise TargetError("unsupported raw void pointer")
        return ("*const " if m[1] else "*mut ")+base
    m=re.fullmatch(r"([A-Za-z_][A-Za-z0-9_]*) \(\*\)\((.*)\)",ctype)
    if m:
        ret=rust_foreign_type(m[1],records)
        args=[rust_foreign_type(x,records) for x in split_c_types(m[2])]
        # Raw C function pointers are nullable; decode to Rust's FFI-safe
        # optional function pointer. This is a declaration, not a safe API
        # allowing a Blood nonnullable callback contract to be violated.
        return 'Option<unsafe extern "C" fn('+", ".join(args)+")"+(
            "" if ret=="()" else " -> "+ret)+">"
    raise TargetError("unsupported raw Rust foreign type: "+ctype)


def rust_declarations(files,prefixes,layout_receipt,report,accepted,out,rustc):
    """Generate and typecheck the raw declarations; never link or call them."""
    ds=abi_declarations({k:v for k,v in files.items() if any(k.startswith(p) for p in prefixes)})
    layouts=Layouts(ds)
    records={}
    checks=[]
    for name,row in sorted(layout_receipt["types"].items()):
        if row["status"]!="layout-verified":continue
        actual=layouts.layout(name)
        if (actual["size"]!=row["size"] or actual["align"]!=row["align"]
                or actual["offsets"]!=row["field_offsets"]
                or [list(x) for x in actual["variants"]]!=row["discriminants"]):
            raise TargetError("inconsistent layout receipt for Rust declaration: "+name)
        cname=row["c_type"]
        if cname in records:raise TargetError("ambiguous C nominal identity: "+cname)
        records[cname]=layouts.rust_names[name]
        _,rs=assertions(actual,cname,layouts.rust_names[name])
        checks.extend(rs)
    decl=[f"#[repr(C, align({a}))]\npub struct {n}([{t}; {w}]);"
          for n,(t,w,a) in sorted(layouts.vectors.items())]
    decl.extend(x["rust"] for x in layouts.done.values())
    decl.extend(checks)
    from namespace_plan import is_rust_ident
    symbols={}
    for service,operation in sorted(accepted):
        row=report["services"][service]["operations"][operation]
        name=row["symbol"]
        if not is_rust_ident(name):raise TargetError("unsupported Rust foreign symbol name")
        ty=(rust_foreign_type(row["c_return"],records),
            tuple(rust_foreign_type(x,records) for x in row["c_arguments"]))
        prior=symbols.get(name)
        if prior is not None and prior!=ty:raise TargetError("contradictory raw foreign symbol identity")
        symbols[name]=ty
    raw=['#![deny(improper_ctypes, improper_ctypes_definitions)]','#![allow(non_camel_case_types)]',
         "// Raw declarations only. No link attributes, unsafe calls or host execution."]
    raw.extend(decl)
    raw.append('unsafe extern "C" {')
    for name,(ret,args) in sorted(symbols.items()):
        args_text=", ".join(f"arg{i}: {t}" for i,t in enumerate(args))
        raw.append(f'    pub fn {name}({args_text})'+("" if ret=="()" else f" -> {ret}")+";")
    raw.append("}")
    p=out/"raw-prototypes.rs";p.write_text("\n".join(raw)+"\n")
    with (out/"rustc.log").open("wb") as log:
        res=subprocess.run([rustc,"--edition=2024","--target=x86_64-unknown-linux-gnu",
            "--crate-type=lib","--emit=metadata","-o",str(out/"raw-prototypes.rmeta"),str(p)],
            stdout=log,stderr=log)
    report["rust_raw_declarations"]={"count":len(symbols),"exit":res.returncode,
        "source_sha256":digest(p.read_bytes()),"scope":"raw unsafe extern declarations only; no calls/link or safe wrapper"}
    return res.returncode


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for k in ("source","layout-receipt","out"):
        p.add_argument("--"+k,required=True,type=lambda x:Path(x).resolve())
    p.add_argument("--revision",required=True)
    p.add_argument("--entry-package",required=True)
    p.add_argument("--header",required=True,action="append")
    p.add_argument("--clang",default="clang")
    p.add_argument("--rustc",help="also generate and compile raw Rust FFI declarations (metadata only)")
    a=p.parse_args()
    if a.out.exists() or a.out.is_relative_to(a.source):p.error("fresh output outside source required")
    if not re.fullmatch(r"(?:[0-9a-f]{40}|[0-9a-f]{64})",a.revision):p.error("exact source revision required")
    headers=[relative(h) for h in a.header]
    if not all(h.endswith(".h") for h in headers):p.error("use tracked C headers")
    files=snapshot(a.source,a.revision,None)
    graph=inventory(files,a.entry_package)
    prefixes=[graph["members"][k]["path"]+"/" for k in graph["declared_dependency_order"] if k in graph["members"]]
    layout_receipt=wire(a.layout_receipt.read_bytes())
    layouts=verified_layouts(files,layout_receipt,a.revision)
    services,exports,providers=foreign_items(files,prefixes)
    a.out.mkdir(parents=True)
    header_root=a.out/"headers"
    for h,raw in files.items():
        if h.endswith(".h"):
            dest=header_root/h;dest.parent.mkdir(parents=True,exist_ok=True);dest.write_bytes(raw)
    if any(h not in files for h in headers):raise TargetError("header missing from pinned source")
    includes=['#include <stddef.h>','#include <stdint.h>']+[f'#include "{h}"' for h in headers]
    base=a.out/"headers.c";base.write_text("\n".join(includes)+"\n")
    ast=clang(a.out/"header-clang.log",a.clang,header_root,base,"-Xclang","-ast-dump=json")
    if ast.returncode:raise TargetError("tracked header compilation failed; see header-clang.log")
    known=defaultdict(set)
    for fn in functions(json.loads(ast.stdout)):
        known[fn["name"]].add(fn.get("type",{}).get("qualType",""))
    callbacks={};callback_info={}
    for marker,ps in providers.items():
        if len(ps)!=1:continue
        path,it,fn,symbol=ps[0]
        if len(exports[symbol])!=1:continue
        ep,ef=exports[symbol][0]
        try:
            callbacks[marker]=contract(ef,ef.ns,layouts)
        except TargetError:continue
        callback_info[marker]={"provider":full(it.ns,it.name)+"."+fn.name,
                              "provider_source":path,"export_source":ep,
                              "export_name":full(ef.ns,ef.name),"symbol":symbol,
                              "return":callbacks[marker][0],"arguments":callbacks[marker][1],
                              "status":"source-bound-unverified-callback"}
    report={"revision":a.revision,"entry_package":a.entry_package,
        "scope":"x86_64 Linux C header prototype compatibility only; no ABI calls or linking",
        "layout_receipt_sha256":digest(a.layout_receipt.read_bytes()),
        "headers":{h:digest(files[h]) for h in headers},"callbacks":callback_info,"services":{}}
    checks={}
    for path,it in services:
        service=full(it.ns,it.name)
        if service in report["services"]:raise TargetError("duplicate foreign service")
        rows={}
        report["services"][service]={"source":path,"source_sha256":digest(files[path]),"operations":rows}
        for fn in it.fns:
            n=fn.name
            if n in rows:raise TargetError("duplicate foreign operation")
            row={"status":"unsupported","source_start":fn.start,"source_end":fn.end,"symbol":string_link(fn)}
            rows[n]=row
            try:
                if row["symbol"] is None:
                    marker=callback_marker(fn.ret,it.ns)
                    sy=attr_symbol(fn,"c_symbol")
                    if marker in callbacks and sy==callback_info[marker]["symbol"]:
                        row.update(status="callback-provider",symbol=sy,marker=marker)
                        continue
                    raise TargetError("no direct C symbol")
                sy=row["symbol"]
                if not IDENT.fullmatch(sy):raise TargetError("unsupported symbol spelling")
                if sy not in known:raise TargetError("no declaration in selected tracked headers")
                if len(known[sy])!=1:raise TargetError("ambiguous tracked header declarations")
                r,args=contract(fn,it.ns,layouts,callbacks)
                check=c_assert(sy,r,args)
                row.update(status="assertion-generated",c_header_type=next(iter(known[sy])),
                    c_return=r,c_arguments=args,
                    callback_markers=[m for p in fn.params if (m:=callback_marker(p.ty,it.ns))])
                checks[(service,n)]=check
            except TargetError as ex:row["reason"]=str(ex)
    cfile=a.out/"assertions.c"
    order=list(checks)
    cfile.write_text("\n".join(includes+[checks[k] for k in order])+"\n")
    result=clang(a.out/"clang.log",a.clang,header_root,cfile,"-ferror-limit=0")
    report["clang_exit"]=result.returncode
    # Preserve all original diagnostics. If individual assertions do not
    # match, check the untouched subset independently rather than reporting
    # partial success based on the absence of a particular diagnostic.
    accepted=set(order);rejected=set()
    if result.returncode:
        errors=result.stderr.decode(errors="replace")
        matches=re.findall(r"assertions\.c:(\d+):\d+: error: static assertion failed",errors)
        rejected={order[int(line)-len(includes)-1] for line in matches
                  if 0<=int(line)-len(includes)-1<len(order)}
        accepted-=rejected
        if not rejected:accepted=set();rejected=set(order)
        else:
            verify_file=a.out/"matching-assertions.c"
            verify_file.write_text("\n".join(includes+[checks[k] for k in order if k in accepted])+"\n")
            if clang(a.out/"matching-clang.log",a.clang,header_root,verify_file).returncode:
                accepted=set();rejected=set(order)
    for service,n in order:
        row=report["services"][service]["operations"][n]
        row["status"]="prototype-verified" if (service,n) in accepted else "prototype-refused"
    # The C header's callback argument signature, not the provider address
    # or any actual callback invocation, is checked by the accepted caller.
    for marker,info in callback_info.items():
        arg=f"{info['return']} (*)({', '.join(info['arguments']) or 'void'})"
        matches=[{"service":s,"operation":n} for s,n in sorted(accepted)
                 if marker in report["services"][s]["operations"][n]["callback_markers"]
                 and arg in report["services"][s]["operations"][n]["c_arguments"]]
        info.update(status="prototype-in-verified-caller" if matches else "source-bound-unverified-callback",
                    matching_callers=matches)
    counts=defaultdict(int)
    for s in report["services"].values():
        for row in s["operations"].values():counts[row["status"]]+=1
    report["counts"]=dict(counts)
    rust_result=rust_declarations(files,prefixes,layout_receipt,report,accepted,a.out,a.rustc) if a.rustc else 0
    (a.out/"receipt.json").write_text(json.dumps(report,indent=2,sort_keys=True)+"\n")
    print(dict(counts),"no host executed")
    return int(rust_result!=0 or counts["unsupported"]>0 or counts["prototype-refused"]>0 or
               any(v["status"]!="prototype-in-verified-caller" for v in callback_info.values()))


if __name__=="__main__":raise SystemExit(main())
