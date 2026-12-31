#!/usr/bin/env python3
"""Run the versioned source-level compiler reader in an isolated query database."""
from __future__ import annotations
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import subprocess

PIN = "c3b7430d145ebedb7248e0b92a86780d14c8c211"

def require(value, reason):
    if not value:
        raise ValueError(reason)

def sha(path: Path) -> str:
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()

def workspace_digest(root: Path) -> str:
    # Same sorted JSON path-to-content-hash contract as checked_facts.workspace_digest.
    entries={}
    for directory, dirs, files in os.walk(root,followlinks=False):
        base=Path(directory)
        dirs[:]=sorted(d for d in dirs if d not in (".git",".blood","__pycache__"))
        for d in dirs:
            require(not (base/d).is_symlink(),f"symlink in workspace: {base/d}")
        for name in sorted(files):
            if not name.endswith(".blood") and name!="package.lock":
                continue
            p=base/name
            require(not p.is_symlink() and p.is_file(),f"non-regular source: {p}")
            entries[p.relative_to(root).as_posix()]=sha(p)
    require(bool(entries),"empty checked workspace")
    return hashlib.sha256(json.dumps(entries,sort_keys=True,separators=(",",":"),ensure_ascii=True).encode()).hexdigest()

def read_json(path):
    def unique(pairs):
        obj={}
        for k,v in pairs:
            require(k not in obj,f"duplicate JSON member {k!r}")
            obj[k]=v
        return obj
    def reject(v):
        raise ValueError(f"non-finite JSON: {v}")
    return json.loads(path.read_bytes(),object_pairs_hook=unique,parse_constant=reject)

def verify_span(record, source, file):
    require(record["file"] == file,f"invalid file in row: {record}")
    a,b=record["start"],record["end"]
    require(type(a) is int and type(b) is int and 0 <= a < b <= len(source),f"invalid span: {record}")
    source[a:b].decode("utf-8")

