#!/usr/bin/env python3
"""Prepare bounded exact product requests from independently checked Link receipts.

No compiler launch. Output is input selection only, never a proof. Before/after
a future actual query, repeat immutable source+locked-cache verification and
separately run the proof validator on the nested legacy report.
"""
from __future__ import annotations
import argparse, hashlib, json, os, pathlib, re, stat
P=pathlib.Path
PIN="c3b7430d145ebedb7248e0b92a86780d14c8c211"
PREFIX=".blood/pkgs/"
MAX_PRODUCTS=256
MAX_SOURCE_BYTES=8*1024*1024
MAX_REQUEST_BYTES=2*1024*1024
HEX=re.compile(r"[0-9a-f]{64}\Z")

def need(ok,reason):
    if not ok: raise ValueError(reason)

def hex64(v):
    return isinstance(v,str) and HEX.fullmatch(v) is not None

def sha_bytes(raw): return hashlib.sha256(raw).hexdigest()
def sha_file(p):
    with p.open("rb") as fd: return hashlib.file_digest(fd,"sha256").hexdigest()

def unique_pairs(pairs):
    d={}
    for k,v in pairs:
        need(k not in d,"duplicate JSON field")
        d[k]=v
    return d

def read_json(path,pin):
    need(path.is_absolute() and path.resolve(strict=True)==path and path.is_file() and not path.is_symlink(),"not a pinned regular path")
    raw=path.read_bytes()
    need(hex64(pin) and sha_bytes(raw)==pin,"input hash mismatch: "+str(path))
    return json.loads(raw,object_pairs_hook=unique_pairs)

def valid_relative(path):
    return (isinstance(path,str) and path and not path.startswith("/") and
            not any(c in path for c in ("\\","\x00",":")) and
            all(x not in ("",".","..") for x in path.split("/")))

def virtual_inner(path):
    if path.lower().startswith(".blood/pkgs/"):
        need(path.startswith(PREFIX),"noncanonical external prefix")
        rest=path[len(PREFIX):].split("/",1)
        need(len(rest)==2 and hex64(rest[0]) and valid_relative(rest[1]),"invalid virtual package path")
        return "/".join(rest)
    need(not path.lower().startswith(".blood/"),"reserved non-package path")
    return None

def identity(row):
    hi,lo,spec=row["id_hi"],row["id_lo"],row["specialization"]
    need(type(hi) is int and 0<=hi<2**64 and type(lo) is int and 0<=lo<2**64,"bad DefId")
    need(spec is None or hex64(spec),"bad specialization")
    return hi,lo,spec

def manifest(root,skip_git=False):
    need(root.is_absolute() and root.resolve(strict=True)==root and root.is_dir(),"noncanonical manifest root")
    out={}
    for base,dirs,files in os.walk(root,followlinks=False):
        directory=P(base)
        for d in list(dirs):
            p=directory/d
            need(not p.is_symlink() and stat.S_ISDIR(p.lstat().st_mode),"nonregular directory")
            if skip_git and directory==root and d==".git":dirs.remove(d)
        for name in files:
            p=directory/name
            need(not p.is_symlink() and stat.S_ISREG(p.lstat().st_mode),"nonregular source/cache file")
            out[p.relative_to(root).as_posix()]=sha_file(p)
    return out

