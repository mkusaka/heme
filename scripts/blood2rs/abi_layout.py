#!/usr/bin/env python3
"""Compare source ABI data layouts with pinned C headers, without host linking.

This creates declaration-only C and Rust compile-time assertions. SIMD
fields use explicitly aligned bit-storage wrappers for the *memory
layout* comparison, not a callable Rust SIMD ABI. No FFI call convention,
host behavior, or Rust application translation is claimed.
"""
import argparse
from collections import defaultdict
import json
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys

import bparse
from host_inventory import derive_names,full
from target_closure import TargetError,digest,snapshot,relative
from target_workspace import inventory

PRIMITIVES={"u8":(1,1),"i8":(1,1),"u16":(2,2),"i16":(2,2),
            "u32":(4,4),"i32":(4,4),"u64":(8,8),"i64":(8,8),
            "f32":(4,4),"f64":(8,8)}
IDENT=re.compile(r"[A-Za-z_][A-Za-z_0-9]*\Z")
SIZE=re.compile(r"_Static_assert\s*\(\s*sizeof\s*\(\s*(\w+)\s*\)\s*==\s*(\d+)")
ALIGN=re.compile(r"_Static_assert\s*\(\s*_Alignof\s*\(\s*(\w+)\s*\)\s*==\s*(\d+)")
OFF=re.compile(r"_Static_assert\s*\(\s*offsetof\s*\(\s*(\w+)\s*,\s*(\w+)\s*\)\s*==\s*(\d+)")
ALIAS=re.compile(r"matching\s+([A-Za-z0-9_./-]+\.blood)'s\s+([A-Za-z_]\w*)[^\n]*\n(?:\s*//[^\n]*\n)*\s*typedef struct\s+([A-Za-z_]\w*)")