def verify_references(rows,root):
    for row in rows:
        file,start,end=(row.get(k) for k in ("file","start","end"))
        if row.get("status")=="location_unavailable":
            require((file,start,end)==(None,None,None),f"invalid unavailable reference: {row}")
            continue
        require(row.get("status")=="item_anchor" and isinstance(file,str),f"invalid reference: {row}")
        path=(root/file).resolve(strict=True)
        require(path.is_relative_to(root) and path.is_file() and path.suffix==".blood",f"outside staged source: {file}")
        data=path.read_bytes()
        require(type(start) is int and type(end) is int and 0 <= start < end <= len(data) and bool(data[start:end].decode("utf-8").strip()),f"invalid reference anchor: {row}")
        # Compiler stdout is retained unchanged. Normalize the checked report's
        # declaration location to the same staged relative-path convention.
        row["file"]=path.relative_to(root).as_posix()

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--checkout",type=Path,required=True)
    p.add_argument("--file",required=True)
    p.add_argument("--reader",type=Path,required=True)
    p.add_argument("--patch",type=Path,required=True)
    p.add_argument("--out",type=Path,required=True)
    p.add_argument("--syntax",action="store_true")
    a=p.parse_args()
    root=a.checkout.resolve(strict=True)
    rel=PurePosixPath(a.file)
    require(not rel.is_absolute() and ".." not in rel.parts and rel.suffix==".blood" and a.file==rel.as_posix() and "\\" not in a.file and "\0" not in a.file,"expected normalized relative .blood source path")
    name=rel.as_posix()
    source_path=(root/name).resolve(strict=True)
    require(source_path.is_relative_to(root) and source_path.is_file(),"selected source must be a file beneath the checkout")
    context=workspace_digest(root)
    data=source_path.read_bytes()
    source_hash=hashlib.sha256(data).hexdigest()
    out=a.out.resolve()
    require(not out.is_relative_to(root) and not out.exists(),"use a new work directory outside the source checkout")
    out.mkdir(parents=True,mode=0o700)
    exe=a.reader.resolve(strict=True)
    patch=a.patch.resolve(strict=True)
    exe_hash,patch_hash=sha(exe),sha(patch)
    env={**os.environ,"BLOOD_STD_STORE":"0","BLOOD_TOOLCHAIN":"local","BLOOD_TOOLCHAIN_AUTO":"0",
         "BLOOD_JOBS":"1","BLOOD_THREADS":"1","BLOOD_QUERY_CACHE_MB":"256","BLOOD_CACHE_DIR":str(out/"cache")}
    base=[str(exe),str(root),str(out/"db"),name]
    def invoke(suffix,extra):
        with (out/f"{suffix}.stdout").open("wb") as stdout,(out/f"{suffix}.stderr").open("wb") as stderr:
            result=subprocess.run(base+extra,cwd=root,env=env,stdout=stdout,stderr=stderr)
        (out/f"{suffix}.exit").write_text(f"{result.returncode}\n")
        if result.returncode:
            raise SystemExit(f"reader {suffix} failed: {out}/{suffix}.stderr")
        return read_json(out/f"{suffix}.stdout")
    report=invoke("facts",[])
    require(report.get("version")==1 and report.get("schema")==2 and report.get("schema_revision")==1 and report.get("compiler_sha")==PIN and isinstance(report.get("conditions"),list),"unexpected v2.1 reader version/pin/conditions")
    require(report.get("source_file")==name and report.get("source_sha256")==source_hash,"reader/source identity mismatch")
    for row in report["calls"]:
        verify_span(row,data,name)
    for row in report["expressions"]:
        verify_span(row,data,name)
        require(row["phase"] in ("typed","checked"),f"unexpected phase: {row}")
    for row in report.get("conditions",[]):
        verify_span(row,data,name)
        require(row.get("phase")=="typed" and row.get("materialized") is False and row.get("value_id") is None,
                f"condition is not a branch-only evidence record: {row}")
        require(row.get("kind") in ("and","or","is","negated_is") and type(row.get("continues_on_true")) is bool,
                f"invalid condition rule: {row}")
        require(row.get("type_origin") in ("checker_bool_materialization_rule","checker_dead_first_value"),
                f"invalid condition type origin: {row}")
        require((row.get("status")=="branch_checked" and isinstance(row.get("result_ty"),str)) or
                (row.get("status")=="type_unavailable" and row.get("result_ty") is None),
                f"invalid condition observation: {row}")
    verify_references(report["references"],root)
    for key,value in {"adapter_patch_sha256":patch_hash,"exporter_sha256":exe_hash,"workspace_sha256":context}.items():
        require(report.get(key,value)==value,f"reader identity mismatch: {key}")
        report[key]=value
    report["calls"].sort(key=lambda r:(r["file"],r["start"],r["end"],r["caller"]))
    report["bodies"].sort(key=lambda r:r["caller"])
    syntax=invoke("syntax",["--syntax"]) if a.syntax else None
    if syntax is not None:
        require(syntax.get("version")==1 and syntax.get("source_sha256")==source_hash and syntax.get("file")==name and syntax.get("source_bytes")==len(data),"syntax/source identity mismatch")
    require(sha(source_path)==source_hash and workspace_digest(root)==context and sha(exe)==exe_hash and sha(patch)==patch_hash,"checked input changed during export")
    if syntax is not None:
        for key in ("declarations","expressions","types","patterns"):
            for row in syntax[key]:
                aa,bb=row["start"],row["end"]
                require(type(aa) is int and type(bb) is int and 0 <= aa <= bb <= len(data),f"invalid source syntax span: {row}")
                data[aa:bb].decode("utf-8")
        (out/"syntax.json").write_text(json.dumps(syntax,indent=2,ensure_ascii=False)+"\n")
    (out/"facts.json").write_text(json.dumps(report,indent=2,ensure_ascii=False)+"\n")
    print(name,len(report["expressions"]),"expression records",len(report["calls"]),"legacy direct calls",
          len(report["references"]),"references; SHA",sha(out/"facts.json"))

if __name__=="__main__":
    main()
