#!/usr/bin/env python3
"""Run one isolated compiler QuerySession over an exact set of source files.

The batch transport is JSONL; facts/syntax payloads are unchanged schema 2.1.
Raw stdout/stderr are kept. reports.json is written only after every report and
all input digests pass. Never trust partial stdout from a failed native reader.
"""
from __future__ import annotations
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import subprocess
import time

# Reuse the exact same validation contract as the tested v2.1 single-file wrapper.
# It is loaded from the adjacent pinned experimental adapter, not PYTHONPATH.
import importlib.util
_spec = importlib.util.spec_from_file_location("reader_v21_validation", Path(__file__).with_name("run-v2.1.py"))
if _spec is None or _spec.loader is None:
    raise RuntimeError("missing pinned v2.1 validation wrapper")
_v21 = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_v21)
PIN,require,sha,workspace_digest,verify_span,verify_references = (
    _v21.PIN,_v21.require,_v21.sha,_v21.workspace_digest,_v21.verify_span,_v21.verify_references
)
FACT_FIELDS = {"calls", "bodies", "checked_bodies", "expressions", "conditions", "declarations", "references"}

def parse_json(data):
    def unique(pairs):
        obj = {}
        for k,v in pairs:
            require(k not in obj, f"duplicate JSON member {k!r}")
            obj[k] = v
        return obj
    def reject(v):
        raise ValueError(f"non-finite JSON: {v}")
    return json.loads(data, object_pairs_hook=unique, parse_constant=reject)

def canonical_file(root, name):
    rel=PurePosixPath(name)
    require(not rel.is_absolute() and ".." not in rel.parts and rel.suffix==".blood" and
            name==rel.as_posix() and "\\" not in name and "\0" not in name,
            f"expected normalized relative .blood source path: {name!r}")
    path=root
    for part in rel.parts:
        path=path/part
        require(not path.is_symlink(),f"symlink in requested source: {name}")
    require(path.is_file() and path.resolve(strict=True).is_relative_to(root),f"selected source outside checkout: {name}")
    return path

def source_identity(data):
    return hashlib.sha256(data).hexdigest()



def validate_value_provenance(report, name):
    # This key is mandatory for the new packed-reader experiment. Do not
    # manufacture an absent receipt from typed rows or a clean Check.
    receipts=report.get("value_checked_bodies")
    require(isinstance(receipts,list) and all(isinstance(x,str) and x for x in receipts)
            and len(receipts)==len(set(receipts)),f"invalid/missing ValueBody receipts: {name}")
    observations=report.get("access_body_kinds")
    require(isinstance(observations,list),f"missing actual Access observations: {name}")
    kinds={"value","solved_header","solved_intrinsic","solved_impl_ops","solved_template",
           "solved_deferred","solved_concrete","access_unavailable","decode_unavailable"}
    observed_ids={}
    actual_values={}
    for row in observations:
        require(isinstance(row,dict) and set(row)=={"file","caller","body","id_hi","id_lo","kind","identity_match","facts_complete"},
                f"invalid Access observation envelope: {row}")
        caller=row["caller"]
        require(row["file"]==name and isinstance(caller,str) and caller and row["body"]==caller+"#cfg" and
                all(type(row[k]) is int and 0 <= row[k] < (1<<64) for k in ("id_hi","id_lo")) and
                row["kind"] in kinds and (row["facts_complete"] is None or type(row["facts_complete"]) is bool),
                f"invalid Access observation: {row}")
        unavailable=row["kind"] in ("access_unavailable","decode_unavailable")
        require((row["identity_match"] is None and row["facts_complete"] is None) if unavailable else
                type(row["identity_match"]) is bool,f"contradictory Access status: {row}")
        ident=(row["id_hi"],row["id_lo"])
        require(ident not in observed_ids or observed_ids[ident]==row,f"conflicting Access observations for same definition: {ident}")
        observed_ids[ident]=row
        if row["kind"]=="value" and row["identity_match"] is True and row["facts_complete"] is True:
            actual_values.setdefault(caller,set()).add(ident)
    require(set(actual_values)==set(receipts) and all(len(x)==1 for x in actual_values.values()),
            f"ValueBody receipts do not match complete actual Access observations: {name}")
    for caller in receipts:
        bodies=[r for r in report["checked_bodies"] if r.get("caller")==caller]
        decls=[r for r in report["declarations"] if r.get("caller")==caller and r.get("body")==caller+"#cfg"]
        require(len(bodies)==1 and isinstance(bodies[0].get("loans"),list) and isinstance(bodies[0].get("drops"),list),
                f"ValueBody receipt lacks exactly one complete checked body: {caller}")
        for phase in ("typed","checked"):
            rows=[r for r in decls if r.get("phase")==phase]
            require(len(rows)==1 and rows[0].get("file")==name,
                    f"ValueBody receipt lacks exact {phase} declaration: {caller}")

def validate_facts(report, root, name, data, context, exe_hash, patch_hash, *, reference_validator=verify_references):
    require(isinstance(report,dict) and report.get("version")==1 and report.get("schema")==2 and
            report.get("schema_revision")==1 and report.get("compiler_sha")==PIN and
            all(isinstance(report.get(k),list) for k in FACT_FIELDS),
            f"unexpected v2.1 report envelope: {name}")
    require(report.get("source_file")==name and report.get("source_sha256")==source_identity(data),
            f"reader/source identity mismatch: {name}")
    require(bool(report["expressions"] or report["calls"]),f"no semantic facts: {name}")
    for row in report["calls"]:
        verify_span(row,data,name)
    for row in report["expressions"]:
        verify_span(row,data,name)
        require(row["phase"] in ("typed","checked"),f"unexpected phase: {row}")
    for row in report["conditions"]:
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
    validate_value_provenance(report,name)
    reference_validator(report["references"],root)
    for key,value in {"adapter_patch_sha256":patch_hash,"exporter_sha256":exe_hash,"workspace_sha256":context}.items():
        require(report.get(key,value)==value,f"reader identity mismatch: {key}")
        report[key]=value
    report["calls"].sort(key=lambda r:(r["file"],r["start"],r["end"],r["caller"]))
    report["bodies"].sort(key=lambda r:r["caller"])

