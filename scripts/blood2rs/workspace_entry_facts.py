#!/usr/bin/env python3
"""Observe the real manifest entry and its checked dependencies, without host execution.

This is deliberately not a slice translator. A fresh original-workspace
check must have passed first. All application files and locked packages are
retained; only a separate source-projection workspace adds the exact pinned
std member required by the experimental facts reader. The original
workspace manifest and lock are never modified. Reported compiler references
are not yet a transitive executable Rust application closure.
"""
import argparse
import importlib.util
import time
from collections import Counter
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import subprocess
import sys

import bparse
from checked_facts import FactsError, workspace_digest, is_value_body_patch
from host_inventory import full
from target import BLOOD, VERSION, batch_wrapper_for, validate_report, validate_surface, save
from target_closure import TargetError, digest, relative, snapshot, wire
from target_workspace import fields, inventory, literal, string, verify_workspace_report


def exact_entry(files, graph):
    """Find precisely the canonical manifest entry in the owning package."""
    prefix=graph["members"][graph["entry"]]["path"]+"/"
    manifest=fields(bparse.lex(files[prefix+"package.blood"].decode()),"Package")
    name=string(manifest,"entry")
    if not re.fullmatch(r"[A-Za-z_]\w*(?:\.[A-Za-z_]\w*)+",name,re.ASCII):
        raise TargetError("expected a qualified literal manifest entry")
    leaf=name.rsplit(".",1)[-1].encode("ascii")
    found=[]
    for path,data in sorted(files.items()):
        if (not path.startswith(prefix) or not path.endswith(".blood")
                or path.endswith(("_tests.blood","/package.blood")) or leaf not in data):
            continue
        # A byte prefilter authorizes nothing. The strict AST decides.
        if not re.search(rb"\bfn\s+(?:[A-Za-z_]\w*\.)*"+re.escape(leaf)+rb"\b",data):
            continue
        items,_=bparse.parse_src(data.decode(),sig=True,strict=True)
        for it in items:
            if it.k=="fn" and full(it.ns,it.name)==name:
                found.append({"file":path,"name":name,"start":it.start,"end":it.end,
                              "source_sha256":digest(data)})
    if len(found)!=1:
        raise TargetError(f"expected one exact manifest entry {name}, found {len(found)}")
    return found[0]


def projected_manifest(raw):
    """No silent dropping of unknown workspace policies."""
    ts=bparse.lex(raw.decode())
    if len(ts)<3 or ts[0].v!="Workspace" or ts[1].v!="{":
        raise TargetError("expected a literal Workspace manifest")
    i=2; record={}
    while ts[i].v!="}":
        t=ts[i]
        if (t.k!="id" or t.v not in ("toolchain","members")
                or t.v in record or ts[i+1].v!=":"):
            raise TargetError("unsupported, duplicate or computed workspace field")
        key=t.v;i+=2
        if key=="toolchain":
            record[key]=literal(ts[i]);i+=1
        else:
            if ts[i].v!="[":raise TargetError("workspace members must be a literal array")
            i+=1; members=[]
            while ts[i].v!="]":
                members.append(literal(ts[i]));i+=1
                if ts[i].v==",":i+=1
            i+=1;record[key]=members
        if ts[i].v==",":i+=1
    if (ts[i+1].k!="eof" or set(record)!={"toolchain","members"}
            or record["toolchain"]!=VERSION):
        raise TargetError("unsupported workspace policy, trailing tokens or toolchain")
    members=record["members"]
    if any(not re.fullmatch(r"[A-Za-z0-9_./*?-]+",m) or
           any(p in ("",".","..",".git") for p in m.split("/")) for m in members):
        raise TargetError("unsupported workspace member path")
    if not members or len(set(members))!=len(members) or any(
        m=="std" or PurePosixPath("std").match(m) for m in members):
        raise TargetError("duplicate, absent, or ambiguous std workspace member")
    return (f'Workspace {{ toolchain: "{VERSION}", members: {json.dumps(["std", *members])} }}\n').encode()


