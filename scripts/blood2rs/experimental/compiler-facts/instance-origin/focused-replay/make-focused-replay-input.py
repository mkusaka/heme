#!/usr/bin/env python3
"""Prepare focused replay inputs from an independently accepted actual index.

Strict transport/index shape only. Never creates or substitutes an independent
semantic gate. No compiler invocation; caller pins actual run/source/tool and
independent Pack/parent/Link receipt before using the emitted replay witness.
"""
from __future__ import annotations
import argparse, collections, hashlib, json, pathlib, re
P=pathlib.Path
HEX=re.compile(r"[0-9a-f]*\Z")
H64=re.compile(r"[0-9a-f]{64}\Z")
def need(ok,msg):
    if not ok:raise ValueError(msg)
def sha(b):return hashlib.sha256(b).hexdigest()
def hash_ok(h):return isinstance(h,str) and H64.fullmatch(h) is not None
def unique_pairs(xs):
    d={}
    for k,v in xs:
        need(k not in d,"duplicate JSON field")
        d[k]=v
    return d
def decode_json(raw):return json.loads(raw,object_pairs_hook=unique_pairs)
def read(path,pin):
    need(path.is_absolute() and path.resolve(strict=True)==path and path.is_file() and not path.is_symlink(),"unsafe input")
    raw=path.read_bytes();need(hash_ok(pin) and sha(raw)==pin,"pinned input hash")
    return raw
def unpack_hex(v,digest,size,cap):
    need(type(size) is int and 0<=size<=cap and isinstance(v,str) and len(v)==2*size and HEX.fullmatch(v),"noncanonical/bounded raw hex")
    raw=bytes.fromhex(v);need(hash_ok(digest) and sha(raw)==digest,"raw SHA mismatch")
    return raw
def ident(r):return r["id_hi"],r["id_lo"],r["specialization"]
def canonical(obj):return (json.dumps(obj,ensure_ascii=False,separators=(",",":"))+"\n").encode()
def shape(raw):
    # The raw stream is from an actual compiler, but this routine alone does
    # not authenticate its origin or independently decode Pack semantics.
    need(raw.endswith(b"\n"),"incomplete JSONL")
    records=[decode_json(x) for x in raw.splitlines()]
    need(len(records)>=3 and records[0]["kind"]=="report" and records[1]["kind"]=="meta" and records[-1]["kind"]=="footer","missing committed index envelope")
    report=records[0]["report"];meta=records[1];footer=records[-1]
    nested=report["report"];links=nested["link_products"];flags=report["requested_link_rows"]
    need(meta["schema"]==1 and footer["index_complete"] is True and report["selection_mode"]=="exact_products","index schema")
    need(meta["request_sha256"]==report["request_sha256"] and meta["workspace_sha256"]==report["request"]["workspace_sha256"],"index source receipt")
    need(meta["target"]==nested["target"] and meta["entry"]==report["request"]["entry"],"index root/target")
    unpack_hex(meta["link_inputs_hex"],meta["link_inputs_sha256"],meta["link_inputs_bytes"],32*1024**2)
    need(len(links)==len(flags)==footer["products"],"missing link product")
    need([x["row_index"] for x in links]==list(range(len(links))),"link order")
    need([x["row_index"] for x in flags]==list(range(len(links))),"flag order")
    keys={ident(x):x["row_index"] for x in links};need(len(keys)==len(links),"duplicate Link product")
    n=len(links)
    product_rows=records[2:2+n];parent_rows=records[2+n:-1]
    need(len(product_rows)==n and len(parent_rows)==footer["parent_rows"],"index record count")
    parents={}
    expected=collections.defaultdict(list)
    for i,p in enumerate(product_rows):
        l=links[i]
        need(p["kind"]=="product" and p["row_index"]==i and type(p["captured"]) is bool and p["captured"]==flags[i]["requested_product"],"product/selection identity")
        need(isinstance(p["dev_row_hex"],str) and len(p["dev_row_hex"])%2==0 and HEX.fullmatch(p["dev_row_hex"]) and p["dev_row_hex"],"invalid raw DevRow")
        for key in ("checked_unit_sha256","base_checked_sha256","checked_suffix_sha256","body_sha256","calls_sha256","projection_sha256"):need(hash_ok(p[key]),"bad actual facet SHA")
        need(type(p["base_checked_bytes"]) is int and p["base_checked_bytes"]>0 and p["calls_sha256"]==l["calls_sha256"] and l["calls_status"]=="ready","actual checked/calls fields")
        at=p["parent_row_index"]
        if l["specialization"] is None:need(at is None,"plain key invented request")
        else:
            need(type(at) is int and 0<=at<n,"specialized key missing actual parent")
            edges=[c for c in links[at]["calls"] if ident(c)==ident(l)]
            need(len(edges)==1 and edges[0]["unit_id"]==l["unit_id"],"actual parent Calls witness mismatch")
            expected[at].append(i)
    total=0;last=-1
    for p in parent_rows:
        i=p["row_index"]
        need(p["kind"]=="parent" and type(i) is int and i>last and i in expected and i not in parents,"unexpected/duplicate parent")
        last=i;parents[i]=p
        need(p["dev_row_hex"]==product_rows[i]["dev_row_hex"] and p["calls_sha256"]==product_rows[i]["calls_sha256"],"actual parent projection/calls")
        unpack_hex(p["calls_hex"],p["calls_sha256"],p["calls_bytes"],16*1024**2)
        unpack_hex(p["parameters_hex"],p["parameters_sha256"],p["parameters_bytes"],16*1024**2)
        need(p["parameters_bytes"]>0,"missing raw Parameters")
        total+=p["calls_bytes"]+p["parameters_bytes"]
        children=p["children"]
        need([x["child_row_index"] for x in children]==expected[i],"missing/extra child witness")
        for c in children:
            need(isinstance(c["input_key_hex"],str) and HEX.fullmatch(c["input_key_hex"]) and len(c["input_key_hex"])%2==0 and c["input_key_hex"] and hash_ok(c["request_sha256"]) and type(c["request_bytes"]) is int and c["request_bytes"]>0,"raw request witness shape")
    need(set(expected)==set(parents),"missing parent records")
    need(sum(map(len,expected.values()))==footer["specialized"] and total==footer["parameter_bytes"]<=256*1024**2,"complete footer/byte counts")
    return report,meta,product_rows,parents,footer,keys

