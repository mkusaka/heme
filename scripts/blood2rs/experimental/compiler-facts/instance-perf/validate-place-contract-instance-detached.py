#!/usr/bin/env python3
"""Independent graph-coordinates and header metadata shape validation. No inference."""
import argparse,hashlib,json,re
from pathlib import Path
def need(ok,msg):
    if not ok:raise ValueError(msg)
def idx(x,n):return type(x) is int and 0<=x<n
def word(x):return type(x) is int and x>=0
def dense(rows,n):return isinstance(rows,list) and [x["id"] for x in rows]==list(range(n))
def steps(s,erased=False,temps=0):
    need(isinstance(s,list),"steps absent")
    for x in s:
        need(set(x)=={"kind","index","variant","index_temp"},"projection step keys")
        k=x["kind"];need(k in {"field","variant_field","element","deref","union_field"},"unknown step")
        need(word(x["index"]) if k in {"field","variant_field","union_field"} else x["index"] is None,"wrong field index")
        need(word(x["variant"]) if k=="variant_field" else x["variant"] is None,"wrong variant id")
        need(idx(x["index_temp"],temps) if k=="element" and not erased else x["index_temp"] is None,"wrong index temp")
def erase(s):
    return [{**x,"index_temp":None} for x in s]

# Additional independent evidence for a narrow, actual instance_checked shape.
# Do not authorize detached rows for ordinary typed/checked templates.
SOURCE_EVIDENCE = {
 "compiler/own/plan.blood":"f74b65d09ad5c55ef6d883b3904610d89a64412a7d49d9acc0817d5f35aa5d1f",
 "compiler/own/types/materialize.blood":"241f5b5309f7d5de1c5ec1eed736396781dae6ac112bd70c8f83a75255e2e85c",
 "compiler/own/sig/scc.blood":"fccbecc6b4624b032f121b90f0216078d9c436a5f83fadfc12518424cd3da5fe",
 "compiler/query/stage_inst.blood":"041bd186f2bf4e891c890ea69bffa0d3c051a9343ab3309cd34ef4a23e3a35da",
 "compiler/drive/instance_report.blood":"5979dcc6c15caae43df509e8ae0e1df19b9412379e9d8eb20162e3b62ef22204",
 "compiler/drive/place_projection.blood":"7bdf062b00bfa26461cb96eb5a7c2529b826511e7dec90088766722ce1d9eae9",
 "compiler/cfg/cfg.blood":"4079e31178f204b01e81a02a45aee343aa1be7ab45f07118da8c62a788df00f9",
 "compiler/ir/id.blood":"74ff861216b7b3d8193786890d80c9d083bc90bdd873d510745603c819ec8673",
 "compiler/ir/facts.blood":"3c6fa97ea01313d438167807f5aafc159b1ff3520b5ec9da4f62eba91da5e8c3",
 "compiler/ir/cfg_ids.blood":"3683b5ad7127e0eb65296d2a9f2488f72fa18063aed9a47e9ab2b2f12fb31936",
 "std/bind/scalars.blood":"8ef3055a0c725ab965a400ea6450677348fb68d45bf9202460f2dc5e94a2ffed",
 "std/bind/pack.blood":"c07f5ba989476e735c5c59d2e25c66d3ede8582d6835c39f65b682f0a4fc0cbf",
 "std/bind/pack_derive.blood":"421782147af564262db70a106c94515877a9a90ecf99f33dfe6642e9590f37ab",
 "compiler/drive/facts_report.blood":"f863eae696488da00d3f71826dd7e69b0bb0db7fca252cc42536a97e0254bb93",
}

def verify_source_evidence(root):
    need(root.is_absolute() and root.resolve(strict=True)==root,"compiler source root must be absolute canonical")
    for f,h in SOURCE_EVIDENCE.items():
        p=root/f
        need(p.is_file() and not p.is_symlink() and p.resolve(strict=True)==p
             and hashlib.sha256(p.read_bytes()).hexdigest()==h,"materializer or Pack source evidence drift: "+f)
    return dict(SOURCE_EVIDENCE)

def wire_u(n):
    need(type(n) is int and 0<=n<2**64,"invalid wire unsigned word")
    out=bytearray()
    while n>=128:out.append((n&127)|128);n>>=7
    out.append(n)
    return bytes(out)