def verify_original(run_dir, files, graph, revision, compiler):
    receipt=wire((run_dir/"receipt.json").read_bytes())
    raw=(run_dir/"workspace-check.json").read_bytes()
    root=run_dir/"pinned"
    if (receipt.get("status")!="workspace-checked" or receipt.get("checked") is not True
            or receipt.get("rust_ready") is not False or receipt.get("revision")!=revision
            or receipt.get("compiler_sha")!=BLOOD or receipt.get("compiler_sha256")!=digest(compiler.read_bytes())
            or receipt.get("tracked_files")!=len(files)):
        raise TargetError("need a complete matching original-workspace check receipt")
    if root.resolve()!=root or workspace_digest(root)!=receipt.get("workspace_sha256"):
        raise TargetError("original checked workspace changed")
    for path,data in files.items():
        p=root/path
        if p.resolve()!=p or not p.is_file() or p.read_bytes()!=data:
            raise TargetError(f"original checked tracked file differs: {path}")
    actual=receipt.get("workspace",{})
    for k,v in graph.items():
        if actual.get(k)!=v:
            raise TargetError(f"original checked graph differs in {k}")
    observed=wire(raw)
    verify_workspace_report(graph,observed)
    if actual.get("bindings")!=graph["bindings"] or actual.get("checked_packages")!=graph["checked_packages"]:
        raise TargetError("original checked package evidence disagrees")
    if graph["locked"] and actual.get("frozen_packages") is not True:
        raise TargetError("locked source requires completed official offline frozen fetch")
    return {"receipt_sha256":digest((run_dir/"receipt.json").read_bytes()),
            "report_sha256":digest(raw),"workspace_sha256":receipt["workspace_sha256"],
            "bindings":graph["bindings"],"packages":graph["checked_packages"]}


def regular_tree(root):
    """Reject links/special files; hash every file in a trusted copied cache."""
    if root.resolve()!=root or not root.is_dir():
        raise TargetError(f"invalid cache directory {root}")
    result={}
    for here,dirs,names in os.walk(root,followlinks=False):
        base=Path(here)
        if any((base/d).is_symlink() for d in dirs):
            raise TargetError(f"cache contains linked directory: {here}")
        for name in names:
            p=base/name
            if p.is_symlink() or not p.is_file():
                raise TargetError(f"cache contains a nonregular file: {p}")
            key=p.relative_to(root).as_posix()
            with p.open("rb") as f:
                import hashlib
                result[key]=hashlib.file_digest(f,"sha256").hexdigest()
    return dict(sorted(result.items()))


def locked_sources(cache, graph, blood):
    """Bind every locked Blood source anchor to an exact upstream Git blob.

    Nested locked packages are separate source roots, not part of the parent
    provider's exported source tree. Unknown packages/hashes are refused.
    """
    result={}
    locked=graph["locked"]
    for package,dep in sorted(locked.items()):
        if (dep["commit"]!=BLOOD or not re.fullmatch(r"blake3:[0-9a-f]{64}",dep["hash"])):
            raise TargetError(f"unsupported locked source identity {package}")
        path=relative(dep["path"])
        nested=[other["path"]+"/" for other in locked.values()
                if other["path"].startswith(path+"/")]
        expected={p.removeprefix(path+"/"):digest(data)
                  for p,data in snapshot(blood,BLOOD,path).items()
                  if not any(p.startswith(n) for n in nested)}
        slot=cache/dep["hash"].removeprefix("blake3:")
        actual={p:sha for p,sha in regular_tree(slot).items() if p.endswith(".blood")}
        if not expected or actual!=expected:
            raise TargetError(f"locked Blood source bytes differ: {package}")
        for p,sha in actual.items():
            result[str(slot/p)]={"sha256":sha,"package":package,"upstream_path":path+"/"+p,
                                 "cache_relative":(slot/p).relative_to(cache).as_posix()}
    return result


def locked_physical_path(path, locked):
    """Follow the pinned compiler's virtual locked path, never root/.blood.

    Blood v0.0.28 compiler/drive/session/root_key.blood
    ing_external_package_target maps .blood/pkgs/<hash>/<inner> to the
    guarded external cache slot. The catalogue here independently proves
    every slot's original Git source, including exact hash and inner path.
    """
    if not isinstance(path,str):return None
    if path in locked:return path,locked[path]
    prefix=".blood/pkgs/"
    if not path.startswith(prefix):return None
    rel=relative(path.removeprefix(prefix))
    key,sep,inner=rel.partition("/")
    if not sep or not re.fullmatch(r"[0-9a-f]{64}",key) or not inner.endswith(".blood"):
        raise TargetError(f"malformed compiler virtual locked path: {path}")
    matches=[(p,info) for p,info in locked.items() if info["cache_relative"]==rel]
    if len(matches)!=1:
        raise TargetError(f"unknown or ambiguous compiler virtual locked source: {path}")
    return matches[0]



