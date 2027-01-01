#!/usr/bin/env python3
"""Portable structural, digest and Pack identity gate; not a substitute for a fresh actual compiler run."""
import argparse,hashlib,json,re,struct
from pathlib import Path
import importlib.util
_p=Path(__file__).with_name('validate-place-contract-instance-detached.py')
_s=importlib.util.spec_from_file_location('place_validator',_p)
place_validator=importlib.util.module_from_spec(_s);_s.loader.exec_module(place_validator)

# Minimal standard BLAKE3 derive-key, checked against pinned compiler's published vectors.
_IV=(0x6A09E667,0xBB67AE85,0x3C6EF372,0xA54FF53A,0x510E527F,0x9B05688C,0x1F83D9AB,0x5BE0CD19)
_P=(2,6,3,10,7,0,4,13,1,11,12,5,9,14,15,8)
_MASK=0xffffffff
def _rr(v,n):return ((v>>n)|(v<<(32-n)))&_MASK
def _compress(cv,m,counter,length,flags):
    v=list(cv)+list(_IV[:4])+[counter&_MASK,counter>>32,length,flags]
    m=list(m)
    def g(a,b,c,d,x,y):
        v[a]=(v[a]+v[b]+x)&_MASK;v[d]=_rr(v[d]^v[a],16)
        v[c]=(v[c]+v[d])&_MASK;v[b]=_rr(v[b]^v[c],12)
        v[a]=(v[a]+v[b]+y)&_MASK;v[d]=_rr(v[d]^v[a],8)
        v[c]=(v[c]+v[d])&_MASK;v[b]=_rr(v[b]^v[c],7)
    for _ in range(7):
        g(0,4,8,12,m[0],m[1]);g(1,5,9,13,m[2],m[3]);g(2,6,10,14,m[4],m[5]);g(3,7,11,15,m[6],m[7])
        g(0,5,10,15,m[8],m[9]);g(1,6,11,12,m[10],m[11]);g(2,7,8,13,m[12],m[13]);g(3,4,9,14,m[14],m[15])
        m=[m[i] for i in _P]
    return tuple(v[i]^v[i+8] for i in range(8))+tuple(v[i+8]^cv[i] for i in range(8))
def _cv(o):return _compress(*o)[:8]
def _chunk(data,counter,key,flags):
    cv=key
    blocks=[data[i:i+64] for i in range(0,len(data),64)] or [b""]
    for i,block in enumerate(blocks):
        o=(cv,struct.unpack("<16I",block.ljust(64,b"\0")),counter,len(block),flags|(1 if i==0 else 0)|(2 if i==len(blocks)-1 else 0))
        if i<len(blocks)-1:cv=_cv(o)
    return o
def _parent(l,r,key,flags):return(key,tuple(l)+tuple(r),0,64,flags|4)
def blake3(data,key=_IV,flags=0):
    chunks=[data[i:i+1024] for i in range(0,len(data),1024)] or [b""]
    stack=[]
    for i,c in enumerate(chunks[:-1]):
        cv=_cv(_chunk(c,i,key,flags)); n=i+1
        while n&1==0:cv=_cv(_parent(stack.pop(),cv,key,flags));n>>=1
        stack.append(cv)
    o=_chunk(chunks[-1],len(chunks)-1,key,flags)
    while stack:o=_parent(stack.pop(),_cv(o),key,flags)
    cv,m,_,n,f=o
    return struct.pack("<16I",*_compress(cv,m,0,n,f|8))[:32]
def derive(ctx,data):
    return blake3(data,struct.unpack("<8I",blake3(ctx.encode(),flags=32)),64)
def need(ok,msg):
    if not ok:raise ValueError(msg)
def uint(x,n=2**64):return type(x) is int and 0<=x<n
def vi(n):
    need(uint(n),"not an unsigned wire word")
    out=bytearray()
    while n>=128:out.append((n&127)|128);n>>=7
    out.append(n);return bytes(out)
def parse_vi(raw):
    val=0
    for i,b in enumerate(raw[:10]):
        val|=(b&127)<<(7*i)
        if not b&128:
            need(uint(val) and vi(val)==raw[:i+1],"noncanonical varint")
            return (val,i+1)
    raise ValueError("bad varint")