def wire_read_u(data,at,limit=2**64):
    n=0
    for i,b in enumerate(data[at:at+10]):
        n|=(b&127)<<(7*i)
        if not b&128:
            need(n<limit and wire_u(n)==data[at:at+i+1],"bad packed unsigned word")
            return n,at+i+1
    raise ValueError("truncated packed unsigned word")

def wire_vec(xs,fn):return wire_u(len(xs))+b"".join(fn(x) for x in xs)
def wire_opt(n):return b"\0" if n is None else b"\1"+wire_u(n)
def wire_root(p):return wire_u({"local":0,"temp":1,"arena":2}[p["root_kind"]])+wire_u(p["root_id"])

def wire_step(x,erased):
    k=x["kind"]
    b=wire_u({"field":0,"variant_field":1,"element":2,"deref":3,"union_field":4}[k])
    if k=="variant_field":b+=wire_u(x["variant"])
    if k in {"field","variant_field","union_field"}:b+=wire_u(x["index"])
    if k=="element" and not erased:b+=wire_u(x["index_temp"])
    return b

def wire_place(p):
    return wire_root(p)+wire_vec(p["steps"],lambda s:wire_step(s,False))+wire_u(p["type_id"])+wire_u(p["path_id"])+wire_opt(p["up"])
def wire_path(p):
    return wire_root(p)+wire_vec(p["steps"],lambda s:wire_step(s,True))+wire_opt(p["up"])
def wire_use(u):
    return wire_u(u["place"])+wire_u({"view":0,"mut":1,"move":2,"value":3,"copy":4}[u["how"]])+wire_u(u["acquire_op"])

def bind_cfg_projection(g,cfg_bytes):
    # Pinned Cfg lists consecutive `places`, `paths`, `uses` Columns.
    # Column packs its vec, derive pack fields/enum payloads in source order.
    # Bind the whole canonical adjacent table span uniquely, not guessed individual
    # row fragments. This is a byte-span binding, not a full CFG decoder.
    blob=wire_vec(g["places"],wire_place)+wire_vec(g["paths"],wire_path)+wire_vec(g["uses"],wire_use)
    offset=cfg_bytes.find(blob)
    need(offset>=0 and cfg_bytes.find(blob,offset+1)<0,"projected Place/Path/UseSite tables not unique exact packed CFG span")
    return offset

def wire_point(x,ops,blocks):
    need(isinstance(x,str) and re.fullmatch("(before|after|entry|term):[0-9]+",x),"invalid detached ownership point")
    k,s=x.split(":");i=int(s)
    need(str(i)==s and idx(i,ops if k in {"before","after"} else blocks),"detached ownership point outside graph")
    return wire_u({"entry":0,"before":1,"after":2,"term":3}[k])+wire_u(i)

def bind_facts_projection(g,ownership,facts_bytes):
    # Facts = sig, release Column, loans Column, drops vec, ... .
    # FactLoan omits compiler's raw optional `parent`; read that encoded tag
    # and canonical u32 if present, don't invent or give it semantic credit.
    point=lambda x:wire_point(x,g["op_count"],g["block_count"])
    release=wire_vec(g["uses"],lambda u:wire_u({"read":0,"copy":1,"take":2,"drop_after":3}[u["release"]]))
    loans=ownership["loans"]
    head=release+wire_u(len(loans))
    tail=wire_vec(ownership["drops"],lambda d:wire_u(d["place"])+point(d["at"]))
    hits=[]
    at=facts_bytes.find(head)
    while at>=0:
        pos=at+len(head)
        try:
            for loan in loans:
                prefix=wire_opt(loan["holder"])+wire_vec(loan["lenders"],wire_u)+wire_u({"view":0,"mut":1}[loan["kind"]])+point(loan["starts"])+wire_vec(loan["ends"],point)
                need(facts_bytes[pos:pos+len(prefix)]==prefix,"loan packed prefix mismatch")
                pos+=len(prefix)
                tag=facts_bytes[pos];pos+=1
                need(tag in (0,1),"bad actual packed loan parent option")
                if tag: _,pos=wire_read_u(facts_bytes,pos,2**32)
            need(facts_bytes[pos:pos+len(tail)]==tail,"drop packed vector mismatch")
            hits.append(at)
        except (ValueError,IndexError):pass
        if len(hits)>1:break
        at=facts_bytes.find(head,at+1)
    need(len(hits)==1,"projected release/loan/drop tables not unique exact packed Facts span")
    return hits[0]