def check_anchor_rows(reports, root, source_files, std, locked):
    """Classify and preserve all compiler item anchors; no escaping evidence."""
    edges={}
    for source,report in sorted(reports.items()):
        refs=report["references"]
        for row in refs:
            p,a,b=(row.get(k) for k in ("file","start","end"))
            if row.get("status")=="location_unavailable":
                if (p,a,b)!=(None,None,None):
                    raise TargetError("contradictory unavailable reference")
                bucket="unavailable"
            elif row.get("status")=="item_anchor":
                if not isinstance(p,str):raise TargetError("missing compiler anchor path")
                info=locked.get(p)
                if info:
                    q=Path(p)
                    expected=info["sha256"]
                else:
                    p=relative(p)
                    expected=(digest(source_files[p]) if p in source_files else
                              digest(std[p]) if p in std else None)
                    q=root/p
                if expected is None or q.resolve()!=q or not q.is_file():
                    raise TargetError(f"unverified compiler reference source: {p}")
                data=q.read_bytes()
                if (digest(data)!=expected or type(a) is not int or type(b) is not int
                        or not 0<=a<b<=len(data) or not data[a:b].decode().strip()):
                    raise TargetError(f"invalid compiler definition anchor: {p}:{a}..{b}")
                bucket="application" if p in source_files else "std" if p in std else "locked"
            else:
                raise TargetError("unknown compiler reference status")
            edge={**row,"request_file":source,"source_class":bucket}
            if bucket=="locked":
                edge["locked_identity"]=locked[p]
            key=json.dumps(edge,sort_keys=True,separators=(",",":"))
            if key not in edges:edges[key]={"reference":edge,"occurrences":0}
            edges[key]["occurrences"]+=1
    return [edges[k] for k in sorted(edges)]


def batch_adapter(receipt):
    path=batch_wrapper_for(receipt["adapter_patch_sha256"])
    spec=importlib.util.spec_from_file_location("entry_v23_batch",path)
    if spec is None or spec.loader is None:raise TargetError("missing reviewed batch validator")
    adapter=importlib.util.module_from_spec(spec);spec.loader.exec_module(adapter)
    return adapter


def decode_actual_entry_batch(raw,root,selected,receipt,locked):
    adapter=batch_adapter(receipt)
    names=sorted(selected)
    def verify_refs(rows, root):
        local=[]
        for row in rows:
            p=row.get("file")
            resolved=locked_physical_path(p,locked)
            if resolved is not None:
                if row.get("status")!="item_anchor":
                    raise TargetError("invalid external locked reference")
                # Both the compiler virtual key and actual read-only package
                # cache destination are bound to the exact original source.
                physical,info=resolved;q=Path(physical)
                if q.resolve()!=q or not q.is_file() or digest(q.read_bytes())!=info["sha256"]:
                    raise TargetError(f"stale locked definition anchor: {p}")
                adapter.verify_span(dict(row,file=physical),q.read_bytes(),physical)
                if physical!=p:
                    row["compiler_virtual_file"]=p
                    row["file"]=physical
            else:local.append(row)
        adapter.verify_references(local,root)
    facts={};syntax={}
    with raw.open("rb") as stream:
        for name,kind,report in adapter.decode_stream(stream,names):
            data=selected[name]
            if (root/name).read_bytes()!=data:raise TargetError(f"original projection changed: {name}")
            if kind=="facts":
                adapter.validate_facts(report,root,name,data,receipt["workspace_sha256"],
                    receipt["exporter_sha256"],receipt["adapter_patch_sha256"],reference_validator=verify_refs)
                validate_report(report,name,data,new_value_body=True)
                facts[name]=report
            else:
                adapter.validate_syntax(report,name,data);validate_surface(report,name,data)
                syntax[name]=report
    return facts,syntax