def vec(items,fn):return vi(len(items))+b"".join(fn(x) for x in items)
def rawhex(s):
    need(isinstance(s,str) and len(s)%2==0 and re.fullmatch("[0-9a-f]*",s),"noncanonical hex")
    return bytes.fromhex(s)
def h(s):
    b=rawhex(s);need(len(b)==32,"bad hash size");return b
def hash_pack(s):return b"".join(vi(x) for x in struct.unpack("<4Q",h(s)))
def subject(x):
    k=x["kind"];actual=h(x["hash"])
    if k=="definition":
        need(uint(x["hi"]) and uint(x["lo"]) and x["parent"] is None and x["ordinal"] is None,"bad definition subject")
        p=b"\0"+vi(x["hi"])+vi(x["lo"])
        need(derive("b2.subject.v1",p)==actual,"definition lineage hash mismatch")
    elif k=="lifted":
        need(x["hi"] is None and x["lo"] is None and uint(x["ordinal"],2**32),"bad lifted subject")
        parent=h(x["parent"]);purpose=b"literal-callback"
        need(derive("blood.derived.v1",parent+struct.pack("<Q",len(purpose))+purpose+struct.pack("<I",x["ordinal"]))==actual,"bad lifted hash")
        p=b"\1"+hash_pack(x["parent"])+vi(x["ordinal"])
    elif k=="instance":
        need(x["hi"] is None and x["lo"] is None and x["parent"] is None and x["ordinal"] is None,"bad synthetic subject")
        p=b"\2"+hash_pack(x["hash"])
    else:raise ValueError("unknown subject")
    return p
def digest_bytes(x,key):
    b=rawhex(x[key+"_hex"])
    need(h(x[key+"_sha256"])==hashlib.sha256(b).digest(),"packed SHA mismatch: "+key)
    return b
def key(k):
    prefix=subject(k["def"])
    need(k["op"] is None,"ordinary function specialization required")
    prefix+=b"\0"
    types=rawhex(k["types_hex"])
    count,_=parse_vi(types)
    need(count==k["type_count"] and count<=32,"typed pool count or canonical bound")
    defs=k["defs"];impls=k["impls"];bound=k["bounds"];args=k["args"]
    need(len(defs)<=32 and len(impls)<=32,"canonical key row limit")
    prefix+=types+vec(defs,lambda x:subject(x["subject"]))
    for row in defs:h(row["sig_hash"]);need(type(row["verified_contract"]) is bool,"contract marker")
    need(all(uint(x,count) for x in args),"bad type argument")
    for row in impls:
        need(uint(row["def"],len(defs)) and all(uint(x,count) for x in row["args"]) and all(uint(x,len(impls)) for x in row["inner"]),"bad provider wiring")
    for bs in bound:need(all(uint(i,len(impls)) for i in bs),"bad bound provider index")
    # Recursively prove every impl reached by the canonical bound table.
    visited=set();active=set()
    def walk(i):
        need(i not in active,"cyclic provider key")
        if i in visited:return
        active.add(i);d=defs[impls[i]["def"]]
        need(d["verified_contract"] and d["subject"]["kind"]=="definition" and bool(d["subject"]["name"]) and d["kind"] in {"layer","impl","service","trait"},"provider missing actual lineage/signature")
        for child in impls[i]["inner"]:walk(child)
        active.remove(i);visited.add(i)
    for bs in bound:
        for i in bs:walk(i)
    need(len(visited)==len(impls),"unreachable provider row")
    suffix=vec(args,vi)+vec(impls,lambda r:vi(r["def"])+vec(r["args"],vi)+vec(r["inner"],vi))+vec(bound,lambda r:vec(r,vi))
    packed=prefix+vec(defs,lambda x:hash_pack(x["sig_hash"]))+suffix
    canonical=prefix+suffix
    need(digest_bytes(k,"packed")==packed,"canonical key is not exact full Pack")
    need(digest_bytes(k,"key_bytes")==canonical,"key_bytes not exact Pack without sigs")
    plain=not args and not bound and not defs and not impls and count==0
    need(k["is_plain"] is plain,"plain marker mismatch")
    id_=h(k["def"]["hash"]) if plain else derive("b2.inst.lineage.v1",canonical)
    need(id_==h(k["canonical_id"]),"actual canonical instance id mismatch")
    return packed
def point(x,ops,blocks):
    need(isinstance(x,str) and re.fullmatch("(before|after|entry|term):[0-9]+",x),"invalid ownership point")
    k,i=x.split(":");need(int(i)<(ops if k in {"before","after"} else blocks),"ownership point outside graph")