def validate_syntax(report, name, data):
    require(isinstance(report,dict) and report.get("version")==1 and report.get("source_sha256")==source_identity(data)
            and report.get("file")==name and report.get("source_bytes")==len(data),"syntax/source identity mismatch")
    for key in ("declarations","expressions","types","patterns"):
        require(isinstance(report.get(key),list),f"missing syntax table: {key}")
        for row in report[key]:
            aa,bb=row["start"],row["end"]
            require(type(aa) is int and type(bb) is int and 0 <= aa <= bb <= len(data),f"invalid source syntax span: {row}")
            data[aa:bb].decode("utf-8")

def decode_stream(stream, names):
    """Exactly two complete, ordered records per requested file. No silent extras."""
    for name in names:
        for kind in ("facts","syntax"):
            line=stream.readline()
            require(bool(line) and line.endswith(b"\n"),f"missing/incomplete {kind} envelope: {name}")
            envelope=parse_json(line)
            require(isinstance(envelope,dict) and set(envelope)=={"kind","report"} and envelope["kind"]==kind,
                    f"unexpected JSONL envelope, expected {kind}: {name}")
            report=envelope["report"]
            require(isinstance(report,dict) and report.get("source_file" if kind=="facts" else "file")==name,
                    f"wrong JSONL source identity: {name}/{kind}")
            yield name,kind,report
    require(stream.read(1)==b"","unexpected extra JSONL data")

def write_json(path, obj):
    path.write_text(json.dumps(obj,indent=2,ensure_ascii=False)+"\n",encoding="utf-8")

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--checkout",type=Path,required=True)
    p.add_argument("--file",action="append",required=True,help="repeat per selected source")
    p.add_argument("--reader",type=Path,required=True)
    p.add_argument("--patch",type=Path,required=True)
    p.add_argument("--out",type=Path,required=True)
    a=p.parse_args()
    root=a.checkout.resolve(strict=True)
    require(len(a.file)==len(set(a.file)),"duplicate selected source")
    names=sorted(a.file)
    selected={name:canonical_file(root,name) for name in names}
    context=workspace_digest(root)
    # Retain digests, not source contents of the whole batch. Files are
    # validated again, and the full workspace is checked before publication.
    hashes={name:sha(path) for name,path in selected.items()}
    out=a.out.resolve()
    require(not out.is_relative_to(root) and not out.exists(),"use a new work directory outside checkout")
    out.mkdir(parents=True,mode=0o700)
    exe,patch=a.reader.resolve(strict=True),a.patch.resolve(strict=True)
    exe_hash,patch_hash=sha(exe),sha(patch)
    env={**os.environ,"BLOOD_STD_STORE":"0","BLOOD_TOOLCHAIN":"local","BLOOD_TOOLCHAIN_AUTO":"0",
         "BLOOD_JOBS":"1","BLOOD_THREADS":"1","BLOOD_QUERY_CACHE_MB":"256","BLOOD_CACHE_DIR":str(out/"cache")}
    argv=[str(exe),str(root),str(out/"db"),"--batch",*names]
    start=time.monotonic()
    with (out/"batch.stdout.jsonl").open("wb") as stdout,(out/"batch.stderr").open("wb") as stderr:
        result=subprocess.run(argv,cwd=root,env=env,stdout=stdout,stderr=stderr)
    elapsed=time.monotonic()-start
    (out/"batch.exit").write_text(f"{result.returncode}\n")
    write_json(out/"batch-timing.json",{"reader_invocations":1,"wall_seconds":elapsed,"file_count":len(names)})
    require(result.returncode==0,f"batch reader failed: {out}/batch.stderr")
    dirs={n:out/f"file-{i:04d}" for i,n in enumerate(names)}
    # No complete manifest is available if decoding or validation fails.
    with (out/"batch.stdout.jsonl").open("rb") as stream:
        for name,kind,report in decode_stream(stream,names):
            data=selected[name].read_bytes()
            require(source_identity(data)==hashes[name],f"source changed during batch: {name}")
            if kind=="facts":
                validate_facts(report,root,name,data,context,exe_hash,patch_hash)
            else:
                validate_syntax(report,name,data)
            dirs[name].mkdir(mode=0o700,exist_ok=True)
            write_json(dirs[name]/f"{kind}.json",report)
    require(workspace_digest(root)==context and all(sha(p)==hashes[n] for n,p in selected.items()) and
            sha(exe)==exe_hash and sha(patch)==patch_hash,"checked input changed during batch")
    entries=[]
    for name in names:
        fact,syn=dirs[name]/"facts.json",dirs[name]/"syntax.json"
        entries.append({"relative":name,"facts":fact.relative_to(out).as_posix(),
                        "syntax":syn.relative_to(out).as_posix(),"facts_sha256":sha(fact),"syntax_sha256":sha(syn)})
    manifest={"schema":1,"compiler_sha":PIN,"workspace_sha256":context,"adapter_patch_sha256":patch_hash,
              "exporter_sha256":exe_hash,"files":entries}
    # This final marker is the exact trusted import contract. Publish atomically.
    temp=out/"reports.json.tmp"
    write_json(temp,manifest)
    temp.rename(out/"reports.json")
    print(f"{len(names)} files; one reader invocation; {elapsed:.3f}s; manifest {sha(out/'reports.json')}")

if __name__=="__main__":
    main()