def read_actual_entry_batch(out, root, selected, env, receipt, reader, patch, locked):
    """Use the exact v2.3 transport/semantic checks with an entry-only external
    anchor allowlist verified against pinned locked package source blobs.
    Never publish the ordinary slice import manifest for this special scope.
    """
    batch=out/"batch-reader";batch.mkdir(mode=0o700)
    raw=batch/"batch.stdout.jsonl"
    names=sorted(selected)
    start=time.monotonic()
    with raw.open("wb") as stdout,(batch/"batch.stderr").open("wb") as stderr:
        result=subprocess.run([str(reader),str(root),str(batch/"db"),"--batch",*names],
            cwd=root,env={**env,"BLOOD_CACHE_DIR":str(batch/"cache")},stdout=stdout,stderr=stderr)
    (batch/"batch.exit").write_text(f"{result.returncode}\n")
    save(batch/"batch-timing.json",{"reader_invocations":1,"file_count":len(names),"wall_seconds":time.monotonic()-start})
    if result.returncode:
        raise TargetError(f"entry reader refused; see {batch}/batch.stderr")
    facts,syntax=decode_actual_entry_batch(raw,root,selected,receipt,locked)
    if (workspace_digest(root)!=receipt["workspace_sha256"]
            or digest(reader.read_bytes())!=receipt["exporter_sha256"]
            or digest(patch.read_bytes())!=receipt["adapter_patch_sha256"]):
        raise TargetError("entry reader or workspace changed")
    manifest=[]
    for i,name in enumerate(names):
        directory=batch/f"file-{i:04d}";directory.mkdir()
        row={"relative":name,"source_sha256":digest(selected[name])}
        for kind,table in (("facts",facts),("syntax",syntax)):
            q=directory/f"{kind}.json";save(q,table[name])
            row[kind]=q.relative_to(batch).as_posix();row[kind+"_sha256"]=digest(q.read_bytes())
        manifest.append(row)
    save(out/"entry-reports.json",{"scope":"entry-observation-only; not slice import",
         **{k:receipt[k] for k in ("compiler_sha","workspace_sha256","exporter_sha256",
                                  "adapter_patch_sha256","locked_source_identities_sha256")},
         "files":manifest,"raw_jsonl_sha256":digest(raw.read_bytes())})
    receipt["entry_reports_sha256"]=digest((out/"entry-reports.json").read_bytes())
    return facts,syntax