def verify(report,root,compiler_source):
    source_evidence=place_validator.verify_source_evidence(compiler_source)
    detached_instances=detached_paths=detached_places=detached_drop_refs=packed_projected_instances=0
    need(report.get("schema")==1 and report.get("proof_scope")=="closed_instance_query" and report.get("compiler_sha")=="c3b7430d145ebedb7248e0b92a86780d14c8c211","not closed instance report")
    need(bool(report["target"]) and bool(report["entry"]) and uint(report["entry_hi"]) and uint(report["entry_lo"]),"missing root identity")
    sources={}
    for s in report["source_files"]:
        f=s["file"]
        need(f not in sources and f.endswith(".blood") and not f.startswith("/") and all(p not in {"",".",".."} for p in f.split("/")) and "\\" not in f,"invalid source file")
        p=root/f;need(p.is_file() and not p.is_symlink() and p.resolve().is_relative_to(root.resolve()),"source missing or symlink")
        b=p.read_bytes();need(len(b)==s["bytes"] and hashlib.sha256(b).hexdigest()==s["sha256"],"source mismatch")
        sources[f]=b
    need(sources,"empty source selection")
    decls={}
    for d in report["selected_source_defs"]:
        k=(d["hi"],d["lo"])
        need(all(uint(i) for i in k) and k not in decls and d["file"] in sources and bool(d["caller"]),"selected source identity")
        decls[k]=d
    seen=set();closed=0
    for r in report["instances"]:
        src_id=(r["id_hi"],r["id_lo"])
        d=decls.get(src_id)
        need(d and r["file"]==d["file"] and r["caller"]==d["caller"],"selected source ownership mismatch")
        rid=h(r["unit_id"]);sp=None if r["specialization"] is None else h(r["specialization"])
        need(r["link_unit_kind"] in {"symbol","content"},"unknown link unit identity");h(r["link_unit_hash"])
        unique=(src_id,sp)
        need(unique not in seen,"duplicate product key")
        seen.add(unique)
        if r["status"]=="unavailable":
            need(r["proof"] is None,"unavailable was promoted")
            if r["checked_unit_sha256"] is not None:h(r["checked_unit_sha256"])
            continue
        need(r["status"]=="checked_instance" and r["proof"] is not None,"invalid status");h(r["checked_unit_sha256"])
        p=r["proof"];h(p["source_def_hash"])
        need((p["source_hi"],p["source_lo"])==src_id and p["facts_complete"] is True,"not same complete source proof")
        for k in ("request_key","origin_key"):
            s=p[k]["def"];need(s["kind"]=="definition" and (s["hi"],s["lo"])==src_id,"instance key source ownership mismatch")
        req=key(p["request_key"]);origin=key(p["origin_key"])
        need(h(p["request_key"]["canonical_id"])==rid,"request key unit ID mismatch")
        if sp is None:need(p["request_key"]["is_plain"] is True,"plain product with nonplain request")
        else:need(derive("b2.query.instance.v6",req+b"\0")==sp and req==origin,"specialization memo or origin mismatch")
        need(not p["origin_key"]["is_plain"],"not specialized")
        cfg_bytes=digest_bytes(p,"cfg");facts_bytes=digest_bytes(p,"facts")
        src=sources[r["file"]]
        a,b=p["source_start"],p["source_end"];need(uint(a) and uint(b) and a<b<=len(src),"invalid source declaration span");src[a:b].decode()
        env=p["env_rows"]
        need([e["index"] for e in env]==list(range(len(env))),"environment row coordinates")
        for e in env:
            subject(e["subject"]);h(e["def_hash"]);h(e["sig_hash"])
            need(all(x is None or uint(x,len(env)) for x in e["edges"]),"environment edge outside table")
        env_pairs={(e["subject"]["hash"],e["sig_hash"]) for e in env}
        for k in ("request_key","origin_key"):
            for d in p[k]["defs"]:
                need((d["subject"]["hash"],d["sig_hash"]) in env_pairs,"closed key definition not in same proven environment")
        need(all(uint(x,len(env)) or x==2**32-1 for x in p["slots"]),"slot not in graph environment")
        for n in ("op_count","block_count","use_count","temp_count","place_count","type_count","release_count"):
            need(uint(p[n]),"invalid graph count")
        need(p["use_count"]==p["release_count"],"release table not complete")
        g=p["place_graph"]
        need((g["caller"],g["file"],g["body"],g["phase"])==(r["caller"],r["file"],r["caller"]+"#instance:"+r["unit_id"],"instance_checked"),"instance place graph scope mismatch")
        need(all(g[k]==p[k] for k in ("op_count","use_count","temp_count","place_count","type_count","block_count")),"instance place graph count mismatch")
        place_validator.graph(g,src,ownership=p["ownership"],operations=p["operations"],cfg_bytes=cfg_bytes,facts_bytes=facts_bytes,source_evidence=source_evidence)
        packed_projected_instances+=int(any(z["steps"] for t in ("paths","places") for z in g[t]))
        detached_path_ids={z["id"] for z in g["paths"] if z["up"] is None and z["steps"]}
        detached_place_ids={z["id"] for z in g["places"] if z["up"] is None and z["steps"]}
        if detached_place_ids:
            detached_instances+=1
            detached_paths+=len(detached_path_ids)
            detached_places+=len(detached_place_ids)
            detached_drop_refs+=sum(z["place"] in detached_place_ids for z in p["ownership"]["drops"])
        need([x["op"] for x in p["operations"]]==list(range(p["op_count"])),"graph op coordinates not dense")
        for o in p["operations"]:
            x,y=o["start"],o["end"];need((x is None)==(y is None),"partial span")
            if x is not None:need(uint(o["expr_id"],2**32) and uint(x) and uint(y) and a<=x<y<=b,"invalid graph source anchor");src[x:y].decode()
            if o["callee_slot"] is not None:
                i=o["callee_slot"];need(uint(i,len(p["slots"])) and p["slots"][i]!=2**32-1,"call slot without same-graph lineage")
            if o["result_temp"] is not None:need(uint(o["result_temp"],p["temp_count"]),"result not same graph")
            if o["result_ty_id"] is not None:need(uint(o["result_ty_id"],p["type_count"]),"result type outside graph")
            for arg in o["args"]:
                if arg["ty_id"] is not None:need(uint(arg["ty_id"],p["type_count"]),"arg type outside graph")
                if arg["use_id"] is not None:
                    need(uint(arg["use_id"],p["use_count"]) and arg["temp"] is None and uint(arg["place"],p["place_count"]) and arg["release"] in {"read","copy","take","drop_after"},"invalid actual release")
                else:need(uint(arg["temp"],p["temp_count"]) and arg["release"] is None,"invalid temp argument")
        need(p["ownership"]["caller"]==r["caller"],"ownership source mismatch")
        for l in p["ownership"]["loans"]:
            need(l["kind"] in {"mut","view"} and (l["holder"] is None or uint(l["holder"],p["place_count"])) and all(uint(x,p["place_count"]) for x in l["lenders"]),"loan place outside graph")
            point(l["starts"],p["op_count"],p["block_count"])
            for e in l["ends"]:point(e,p["op_count"],p["block_count"])
        for dr in p["ownership"]["drops"]:
            need(uint(dr["place"],p["place_count"]),"drop outside graph");point(dr["at"],p["op_count"],p["block_count"])
        for c in p["calls"]:
            h(c["unit_id"]);need(uint(c["id_hi"]) and uint(c["id_lo"]) and uint(c["target_mask"],256),"bad linked call edge")
            if c["specialization"] is not None:h(c["specialization"])
        closed+=1
    need(closed>0,"no complete concrete instance proof")
    return {"checked_instances":closed,"unavailable_instances":len(seen)-closed,"captured_source_defs":len(decls),
            "packed_projected_instances":packed_projected_instances,
            "detached_materialized_suffix_instances":detached_instances,"detached_path_rows":detached_paths,
            "detached_place_rows":detached_places,"actual_detached_drop_refs":detached_drop_refs,
            "detached_rows_parent_provenance":False,"detached_rows_invented_parent_ids":False,
            "materializer_and_pack_source_evidence":source_evidence}
if __name__=="__main__":
    ap=argparse.ArgumentParser();ap.add_argument("report",type=Path);ap.add_argument("root",type=Path)
    ap.add_argument("compiler_source",type=Path)
    a=ap.parse_args();print(json.dumps(verify(json.loads(a.report.read_bytes()),a.root,a.compiler_source),sort_keys=True))