def validate_inputs(report,gate,inputs,projection,*,raw_sha,gate_sha,input_sha,projection_sha,workspace,pkgs):
    a=gate["actual"]
    inv=gate["data_gate"]["inventory"]
    need(a["actual_clean_static_compiler_exit"] is True and a["stdout_sha256"]==raw_sha and a["input_sha256"]==input_sha,
         "not the actual independently reviewed baseline")
    need(gate["host_executed"] is False and gate["native_linked"] is False and
         inv["all_ready_calls_packed_sha_recomputed"] is True,"baseline proof scope")
    need(inputs["projection_manifest_sha256"]==projection_sha and
         inputs["workspace_sha256"]==projection["workspace_sha256"]==a["workspace_sha256"] and hex64(a["workspace_sha256"]),
         "workspace/projection mismatch")
    need(inputs["compiler_pin"]==projection["compiler_pin"]==report["compiler_sha"]==PIN,"compiler pin mismatch")
    need(inputs["entry"]==projection["entry"]==report["entry"],"entry mismatch")
    need(inputs["frozen_source_files"]==projection["frozen_source_files"] and
         inputs["frozen_cache_files"]==projection["frozen_cache_files"],"frozen input map mismatch")
    need(manifest(workspace,skip_git=True)==inputs["frozen_source_files"],"workspace drift")
    need(manifest(pkgs)==inputs["frozen_cache_files"],"locked package cache drift")
    link=report["link_products"]
    need(len(link)==inv["actual_link_inventory_rows"]==inv["distinct_actual_link_products"] and
         [row["row_index"] for row in link]==list(range(len(link))),"actual inventory shape")
    by_key={}
    for row in link:
        k=identity(row)
        need(k not in by_key,"duplicate actual DevKey")
        need(row["calls_status"]=="ready" and hex64(row["calls_sha256"]),"missing actual verified Calls")
        need(row["link_unit_kind"] in ("symbol","content") and hex64(row["unit_id"]) and hex64(row["link_unit_hash"]),"invalid actual Link identity")
        by_key[k]=row
    return by_key

def request_for_keys(report,inputs,by_key,keys,gate_sha,workspace,pkgs):
    need(0<len(keys)<=MAX_PRODUCTS and len(set(keys))==len(keys),"empty/oversize/duplicate exact request keys")
    files={}
    products=[]
    for k in keys:
        row=by_key.get(k)
        need(row is not None,"requested key absent from actual Link")
        path=row["source_file"]
        need(row["source_origin"]=="local" and valid_relative(path) and path.endswith(".blood"),"unlocated or mounted source")
        inner=virtual_inner(path)
        root,relative,mapping=(workspace,path,inputs["frozen_source_files"]) if inner is None else (pkgs,inner,inputs["frozen_cache_files"])
        actual=root/relative
        need(actual.resolve(strict=True)==actual and actual.is_file() and not actual.is_symlink() and relative in mapping,"source not in exact admitted receipt")
        size=actual.stat().st_size
        digest=sha_file(actual)
        need(size<=MAX_SOURCE_BYTES and digest==mapping[relative],"source bytes changed")
        files.setdefault(path,{"file":path,"sha256":digest,"bytes":size})
        products.append({"id_hi":k[0],"id_lo":k[1],"specialization":k[2],
            "unit_id":row["unit_id"],"file":path,"link_unit_kind":row["link_unit_kind"],"link_unit_hash":row["link_unit_hash"]})
    request={"schema":1,"entry":{"caller":report["entry"],"id_hi":report["entry_hi"],"id_lo":report["entry_lo"]},
             "target":report["target"],"baseline_link_receipt_sha256":gate_sha,"workspace_sha256":inputs["workspace_sha256"],
             "files":[files[k] for k in sorted(files)],"products":products}
    raw=encode(request)
    need(len(raw)<=MAX_REQUEST_BYTES,"request too large")
    return request

def encode(request):
    # Matches field order of the compiler's Json-derived wire. Do not pretty
    # print/reorder fields (the compiler rejects noncanonical re-encoding).
    return (json.dumps(request,ensure_ascii=False,separators=(",",":"))+"\n").encode()