def trusted_gate(g,stream_sha,meta,footer):
    # This schema is deliberately required but not generated by this script.
    # A separate independent validator must decode/link the actual parent Pack,
    # actual UnitCalls and prior root/source/run/ELF and provide the exact pin.
    need(g["schema"]=="blood2rs-focused-index-proof-v1" and g["accepted"] is True,"no actual independent index gate")
    need(g["actual_compiler_exit"]==0 and g["guard"] is None and g["host_executed"] is False and g["native_linked"] is False,"actual static query scope")
    need(g["raw_stream_sha256"]==stream_sha and g["workspace_sha256"]==meta["workspace_sha256"],"independent receipt source/stream pin")
    for k in ("all_actual_link_rows_verified","all_calls_pack_sha_recomputed","all_parent_parameters_pack_verified","all_child_request_memos_verified","actual_full_link_inputs_bound","actual_source_and_tool_pins_verified"):
        need(g[k] is True,"independent proof missing: "+k)
    need(g["products"]==footer["products"] and g["specialized"]==footer["specialized"],"independent scope count")
    for k in ("reader_sha256","adapter_patch_sha256","source_manifest_sha256","run_receipt_sha256"):need(hash_ok(g[k]),"independent run/tool pin absent")
def make_input(raw,gate,gate_pin,request):
    report,meta,rows,parents,footer,keys=shape(raw)
    stream_sha=sha(raw)
    trusted_gate(gate,stream_sha,meta,footer)
    need(request["schema"]==1 and request["baseline_link_receipt_sha256"]==gate_pin and request["workspace_sha256"]==meta["workspace_sha256"] and request["entry"]==meta["entry"] and request["target"]==meta["target"],"request source/receipt/root")
    links=report["report"]["link_products"]
    want=request["products"];need(0<len(want)<=256 and len({ident(x) for x in want})==len(want),"exact selected key set")
    out=[];par={}
    for r in want:
        i=keys.get(ident(r));need(i is not None,"requested key not in actual full Link")
        link=links[i]
        need(link["source_origin"]=="local" and link["source_file"]==r["file"] and all(link[k]==r[k] for k in ("unit_id","link_unit_kind","link_unit_hash")),"requested source/actual linked identity")
        p=rows[i];out.append(p)
        if p["parent_row_index"] is not None:
            j=p["parent_row_index"];par[j]=parents[j]
    result={"schema":1,"index_receipt_sha256":gate_pin,"index_stream_sha256":stream_sha,
            "meta":meta,"products":out,"parents":[par[i] for i in sorted(par)]}
    wire=canonical(result);need(len(wire)<=96*1024**2,"replay wire budget")
    return wire

def main():
    a=argparse.ArgumentParser(description=__doc__)
    for n in ("index","gate","request"):
        a.add_argument("--"+n,type=P,required=True);a.add_argument("--"+n+"-sha",required=True)
    a.add_argument("--out",type=P,required=True)
    x=a.parse_args()
    raw=read(x.index,x.index_sha)
    g=decode_json(read(x.gate,x.gate_sha))
    req=decode_json(read(x.request,x.request_sha))
    wire=make_input(raw,g,x.gate_sha,req)
    with x.out.open("xb") as f:f.write(wire)
    print(json.dumps({"replay_input_sha256":sha(wire),"selected_products":len(req["products"]),"compiler_launched":False,"new_semantic_proof":False}))
if __name__=="__main__":main()