def replay_single_entry_run(prior,root,staged,files,std,graph,blood,receipt,entry,out):
    """Reuse one explicitly trusted completed entry read, after full raw replay.

    No generic JSON import or fabricated facts. A previously chained resume
    is refused in this initial mode; further rounds can run in this process.
    """
    rp=wire((prior/"receipt.json").read_bytes())
    if (rp.get("status")!="entry-observed" or rp.get("resumed_from_entry_receipt_sha256")
            or len(rp.get("rounds",[]))>1 or rp.get("entry")!=entry
            or any(rp.get(k)!=receipt.get(k) for k in ("original_check","revision",
                    "compiler_sha","workspace_sha256","adapter_patch_sha256",
                    "exporter_sha256","projection_manifest_sha256"))):
        raise TargetError("resume requires one matching completed verified entry read")
    previous=prior/"pinned"
    if (previous.resolve()!=previous or workspace_digest(previous)!=receipt["workspace_sha256"]
            or any(not (previous/p).is_file() or (previous/p).read_bytes()!=data for p,data in staged.items())):
        raise TargetError("previous projected workspace bytes changed")
    old_locked=locked_sources(prior/"entry-pkgs",graph,blood) if graph["locked"] else {}
    lid=(prior/"locked-source-identities.json").read_bytes()
    if wire(lid)!=old_locked or digest(lid)!=rp.get("locked_source_identities_sha256"):
        raise TargetError("previous locked source identities changed")
    manifest_raw=(prior/"entry-reports.json").read_bytes()
    if digest(manifest_raw)!=rp.get("entry_reports_sha256"):
        raise TargetError("previous validated entry report manifest changed")
    m=wire(manifest_raw)
    if (m.get("scope")!="entry-observation-only; not slice import"
            or any(m.get(k)!=rp.get(k) for k in ("compiler_sha","workspace_sha256",
                        "adapter_patch_sha256","exporter_sha256","locked_source_identities_sha256"))
            or not isinstance(m.get("files"),list)):
        raise TargetError("previous entry report identity mismatch")
    selected={}
    for row in m["files"]:
        path=relative(row["relative"])
        if path in selected or path not in files or row.get("source_sha256")!=digest(files[path]):
            raise TargetError("previous entry source report stale or duplicate")
        selected[path]=files[path]
    if (sorted(selected)!=rp.get("selected_files") or entry["file"] not in selected):
        raise TargetError("previous checked entry file set changed")
    batch=prior/"batch-reader";raw=batch/"batch.stdout.jsonl"
    if (raw.resolve()!=raw or digest(raw.read_bytes())!=m.get("raw_jsonl_sha256")
            or (batch/"batch.exit").read_bytes()!=b"0\n"):
        raise TargetError("previous raw entry batch changed or failed")
    timing=wire((batch/"batch-timing.json").read_bytes())
    if timing.get("reader_invocations")!=1 or timing.get("file_count")!=len(selected):
        raise TargetError("previous entry batch timing/file count mismatch")
    facts,syntax=decode_actual_entry_batch(raw,previous,selected,rp,old_locked)
    dest=out/"resumed-round";dest.mkdir()
    (dest/"receipt.json").write_bytes((prior/"receipt.json").read_bytes())
    (dest/"locked-source-identities.json").write_bytes(lid)
    (dest/"entry-reports.json").write_bytes(manifest_raw)
    raw_dest=dest/"batch-reader";raw_dest.mkdir()
    for name in ("batch.stdout.jsonl","batch.stderr","batch.exit","batch-timing.json"):
        shutil.copyfile(batch/name,raw_dest/name)
    for row in m["files"]:
        path=row["relative"]
        for kind,table in (("facts",facts),("syntax",syntax)):
            q=batch/relative(row[kind])
            prior_bytes=q.read_bytes()
            if q.resolve()!=q or digest(prior_bytes)!=row[kind+"_sha256"] or wire(prior_bytes)!=table[path]:
                raise TargetError("previous normalized report differs from actual raw replay")
            cp=raw_dest/relative(row[kind]);cp.parent.mkdir(parents=True,exist_ok=True);cp.write_bytes(prior_bytes)
    return facts,syntax,old_locked,{"directory":"resumed-round","files":sorted(selected),
          "report_sha256":digest(manifest_raw),"reused_verified_actual":True}



def project_catalog_syntax(reader,root,facts,syntax,files,out):
    """Independent actual compiler catalog identity, not semantic completion."""
    projection=Path(__file__).resolve().parent/"native/compiler/reproject_syntax.py"
    spec=importlib.util.spec_from_file_location("entry_reprojection",projection)
    if spec is None or spec.loader is None:raise TargetError("missing syntax validation")
    module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
    reader_sha=digest(reader.read_bytes())
    result={};identities=[]
    for path,old in sorted(syntax.items()):
        source=files[path];p=root/path
        if p.resolve()!=p or p.read_bytes()!=source:raise TargetError("entry catalog source changed")
        row=subprocess.run([str(reader),str(p),path],cwd=root,capture_output=True,check=True)
        new=wire(row.stdout)
        module.verified_projection(old,new,facts[path],path,source)
        validate_surface(new,path,source)
        stage=new.get("stage_declarations")
        if type(stage) is not list or len(stage)!=len(new["declarations"]):
            raise TargetError("missing exact actual compiler catalog declaration identities")
        for a,b in zip(new["declarations"],stage,strict=True):
            if (any(a.get(k)!=b.get(k) for k in ("id","start","end")) or
                    (a.get("canonical") and a["canonical"]!=b.get("canonical")) or
                    type(b.get("kind")) is not str):
                raise TargetError(f"catalog item identity differs: {path}")
            lo,hi=b.get("name_start"),b.get("name_end")
            if lo is None and hi is None and b.get("kind")=="impl" and b.get("name")=="":
                # An actual impl is not a source identifier declaration.
                # Never fabricate a name or use it for canonical lookup.
                continue
            if (type(lo) is not int or type(hi) is not int or not b["start"]<=lo<=hi<=b["end"]):
                raise TargetError(f"invalid catalog original name span: {path}")
            source[lo:hi].decode("utf-8")
        q=out/path/"syntax.json";q.parent.mkdir(parents=True,exist_ok=True)
        q.write_bytes(row.stdout);(q.parent/"syntax.stderr").write_bytes(row.stderr)
        result[path]=new
        identities.append({"relative":path,"source_sha256":digest(source),"syntax_sha256":digest(row.stdout)})
    if digest(reader.read_bytes())!=reader_sha:
        raise TargetError("entry catalog reader changed")
    save(out/"catalog-receipt.json",{"producer":"actual independent Surface catalog only",
        "syntax_exporter_sha256":reader_sha,"files":identities})
    return result