def detached_materialized_suffix(g,ownership,operations,cfg_bytes,facts_bytes,source_evidence):
    found={t:[x for x in g[t] if x["up"] is None and x["steps"]] for t in ("paths","places")}
    if not found["paths"] and not found["places"]:
        return {"paths":set(),"places":set()}
    need(g["phase"]=="instance_checked" and g["facts_complete"] is True,
         "detached suffix only allowed in complete instance_checked graph")
    need(source_evidence==SOURCE_EVIDENCE and ownership is not None and operations is not None
         and isinstance(cfg_bytes,bytes) and isinstance(facts_bytes,bytes),
         "pinned materializer and exact packed instance provenance required")
    n=len(found["paths"])
    need(n>0 and len(found["places"])==n,"unpaired detached suffix")
    starts={t:len(g[t])-n for t in ("paths","places")}
    ids={t:set(range(starts[t],len(g[t]))) for t in ("paths","places")}
    for t in ("paths","places"):
        need([x["id"] for x in found[t]]==list(range(starts[t],len(g[t]))),
             "detached rows not dense trailing suffix")
        for x in found[t]:
            # Deliberately narrow: actual observed paired local field-only extension.
            # Official plan also permits variant/union/deref; don't assume those
            # or enum path reuse here. More evidence would need a separate gate.
            need(x["root_kind"]=="local" and idx(x["root_id"],g["local_count"])
                 and all(s["kind"]=="field" for s in x["steps"]),
                 "unsupported detached root/projection")
            steps(x["steps"],t=="paths",g["temp_count"])
            prefix=[z["id"] for z in g[t] if
                (z["root_kind"],z["root_id"],z["steps"])==
                (x["root_kind"],x["root_id"],x["steps"][:-1])]
            equal=[z["id"] for z in g[t] if
                (z["root_kind"],z["root_id"],z["steps"])==
                (x["root_kind"],x["root_id"],x["steps"])]
            # Existing prefix is only a structural consistency witness.
            # It is not the serialized parent and must not be synthesized as up.
            need(len(prefix)==1 and prefix[0]<starts[t] and equal==[x["id"]],
                 "ambiguous/absent preexisting immediate prefix or duplicate detached projection")
        need(all(z["up"] not in ids[t] for z in g[t]),"detached projection used as actual parent")
    for path,place in zip(found["paths"],found["places"]):
        need(place["path_id"]==path["id"] and
             (place["root_kind"],place["root_id"],erase(place["steps"]))==
             (path["root_kind"],path["root_id"],path["steps"]),
             "detached Path/Place paired identity mismatch")
        need(idx(place["type_id"],g["type_count"]),"detached packed type coordinate outside graph")
        need(place["ty"] is None or isinstance(place["ty"],str),"invalid detached type display")
    need(all(z["path_id"] not in ids["paths"] for z in g["places"][:starts["places"]]),
         "syntactic place points to detached path")
    need(all(u["place"] not in ids["places"] for u in g["uses"]),
         "detached place used by actual source use")
    need(all(t["target_place"] not in ids["places"] for t in g["transfers"]),
         "detached place used by actual transfer")
    need(all(a.get("place") not in ids["places"] for o in operations for a in o["args"]),
         "detached place used by actual call argument")
    need(all(l["holder"] not in ids["places"] and all(z not in ids["places"] for z in l["lenders"])
             for l in ownership["loans"]),"detached place used by actual loan")
    # A materialized leaf may be unused or named by actual OwnerDrop facts.
    # Both the exact packed coordinates and original point bounds must hold.
    for d in ownership["drops"]:
        need(idx(d["place"],g["place_count"]),"drop outside graph")
        wire_point(d["at"],g["op_count"],g["block_count"])
    return ids