def round_up(n,a):return ((n+a-1)//a)*a

def integer(node):
    if not isinstance(node,bparse.N) or node.k!="int":
        raise TargetError("non-literal ABI array length or enum value")
    return int(str(node.v).replace("_",""),0) if str(node.v).startswith(("0x","0b")) else int(str(node.v).replace("_",""))


def abi_declarations(files):
    declarations={}
    for path,data in sorted(files.items()):
        if PurePosixPath(path).name in ("package.blood","workspace.blood") or not path.endswith(".blood") or b"@derive" not in data or not re.search(rb"\babi\s*\.\s*C\b",data):continue
        try:items,_=bparse.parse_src(data.decode(),sig=True,strict=True)
        except bparse.UnsupportedSyntax:
            items,_=bparse.parse_template_source(data.decode())
        for it in items:
            if "abi.C" not in derive_names(it):continue
            if it.k not in ("struct","enum") or it.gen or not IDENT.fullmatch(it.name):
                raise TargetError(f"unsupported derived ABI declaration {path}:{getattr(it,'name','?')}")
            name=full(it.ns,it.name)
            if name in declarations:raise TargetError(f"duplicate ABI declaration: {name}")
            declarations[name]=(path,it)
    return declarations


def header_contracts(files,headers):
    contracts=defaultdict(lambda:{"size":set(),"align":set(),"offsets":defaultdict(set)})
    aliases=defaultdict(set)
    for h in headers:
        if h not in files:raise TargetError(f"not a pinned header: {h}")
        text=files[h].decode()
        for cname,n in SIZE.findall(text):contracts[cname]["size"].add(int(n))
        for cname,n in ALIGN.findall(text):contracts[cname]["align"].add(int(n))
        for cname,field,n in OFF.findall(text):contracts[cname]["offsets"][field].add(int(n))
        for path,name,cname in ALIAS.findall(text):aliases[(path,name)].add(cname)
    return contracts,aliases


class Layouts:
    def __init__(self,declarations):
        self.declarations=declarations
        self.done={}
        self.active=set()
        self.vectors={}
        self.rust_names={name:"Abi_"+name.replace(".","_") for name in declarations}
        if len(set(self.rust_names.values()))!=len(self.rust_names):raise TargetError("Rust ABI projection name collision")

    def type(self,t,ns):
        if not t:raise TargetError("missing field type")
        if t[0]=="arr":
            code,size,align=self.type(t[1],ns);n=integer(t[2])
            if not 0<=n<=1000000:raise TargetError("array extent out of supported range")
            return f"[{code}; {n}]",size*n,align
        if t[0]!="path":raise TargetError("unsupported borrowed/function ABI type")
        name,args=t[1:]
        if name in PRIMITIVES and not args:return name,*PRIMITIVES[name]
        if name=="simd" and len(args)==2 and args[0][0]=="path" and not args[0][2] and args[1][0]=="num":
            lane=args[0][1];width=int(args[1][1])
            if lane not in PRIMITIVES and lane!="f16":raise TargetError("unsupported SIMD lane")
            storage="u16" if lane=="f16" else lane
            size=PRIMITIVES[storage][0]*width
            if width<2 or width>16 or size&(size-1) or size>64:
                raise TargetError("unsupported SIMD storage shape")
            ident=f"Storage_{lane}_{width}"
            self.vectors[ident]=(storage,width,size)
            return ident,size,size
        if args:raise TargetError("generic ABI nominal")
        ref=name if name in self.declarations else full(ns,name)
        if ref not in self.declarations:
            raise TargetError(f"unknown concrete ABI type: {name}")
        row=self.layout(ref)
        return self.rust_names[ref],row["size"],row["align"]

    def layout(self,name):
        if name in self.done:return self.done[name]
        if name in self.active:raise TargetError(f"recursive ABI declaration: {name}")
        self.active.add(name)
        try:
            path,it=self.declarations[name]
            reps=[a[1].replace(" ","") for a in it.attrs if a[0]=="repr"]
            if len(reps)!=1:raise TargetError("ambiguous repr")
            rep=reps[0]
            ident=self.rust_names[name]
            if it.k=="enum":
                if rep not in ("u8","u16","u32","u64") or any(v.kind!="unit" or v.fields for v in it.variants):
                    raise TargetError("non-unit or unsupported repr enum")
                values=[]
                current=0
                for v in it.variants:
                    if not IDENT.fullmatch(v.name):raise TargetError("unsupported enum name")
                    if v.val is not None:current=integer(v.val)
                    if not 0<=current<2**(8*PRIMITIVES[rep][0]):raise TargetError("enum value outside repr")
                    values.append((v.name,current));current+=1
                if len({v for _,v in values})!=len(values):raise TargetError("duplicate enum discriminant")
                size,alignment=PRIMITIVES[rep]
                rust=f"#[repr({rep})]\npub enum {ident} {{ "+", ".join(f"{n} = {v}" for n,v in values)+" }\n"
                row={"size":size,"align":alignment,"offsets":{},"variants":values,"rust":rust}
            else:
                if rep not in ("C","C,nopad"):raise TargetError("unsupported struct repr")
                fields=[];offsets={};offset=0;alignment=1;payload=0
                for f in it.fields:
                    if not IDENT.fullmatch(f.name) or f.name in offsets:raise TargetError("unsupported field name")
                    code,size,align=self.type(f.ty,it.ns)
                    offset=round_up(offset,align)
                    offsets[f.name]=offset;offset+=size;payload+=size;alignment=max(alignment,align)
                    fields.append(f"    pub {f.name}: {code},")
                size=round_up(offset,alignment)
                if rep=="C,nopad" and size!=payload:raise TargetError("layout introduces implicit padding")
                rust=f"#[repr(C)]\npub struct {ident} {{\n"+"\n".join(fields)+"\n}\n"
                row={"size":size,"align":alignment,"offsets":offsets,"variants":[],"rust":rust}
            self.done[name]=row
            return row
        finally:self.active.remove(name)


def choose_header(name,source_path,contracts,aliases):
    short=name.rsplit(".",1)[-1]
    choices=set(aliases.get((source_path,short),set()))
    if short in contracts:choices.add(short)
    if len(choices)!=1:raise TargetError("no unique tracked C assertion type")
    return next(iter(choices))


def compare(row,cname,contract):
    if contract["size"]!={row["size"]} or contract["align"]!={row["align"]}:
        raise TargetError("C header size/alignment differs")
    for n,v in contract["offsets"].items():
        if n not in row["offsets"] or v!={row["offsets"][n]}:
            raise TargetError(f"C asserted offset disagrees: {cname}.{n}")


def assertions(row,cname,rname):
    c=[f'_Static_assert(sizeof({cname}) == {row["size"]}, "{cname} size");',
       f'_Static_assert(_Alignof({cname}) == {row["align"]}, "{cname} align");']
    r=[f'const _: () = assert!(core::mem::size_of::<{rname}>() == {row["size"]});',
       f'const _: () = assert!(core::mem::align_of::<{rname}>() == {row["align"]});']
    for n,off in row["offsets"].items():
        c.append(f'_Static_assert(offsetof({cname}, {n}) == {off}, "{cname}.{n} offset");')
        r.append(f'const _: () = assert!(core::mem::offset_of!({rname}, {n}) == {off});')
    for n,v in row["variants"]:
        c.append(f'_Static_assert({cname}_{n} == {v}, "{cname}.{n} value");')
        r.append(f'const _: () = assert!({rname}::{n} as u64 == {v});')
    return c,r


def run(log,cmd):
    with log.open("wb") as f:
        return subprocess.run(list(map(str,cmd)),stdout=f,stderr=subprocess.STDOUT).returncode


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--source",required=True,type=lambda x:Path(x).resolve())
    p.add_argument("--revision",required=True)
    p.add_argument("--entry-package",required=True)
    p.add_argument("--header",required=True,action="append")
    p.add_argument("--out",required=True,type=lambda x:Path(x).resolve())
    p.add_argument("--clang",default="clang")
    p.add_argument("--rustc",default="rustc")
    a=p.parse_args()
    if a.out.exists() or a.out.is_relative_to(a.source):p.error("choose fresh output outside source checkout")
    if not re.fullmatch(r"(?:[0-9a-f]{40}|[0-9a-f]{64})",a.revision):p.error("need exact revision")
    headers=[relative(h) for h in a.header]
    if not all(h.endswith(".h") for h in headers):p.error("expected tracked headers")
    a.out.mkdir(parents=True)
    files=snapshot(a.source,a.revision,None)
    graph=inventory(files,a.entry_package)
    reachable=[graph["members"][n]["path"]+"/" for n in graph["declared_dependency_order"] if n in graph["members"]]
    declarations=abi_declarations({k:v for k,v in files.items() if any(k.startswith(p) for p in reachable)})
    contracts,aliases=header_contracts(files,headers)
    layouts=Layouts(declarations)
    c=['#include <stddef.h>']+[f'#include "{h}"' for h in headers]
    r=[]
    report={"revision":a.revision,"entry_package":a.entry_package,"scope":"declaration-only x86_64 Linux memory layout comparison; no calling convention or host execution",
            "header_sha256":{h:digest(files[h]) for h in headers},"types":{}}
    for name,(path,it) in sorted(declarations.items()):
        row={"source":path,"source_sha256":digest(files[path]),"status":"unsupported"}
        report["types"][name]=row
        try:
            layout=layouts.layout(name)
            cname=choose_header(name,path,contracts,aliases)
            compare(layout,cname,contracts[cname])
            ca,ra=assertions(layout,cname,layouts.rust_names[name])
            c+=ca;r+=ra
            row.update(status="assertions-generated",c_type=cname,size=layout["size"],align=layout["align"],
                       field_offsets=layout["offsets"],discriminants=layout["variants"])
        except (TargetError,ValueError) as ex:row["reason"]=str(ex)
    for h,data in files.items():
        if h.endswith(".h"):
            f=a.out/"headers"/h;f.parent.mkdir(parents=True,exist_ok=True);f.write_bytes(data)
    cfile=a.out/"assertions.c";cfile.write_text("\n".join(c)+"\n")
    rust=a.out/"assertions.rs"
    wrappers=[f"#[repr(C, align({align}))]\npub struct {n}([{t}; {w}]);" for n,(t,w,align) in sorted(layouts.vectors.items())]
    rust.write_text("#![allow(non_camel_case_types)]\n"+ "\n".join(wrappers)+ "\n"+
                    "\n".join(x["rust"] for x in layouts.done.values())+"\n"+"\n".join(r)+"\n")
    report["clang_exit"]=run(a.out/"clang.log",[a.clang,"-std=c11","--target=x86_64-unknown-linux-gnu",
        "-I",a.out/"headers","-fsyntax-only",cfile])
    report["rustc_exit"]=run(a.out/"rustc.log",[a.rustc,"--edition=2024","--target=x86_64-unknown-linux-gnu",
        "--crate-type=lib","--emit=metadata","-o",a.out/"layout.rmeta",rust])
    report["c_and_rust_compiled"]=report["clang_exit"]==report["rustc_exit"]==0
    for row in report["types"].values():
        if row["status"]=="assertions-generated":
            row["status"]="layout-verified" if report["c_and_rust_compiled"] else "compile-refused"
    report["counts"]={k:sum(r["status"]==k for r in report["types"].values()) for k in ("layout-verified","unsupported","compile-refused")}
    (a.out/"receipt.json").write_text(json.dumps(report,indent=2,sort_keys=True)+"\n")
    print(report["counts"],"layout checks; no host executed")
    return int(not report["c_and_rust_compiled"] or report["counts"]["unsupported"]!=0)


if __name__=="__main__":raise SystemExit(main())