def entry_observation(entry, facts, syntax, edge_rows):
    name=entry["name"]
    body=name+"#cfg"
    surface=[r for r in syntax["declarations"]
             if r.get("canonical")==name and r.get("kind")=="fn"]
    if (len(surface)!=1 or any(surface[0].get(k)!=entry[k] for k in ("start","end"))):
        raise TargetError("official Surface entry identity differs from original declaration")
    decls=[r for r in facts["declarations"] if r.get("caller")==name and r.get("body")==body]
    for phase in ("typed","checked"):
        rows=[r for r in decls if r.get("phase")==phase]
        if (len(rows)!=1 or rows[0].get("file")!=entry["file"] or rows[0].get("kind")!="fn"
                or not rows[0]["start"]<=entry["start"]<entry["end"]==rows[0]["end"]):
            raise TargetError(f"missing exact {phase} declaration of the original entry")
    access=[r for r in facts["access_body_kinds"] if r.get("caller")==name]
    checked=[r for r in facts["checked_bodies"] if r.get("caller")==name]
    if (len(checked)!=1 or not access or any(
            r.get("identity_match") is not True or r.get("facts_complete") is not True for r in access)):
        raise TargetError("original entry lacks a complete actual Access body")
    direct=[r for r in facts["calls"] if r.get("caller")==name]
    refs=[r for r in edge_rows if r["reference"].get("caller")==name]
    return {**entry,"compiler_resolved":True,"surface_id":surface[0]["id"],
            "complete_access_body":True,"access_observations":access,"actual_calls":direct,
            "direct_reference_records":refs,
            "reference_classes":dict(Counter(r["reference"]["source_class"] for r in refs)),
            "typed_checked_declarations":decls,"checked_body":checked[0]}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for name in ("source","blood","compiler","reader","patch","workspace-check-run","out"):
        p.add_argument("--"+name,required=True,type=lambda x:Path(x).resolve())
    p.add_argument("--revision",required=True)
    p.add_argument("--entry-package",required=True)
    p.add_argument("--include-file",action="append",default=[],
                   help="additional original .blood file inside the declared entry dependency order")
    p.add_argument("--catalog-reader",type=lambda x:Path(x).resolve(),
                   help="trusted independent actual compiler catalog syntax reader for unprojected type/service declaration anchors")
    p.add_argument("--resume-entry-run",type=lambda x:Path(x).resolve(),
                   help="explicit trusted prior single-batch entry observation; verify every raw/normalized report again")
    p.add_argument("--follow-rounds",type=int,default=0,
                   help="automatically request pending original application-reference files in bounded fresh batches")
    p.add_argument("--max-observed-files",type=int,default=16,
                   help="explicit upper bound on the union of requested source files")
    a=p.parse_args()
    if not 0<=a.follow_rounds<=64 or not 1<=a.max_observed_files<=512:
        p.error("invalid bounded entry-reference observation limits")
    if a.resume_entry_run and (a.follow_rounds<1 or a.include_file or a.out.is_relative_to(a.resume_entry_run)):
        p.error("resume requires additional bounded follow rounds, no explicit include files and a fresh outside output")
    if a.out.exists() or any(a.out.is_relative_to(x) for x in (a.source,a.blood,a.workspace_check_run)):
        p.error("choose a fresh output outside all existing inputs")
    a.out.mkdir(parents=True)
    receipt={"status":"incomplete","scope":"actual original entry observations; no Rust emitted, app linked or executed",
             "revision":a.revision,"compiler_sha":BLOOD,"host_linked":False,"host_executed":False,
             "rust_ready":False}
    save(a.out/"receipt.json",receipt)
    try:
        if not re.fullmatch(r"(?:[0-9a-f]{40}|[0-9a-f]{64})",a.revision):
            raise TargetError("expected an exact source revision")
        exe_sha,patch_sha=digest(a.reader.read_bytes()),digest(a.patch.read_bytes())
        if not is_value_body_patch(patch_sha):
            raise TargetError("entry evidence currently requires the reviewed ValueBody reader patch")
        files=snapshot(a.source,a.revision,None)
        graph=inventory(files,a.entry_package)
        if graph["unresolved"] or graph["toolchain"]!=VERSION:
            raise TargetError("unresolved original workspace or toolchain mismatch")
        original=verify_original(a.workspace_check_run,files,graph,a.revision,a.compiler)
        entry=exact_entry(files,graph)
        requested=[entry["file"],*map(relative,a.include_file)]
        prefixes=[graph["members"][n]["path"]+"/" for n in graph["declared_dependency_order"] if n in graph["members"]]
        if (len(requested)>a.max_observed_files or len(requested)!=len(set(requested)) or any(p not in files or not p.endswith(".blood")
                or p.endswith(("_tests.blood","/package.blood")) or not any(p.startswith(x) for x in prefixes)
                for p in requested)):
            raise TargetError("additional evidence must name unique original production .blood files in the entry DAG")
        std=snapshot(a.blood,BLOOD,"std")
        if set(files)&set(std):raise TargetError("local std source collides with the original workspace")
        root=a.out/"pinned";root.mkdir()
        projection=projected_manifest(files["workspace.blood"])
        staged={**files,**std,"workspace.blood":projection}
        for path,data in staged.items():
            q=root/path;q.parent.mkdir(parents=True,exist_ok=True);q.write_bytes(data)
        subprocess.run(["git","init","-q",str(root)],check=True)
        cache=a.out/"entry-pkgs"
        if graph["locked"]:
            prior_cache=a.workspace_check_run/"pkgs"
            before=regular_tree(prior_cache)
            shutil.copytree(prior_cache,cache)
            if regular_tree(cache)!=before:raise TargetError("locked cache changed while copying")
            locked=locked_sources(cache,graph,a.blood)
        else:
            cache.mkdir(parents=True)
            locked={}
        save(a.out/"locked-source-identities.json",locked)
        env={**os.environ,"HOME":str(a.out/"home"),"BLOOD_PKG_CACHE":str(cache),
             "BLOOD_OFFLINE":"1","GIT_CONFIG_NOSYSTEM":"1","GIT_CONFIG_GLOBAL":os.devnull,
             "GIT_ALLOW_PROTOCOL":"file","BLOOD_TOOLCHAIN":"local","BLOOD_TOOLCHAIN_AUTO":"0",
             "BLOOD_STD_STORE":"0","BLOOD_JOBS":"1","BLOOD_THREADS":"1","BLOOD_QUERY_CACHE_MB":"128"}
        (a.out/"home").mkdir()
        selected={p:files[p] for p in requested}
        receipt.update(original_check=original,entry=entry,selected_files=sorted(requested),
                       original_manifest_sha256=digest(files["workspace.blood"]),
                       projection_manifest_sha256=digest(projection),source_files=len(files),
                       std_source_files=len(std),locked_blood_sources=len(locked),
                       locked_source_identities_sha256=digest((a.out/"locked-source-identities.json").read_bytes()),
                       workspace_sha256=workspace_digest(root),
                       exporter_sha256=exe_sha,adapter_patch_sha256=patch_sha)
        save(a.out/"receipt.json",receipt)
        from entry_dependency_cone import plan
        facts={};syntax={};rounds=[]
        round_dir=a.out
        selected_next=selected
        all_locked=dict(locked)
        if a.resume_entry_run:
            facts,syntax,old_locked,prior_round=replay_single_entry_run(a.resume_entry_run,root,staged,files,std,
                graph,a.blood,receipt,entry,a.out)
            all_locked.update(old_locked)
            edges=check_anchor_rows(facts,root,files,std,all_locked)
            catalog=(project_catalog_syntax(a.catalog_reader,root,facts,syntax,files,a.out/"catalog-syntax")
                     if a.catalog_reader else syntax)
            cone=plan(entry,files,facts,edges,catalog)
            prior_round["cone_counts"]=cone["counts"];rounds.append(prior_round)
            receipt["resumed_from_entry_receipt_sha256"]=digest((a.resume_entry_run/"receipt.json").read_bytes())
            receipt["rounds"]=rounds;receipt["selected_files"]=sorted(facts)
            save(a.out/"entry-cone.json",cone);save(a.out/"receipt.json",receipt)
            remaining=a.max_observed_files-len(facts)
            pending=[row["file"] for row in cone["pending_application_files"]]
            if remaining<=0 or not pending:
                raise TargetError("no budgeted pending application frontier to resume")
            selected_next={p:files[p] for p in pending[:remaining]}
            round_dir=a.out/"round-001";round_dir.mkdir()
        while True:
            next_facts,next_syntax=read_actual_entry_batch(round_dir,root,selected_next,env,receipt,a.reader,a.patch,locked)
            if set(facts)&set(next_facts):raise TargetError("duplicate entry batch source")
            facts.update(next_facts);syntax.update(next_syntax)
            if workspace_digest(root)!=receipt["workspace_sha256"] or any(
                    not (root/p).is_file() or (root/p).read_bytes()!=data for p,data in staged.items()):
                raise TargetError("projected workspace changed during compiler read")
            if graph["locked"] and locked_sources(cache,graph,a.blood)!=locked:
                raise TargetError("locked source changed during compiler read")
            if a.resume_entry_run and graph["locked"] and locked_sources(
                    a.resume_entry_run/"entry-pkgs",graph,a.blood)!=old_locked:
                raise TargetError("previous verified locked source changed during follow read")
            edges=check_anchor_rows(facts,root,files,std,all_locked)
            catalog=(project_catalog_syntax(a.catalog_reader,root,facts,syntax,files,a.out/"catalog-syntax")
                     if a.catalog_reader else syntax)
            cone=plan(entry,files,facts,edges,catalog)
            save(a.out/"entry-cone.json",cone)
            rounds.append({"directory":round_dir.relative_to(a.out).as_posix(),
                         "files":sorted(selected_next),"report_sha256":receipt["entry_reports_sha256"],
                         "cone_counts":cone["counts"]})
            receipt["rounds"]=rounds
            receipt["selected_files"]=sorted(facts)
            save(a.out/"receipt.json",receipt)
            pending=[row["file"] for row in cone["pending_application_files"]]
            remaining=a.max_observed_files-len(facts)
            if not pending or len(rounds)>a.follow_rounds or remaining<=0:break
            selected_next={p:files[p] for p in pending[:remaining]}
            round_dir=a.out/f"round-{len(rounds):03d}";round_dir.mkdir()
        if a.catalog_reader:
            receipt["catalog_syntax_sha256"]=digest(a.catalog_reader.read_bytes())
            receipt["catalog_receipt_sha256"]=digest((a.out/"catalog-syntax/catalog-receipt.json").read_bytes())
        observation=entry_observation(entry,facts[entry["file"]],syntax[entry["file"]],edges)
        save(a.out/"entry-observation.json",observation)
        save(a.out/"reference-anchors.json",edges)
        receipt.update(status="entry-observed",cone_counts=cone["counts"],
                       application_reference_frontier_closed=cone["application_reference_frontier_closed"],
                       entry_cone_sha256=digest((a.out/"entry-cone.json").read_bytes()),
                       entry_observation_sha256=digest((a.out/"entry-observation.json").read_bytes()),
                       reference_anchors_sha256=digest((a.out/"reference-anchors.json").read_bytes()),
                       counts={p:{k:len(facts[p][k]) for k in ("calls","references","expressions","declarations","checked_bodies")}
                               for p in sorted(facts)})
        print(f'{entry["name"]} actual checked entry observed; no Rust generated: {a.out/"receipt.json"}')
    except (TargetError,FactsError,bparse.SyntaxErr,OSError,ValueError,KeyError,IndexError,subprocess.CalledProcessError) as exc:
        receipt["error"]=str(exc)
        raise SystemExit(str(exc)) from exc
    finally:save(a.out/"receipt.json",receipt)


if __name__=="__main__":main()