def graph(g,source,legacy=(),*,ownership=None,operations=None,cfg_bytes=None,facts_bytes=None,source_evidence=None):
    need(g["phase"] in {"typed","checked","template_checked","instance_checked"},"unknown graph phase")
    for k in ("local_count","temp_count","block_count","type_count","op_count","path_count","place_count","use_count"):need(word(g[k]),"count missing")
    for k,count in (("locals","local_count"),("paths","path_count"),("places","place_count"),("uses","use_count")):need(dense(g[k],g[count]),"non-dense "+k)
    for l in g["locals"]:
        need(idx(l["type_id"],g["type_count"]) and l["mode"] in {"view","mut","move"},"invalid local")
        need(l["role"] in {"user","loop_source","pattern_root"},"unknown local role")
        need(l["pattern_exit"] in {"whole","apart"} if l["role"]=="pattern_root" else l["pattern_exit"] is None,"invalid pattern exit")
        if l["pres_local"] is not None:need(word(l["pres_local"]),"presentation index")
    detached=detached_materialized_suffix(g,ownership,operations,cfg_bytes,facts_bytes,source_evidence)
    for table,is_path in (("paths",True),("places",False)):
        rows=g[table]
        for p in rows:
            kinds={"local":g["local_count"],"temp":g["temp_count"],"arena":g["block_count"]}
            need(p["root_kind"] in kinds and idx(p["root_id"],kinds[p["root_kind"]]),"root outside graph")
            steps(p["steps"],is_path,g["temp_count"])
            up=p["up"]
            if up is not None:
                need(idx(up,len(rows)) and up!=p["id"],"unknown parent")
                parent=rows[up]
                need((parent["root_kind"],parent["root_id"])==(p["root_kind"],p["root_id"]) and parent["steps"]==p["steps"][:-1],"inconsistent projection parent")
            else:need(not p["steps"] or p["id"] in detached[table],"projected place missing parent")
            if not is_path:
                need(idx(p["type_id"],g["type_count"]) and idx(p["path_id"],g["path_count"]),"invalid place type/path")
                q=g["paths"][p["path_id"]]
                need((q["root_kind"],q["root_id"],q["steps"])==(p["root_kind"],p["root_id"],erase(p["steps"])),"place erasure mismatch")
    complete=g["facts_complete"]
    need(complete is None or type(complete) is bool,"bad proof flag")
    need(complete is None if g["phase"]=="typed" else complete is True,"wrong proof scope")
    for u in g["uses"]:
        need(idx(u["place"],g["place_count"]) and u["how"] in {"view","mut","move","value","copy"} and idx(u["acquire_op"],g["op_count"]) and idx(u["consumer_op"],g["op_count"]),"bad use identity")
        need(u["release"] in {"read","copy","take","drop_after"} if complete else u["release"] is None,"invented/missing ownership release")
    transfers={}
    for t in g["transfers"]:
        o=t["op"];need(idx(o,g["op_count"]) and o not in transfers,"duplicate transfer")
        transfers[o]=t
        a,b=t["start"],t["end"];need((a is None)==(b is None),"partial span")
        if a is not None:need(word(t["expr_id"]) and idx(a,len(source)) and word(b) and a<b<=len(source),"transfer span outside source");source[a:b].decode()
        expected={"read":("use_id","result_temp"),"fill":("target_place","source_temp"),"bind":("use_id","target_local")}
        need(t["kind"] in expected,"unknown transfer")
        for key,n in (("use_id",g["use_count"]),("result_temp",g["temp_count"]),("target_place",g["place_count"]),("source_temp",g["temp_count"]),("target_local",g["local_count"])):
            need(idx(t[key],n) if key in expected[t["kind"]] else t[key] is None,"invalid transfer coordinates")
    # Existing semantic op rows are a separate view of the same graph. A
    # generated transfer can lack a source anchor/old row; never invent one.
    for r in legacy:
        if r["kind"] not in {"read","fill","bind"} or r["op"] is None:continue
        t=transfers.get(r["op"]);need(t and t["kind"]==r["kind"],"legacy transfer does not match same CFG")
        need((t["start"],t["end"],t["expr_id"])==(r["start"],r["end"],r["expr_id"]),"source anchor conflicts")
        if t["kind"]=="read":need(t["result_temp"]==r["result_temp"] and t["use_id"]==r["args"][0]["use_id"],"read mismatch")
        elif t["kind"]=="fill":need(t["target_place"]==r["target_place"] and t["source_temp"]==r["args"][0]["temp"],"fill mismatch")
        else:need(t["target_local"]==r["target_local"] and t["use_id"]==r["args"][0]["use_id"],"bind mismatch")
    # Bind every projected complete instance graph, not only ones whose displayed
    # up is null. Otherwise replacing *all* detached null parents with plausible
    # invented IDs could evade the detached-candidate check entirely.
    if g["phase"]=="instance_checked" and any(z["steps"] for t in ("paths","places") for z in g[t]):
        need(source_evidence==SOURCE_EVIDENCE and ownership is not None and operations is not None
             and isinstance(cfg_bytes,bytes) and isinstance(facts_bytes,bytes),
             "pinned packed projected-instance provenance required")
        bind_cfg_projection(g,cfg_bytes)
        bind_facts_projection(g,ownership,facts_bytes)
    return len(transfers)
