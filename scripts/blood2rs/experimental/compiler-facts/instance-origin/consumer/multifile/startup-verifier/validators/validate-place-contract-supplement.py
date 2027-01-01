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
def graph(g,source,legacy=()):
    need(g["phase"] in {"typed","checked","template_checked","instance_checked"},"unknown graph phase")
    for k in ("local_count","temp_count","block_count","type_count","op_count","path_count","place_count","use_count"):need(word(g[k]),"count missing")
    for k,count in (("locals","local_count"),("paths","path_count"),("places","place_count"),("uses","use_count")):need(dense(g[k],g[count]),"non-dense "+k)
    for l in g["locals"]:
        need(idx(l["type_id"],g["type_count"]) and l["mode"] in {"view","mut","move"},"invalid local")
        need(l["role"] in {"user","loop_source","pattern_root"},"unknown local role")
        need(l["pattern_exit"] in {"whole","apart"} if l["role"]=="pattern_root" else l["pattern_exit"] is None,"invalid pattern exit")
        if l["pres_local"] is not None:need(word(l["pres_local"]),"presentation index")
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
            else:need(not p["steps"],"projected place missing parent")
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
