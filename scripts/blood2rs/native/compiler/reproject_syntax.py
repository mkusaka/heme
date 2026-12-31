#!/usr/bin/env python3
"""Refresh only real compiler Surface reports; retain already verified checked facts.

This orchestrates two pinned compiler binaries. It does not infer syntax,
parse Blood, fabricate semantic rows, edit source or generate Rust.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess

PIN = "c3b7430d145ebedb7248e0b92a86780d14c8c211"
EXCLUDED = {".git", ".blood", "__pycache__"}

def sha(data):
    return hashlib.sha256(data).hexdigest()

def safe_fragment(fragment):
    return bool(fragment) and fragment not in {".", ".."} and all(32 <= ord(x) < 127 and x not in '"\\/' for x in fragment)

def workspace_digest(root):
    if root.is_symlink() or not root.is_dir():
        raise ValueError("workspace is not a regular directory")
    paths = {}
    for base, dirs, files in os.walk(root, followlinks=False):
        base = Path(base)
        dirs[:] = sorted(x for x in dirs if x not in EXCLUDED)
        for name in dirs:
            if not safe_fragment(name) or (base/name).is_symlink():
                raise ValueError("ambiguous or symlinked workspace directory")
        for name in files:
            if name in EXCLUDED:
                continue
            path = base/name
            if not safe_fragment(name) or path.is_symlink():
                raise ValueError("ambiguous or symlinked workspace file")
            if not name.endswith(".blood") and name != "package.lock":
                continue
            if not path.is_file():
                raise ValueError("non-regular compiler source")
            before = path.stat()
            data = path.read_bytes()
            after = path.stat()
            if (before.st_dev,before.st_ino,before.st_mtime_ns,before.st_size) != (after.st_dev,after.st_ino,after.st_mtime_ns,after.st_size):
                raise ValueError("workspace changed while being hashed")
            paths[path.relative_to(root).as_posix()] = sha(data)
    if not paths:
        raise ValueError("no workspace sources")
    return sha(json.dumps(paths,sort_keys=True,separators=(",",":")).encode())

def require_digest(value):
    if len(value)!=64 or any(x not in "0123456789abcdef" for x in value):
        raise ValueError("not a SHA-256 digest")
    return value

def verify_report(data, file, source):
    if data.get("version") != 1 or data.get("file") != file or data.get("source_sha256") != sha(source) or data.get("source_bytes") != len(source):
        raise ValueError(f"Surface source identity mismatch: {file}")

def verified_projection(old, new, facts, file, source):
    verify_report(old,file,source);verify_report(new,file,source)
    if facts["version"] != 1 or facts["schema"] != 2 or facts["compiler_sha"] != PIN or facts["source_file"] != file or facts["source_sha256"] != sha(source):
        raise ValueError(f"semantic source identity mismatch: {file}")
    for table in ("declarations","expressions","types","patterns"):
        if len(old[table]) != len(new[table]):
            raise ValueError(f"changed Surface arena length: {file} {table}")
        for a,b in zip(old[table],new[table]):
            keys = ["id","start","end"]
            if table == "declarations":
                keys += ["name","ns"]
            if any(a.get(k)!=b.get(k) for k in keys):
                raise ValueError(f"changed Surface identity: {file} {table} {a.get('id')}")
            if a["kind"] != b["kind"] and a["kind"]!="unsupported":
                raise ValueError(f"changed previously supported Surface kind: {file} {table} {a.get('id')}")
            if a.get("canonical") and a["canonical"] != b.get("canonical"):
                raise ValueError(f"changed compiler canonical binding: {file}")
            # An additive parser revision must not rewrite *any* old field
            # where the earlier parser already recognized a node. A former
            # unsupported node is the only ordinary kind-transition case;
            # its source/arena identity and checked test body remain required.
            if a["kind"] != "unsupported" or b["kind"] == "unsupported":
                if any(k not in b or a[k]!=b[k] for k in a):
                    raise ValueError(f"changed legacy Surface field: {file} {table} {a.get('id')}")
    bodies={x["caller"] for x in facts["checked_bodies"]}
    for d in new["declarations"]:
        if d["kind"] != "test":
            continue
        name=d.get("canonical") or ((d["ns"]+".") if d["ns"] else "")+d["name"]
        if name not in bodies or not isinstance(d.get("root"),int) or not 0<=d["root"]<len(new["expressions"]):
            raise ValueError(f"missing real checked test body or syntax root: {file} {name}")
        if not any(x["caller"]==name and x["kind"]=="test" and x["phase"]=="checked" and x["file"]==file and x["start"]<=d["start"] and x["end"]==d["end"] for x in facts["declarations"]):
            raise ValueError(f"missing checked test declaration anchor: {file} {name}")

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--manifest",required=True,type=Path)
    parser.add_argument("--reader",required=True,type=Path)
    parser.add_argument("--combined-reader",action="store_true",help="use the actual combined compiler reader's --syntax-only branch; never run semantic queries")
    parser.add_argument("--out",required=True,type=Path)
    args=parser.parse_args()
    manifest_path=args.manifest.resolve(strict=True); reader=args.reader.resolve(strict=True)
    manifest=json.loads(manifest_path.read_bytes())
    if manifest["version"] != 1 or not manifest["files"]:
        raise ValueError("manifest schema refused")
    semantic=require_digest(manifest["exporter_sha256"])
    if manifest.get("semantic_exporter_sha256",semantic)!=semantic:
        raise ValueError("semantic exporter identity mismatch")
    syntax_digest=sha(reader.read_bytes())
    root=Path(manifest["workspace_root"]).resolve(strict=True)
    expected=require_digest(manifest["workspace_sha256"])
    if workspace_digest(root)!=expected:
        raise ValueError("original checked workspace digest mismatch")
    out=args.out.resolve()
    if out==root or root in out.parents:
        raise ValueError("new syntax outputs must be outside checked workspace")
    out.mkdir(parents=False,exist_ok=False)
    rows=[];seen=set()
    for f in manifest["files"]:
        rel=f["relative"]
        if any(not safe_fragment(part) for part in rel.split("/")) or rel in seen:
            raise ValueError("duplicate or invalid source path")
        seen.add(rel)
        path=root/rel
        if path!=Path(f["source"]) or not path.is_file() or path.is_symlink():
            raise ValueError("source path mismatch")
        src=path.read_bytes()
        old_bytes=Path(f["syntax"]).read_bytes();fact_bytes=Path(f["facts"]).read_bytes()
        if sha(old_bytes)!=require_digest(f["syntax_sha256"]) or sha(fact_bytes)!=require_digest(f["facts_sha256"]):
            raise ValueError("old report digest mismatch")
        old=json.loads(old_bytes); facts=json.loads(fact_bytes)
        command = [str(reader),str(root),str(out/"unused-syntax-db"),rel,"--syntax"] if args.combined_reader else [str(reader),str(path),rel]
        proc=subprocess.run(command,capture_output=True,check=True)
        new=json.loads(proc.stdout)
        verified_projection(old,new,facts,rel,src)
        if path.read_bytes()!=src:
            raise ValueError("source changed during syntax projection")
        dest=out/rel/"syntax.json";dest.parent.mkdir(parents=True,exist_ok=False)
        dest.write_bytes(proc.stdout)
        (dest.parent/"syntax.stderr").write_bytes(proc.stderr)
        rows.append(dict(f,syntax=str(dest),syntax_sha256=sha(proc.stdout)))
        counts={kind:sum(d["kind"]==kind for d in new["declarations"]) for kind in ("fn","struct","const","enum","test","unsupported")}
        print(f"{rel}: declarations={counts}; syntax_sha256={sha(proc.stdout)}",flush=True)
    if workspace_digest(root)!=expected:
        raise ValueError("checked workspace changed during syntax projection")
    if sha(reader.read_bytes())!=syntax_digest:
        raise ValueError("syntax exporter changed during projection")
    result=dict(manifest,semantic_exporter_sha256=semantic,syntax_exporter_sha256=syntax_digest,files=rows)
    (out/"manifest.json").write_text(json.dumps(result,sort_keys=True,indent=2)+"\n")
    print(f"projected {len(rows)} actual files, unchanged checked facts; manifest={out/'manifest.json'}")

if __name__=="__main__":
    main()