def gate_transport(output,request,raw_sha,baseline):
    """Only transport/selection check, not a semantic proof validator."""
    need(output["selection_mode"]=="exact_products" and output["request"]==request and
         output["request_sha256"]==raw_sha,"request receipt identity")
    report=output["report"]
    need(report["entry"]==request["entry"]["caller"] and report["entry_hi"]==request["entry"]["id_hi"]
         and report["entry_lo"]==request["entry"]["id_lo"] and report["target"]==request["target"]
         and report["compiler_sha"]==PIN and report["source_files"]==request["files"],"report entry/source identity")
    old=baseline["link_products"]
    now=report["link_products"]
    need(len(now)==len(old),"Link rows omitted/added")
    keys={identity(p):p for p in request["products"]}
    need(len(keys)==len(request["products"]),"duplicate request")
    flags=[]
    for i,(before,after) in enumerate(zip(old,now)):
        need(before["row_index"]==after["row_index"]==i,"ordered Link identity changed")
        need({k:v for k,v in before.items() if k!="selected_source_def"}==
             {k:v for k,v in after.items() if k!="selected_source_def"},"actual Link row changed")
        requested=identity(after) in keys
        if requested:
            r=keys[identity(after)]
            need(after["selected_source_def"] is True and after["source_file"]==r["file"]
                 and after["unit_id"]==r["unit_id"] and after["link_unit_kind"]==r["link_unit_kind"]
                 and after["link_unit_hash"]==r["link_unit_hash"],"requested Link row mismatch")
        flags.append({"row_index":i,"requested_product":requested})
    need(output["requested_link_rows"]==flags and sum(f["requested_product"] for f in flags)==len(keys),"requested flag set mismatch")
    selected={(d["hi"],d["lo"]):d for d in report["selected_source_defs"]}
    need(len(selected)==len(report["selected_source_defs"]),"duplicate selected source DefId")
    need(all(row["selected_source_def"]==((row["id_hi"],row["id_lo"]) in selected) for row in now),"file membership changed meaning")
    observed={}
    for row in report["instances"]:
        k=identity(row)
        need(k in keys and k not in observed,"extra/duplicate product observation")
        expected=keys[k]
        need(all(row[f]==expected[f] for f in ("unit_id","file","link_unit_kind","link_unit_hash")),"observation identity mismatch")
        need((k[0],k[1]) in selected and selected[(k[0],k[1])]["file"]==expected["file"],"observation owner/source mismatch")
        observed[k]=row["status"]
    need(set(observed)==set(keys),"requested product omitted")
    storage=[{"file":f["file"],"storage":"locked_package" if virtual_inner(f["file"]) else "checkout"} for f in request["files"]]
    need(output["source_storage"]==storage,"source storage mismatch")
    return {"transport_only":True,"observations":len(observed),"statuses":list(observed.values()),
            "semantic_proof_validated":False,"host_executed":False,"native_linked":False}

def main():
    a=argparse.ArgumentParser(description=__doc__)
    for n in ("raw","gate","input","projection"):
        a.add_argument("--"+n,required=True,type=P)
        a.add_argument("--"+n+"-sha",required=True)
    a.add_argument("--workspace",required=True,type=P);a.add_argument("--pkgs",required=True,type=P)
    a.add_argument("--keys",required=True,type=P,help="JSON list of exact id_hi/id_lo/specialization selectors")
    a.add_argument("--keys-sha",required=True);a.add_argument("--out",required=True,type=P)
    x=a.parse_args()
    report=read_json(x.raw,x.raw_sha);gate=read_json(x.gate,x.gate_sha)
    inputs=read_json(x.input,x.input_sha);projection=read_json(x.projection,x.projection_sha)
    by_key=validate_inputs(report,gate,inputs,projection,raw_sha=x.raw_sha,gate_sha=x.gate_sha,
        input_sha=x.input_sha,projection_sha=x.projection_sha,workspace=x.workspace,pkgs=x.pkgs)
    rows=read_json(x.keys,x.keys_sha)
    need(isinstance(rows,list) and all(set(k)=={"id_hi","id_lo","specialization"} for k in rows),"noncanonical selector fields")
    request=request_for_keys(report,inputs,by_key,[identity(k) for k in rows],x.gate_sha,x.workspace,x.pkgs)
    raw=encode(request)
    with x.out.open("xb") as fd:fd.write(raw)
    print(json.dumps({"request_sha256":sha_bytes(raw),"products":len(request["products"]),"files":len(request["files"]),"compiler_launched":False}))
if __name__=="__main__":main()