def header(c):
    need(word(c["type_count"]) and c["generic_count"]==len(c["generics"]),"type/generic count")
    raw=bytes.fromhex(c["types_hex"]);need(hashlib.sha256(raw).hexdigest()==c["types_sha256"],"type pool digest")
    # Types is a packed vector; canonical varint element count prefix.
    result=0;end=None
    for i,b in enumerate(raw[:10]):
        result|=(b&127)<<(i*7)
        if not b&128:
            need(i==0 or b!=0,"noncanonical type count")
            end=i+1;break
    need(end is not None and result==c["type_count"],"type count mismatch")
    def ty(t):need(t is not None and idx(t["id"],c["type_count"]),"type outside owner pool")
    def dflt(xs,params):
        need(isinstance(xs,list) and (not xs or len(xs)==len(params)),"parameter default arity")
        need(all(x is None or idx(x,len(c["values"])) for x in xs),"default outside same Sig.values")
    for l in c["params"]:ty(l["ty"])
    if c["result"] is not None:ty(c["result"])
    if c["layer_self_ty"] is not None:ty(c["layer_self_ty"])
    for g in c["generics"]:
        if g["default_ty"] is not None:ty(g["default_ty"])
        for b in g["bounds"]:
            for x in b["args"]:ty(x)
    dflt(c["function_defaults"],c["params"])
    for op in c["ops"]:
        need(type(op["private_op"]) is bool,"missing op visibility")
        if op["variadic_from"] is not None:need(word(op["variadic_from"]) and op["variadic_from"]<=len(op["params"]),"bad variadic index")
        for p in op["params"]:ty(p["ty"])
        ty(op["result"]);dflt(op["defaults"],op["params"])
    need(all(idx(x,len(c["ops"])) for x in c["default_ops"]),"default op outside service/trait table")
    for f in c["fields"]+[f for v in c["variants"] for f in v["fields"]]:ty(f["ty"])
    for f in c["state"]:ty(f["ty"])
    for v in c["values"]:
        if v.get("ty") is not None:ty(v["ty"])
def validate(report,source):
    need(isinstance(report.get("place_graphs"),list),"actual place graphs missing")
    need(isinstance(report.get("contracts"),list),"actual contract rows missing")
    for c in report["contracts"]:header(c)
    seen=set();count=0
    for g in report["place_graphs"]:
        key=(g["file"],g["caller"],g["body"],g["phase"])
        need(key[0]==report["source_file"] and key not in seen and key[3] in {"typed","checked"},"wrong graph identity")
        seen.add(key);legacy=[r for r in report["expressions"] if (r["file"],r["caller"],r["body"],r["phase"])==key]
        count+=graph(g,source,legacy)
    for p in report["open_template_proofs"]:
        gs=p.get("place_graphs");need(isinstance(gs,list),"missing open template place graph")
        for g in gs:
            need((g["file"],g["caller"],g["body"],g["phase"])==(p["file"],p["caller"],p["body"],"template_checked"),"mixed open proof graph")
            count+=graph(g,source,p["expressions"])
    return {"place_graphs":len(seen),"transfers":count}
if __name__=="__main__":
    a=argparse.ArgumentParser();a.add_argument("report",type=Path);a.add_argument("source",type=Path)
    x=a.parse_args();print(json.dumps(validate(json.loads(x.report.read_bytes()),x.source.read_bytes())))
