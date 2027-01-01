#!/usr/bin/env python3
"""Source-only proposed additive effects sidecar validation. Not an extractor."""
from __future__ import annotations
import argparse,json
from pathlib import Path

NEW_TABLES={"fallible_terms","closure_graphs","closure_makes","spliced_call_sites"}
MODES={"view","mut","move"}
RELEASES={"read","copy","take","drop_after"}
ADAPTERS={"none","infallible","forwarding","suppress_publish","propagate_publish"}
def require(ok,msg):
    if not ok:raise ValueError(msg)
def uint(v):
    return type(v) is int and v>=0
def maybe_uint(v):return v is None or uint(v)
def maybe_str(v):return v is None or isinstance(v,str)
def exact(row,keys,label):
    require(isinstance(row,dict) and set(row)==set(keys.split()),f"invalid {label} keys")
def origin(x,file,checked):
    exact(x,"file caller body phase graph_kind graph_index ownership","origin")
    require(x["file"]==file and isinstance(x["caller"],str) and x["caller"] and isinstance(x["body"],str)
            and x["body"].startswith(x["caller"]+"#") and x["phase"] in ("typed","checked"),"wrong graph origin")
    kind=x["graph_kind"]
    require(kind in ("root","closure","capture_facts"),"unknown graph kind")
    if kind=="root":
        require(x["graph_index"] is None,"root cannot have closure table index")
        want="complete_root_access" if x["phase"]=="checked" else "typed_only"
        require(x["ownership"]==want,"contradictory root proof status")
        if want=="complete_root_access":
            require(x["caller"] in checked,"root checked status has no actual checked body")
    else:
        require(uint(x["graph_index"]),"nested graph index absent")
        require(x["ownership"]==("nested_facts_unavailable" if kind=="closure" else "retained_snapshot_not_executable"),
                "nested graph cannot claim complete retained Facts")
    return (x["caller"],x["body"],x["phase"],kind,x["graph_index"])
def site(x,src):
    exact(x,"expr_id start end","site")
    require(maybe_uint(x["expr_id"]),"invalid expr ID")
    a,b=x["start"],x["end"]
    if a is None or b is None:
        require(a is None and b is None,"partial source span")
    else:
        require(uint(a) and uint(b) and a<b<=len(src) and uint(x["expr_id"]),"invented/bad source span")
        src[a:b].decode("utf-8")
def target(x):
    exact(x,"kind slot member local definition","target")
    require(x["kind"] in ("slot","member_of_slot","self","member","local") and
            all(maybe_uint(x[k]) for k in ("slot","member","local")) and maybe_str(x["definition"]),"bad raw target")
    if x["kind"] in ("slot","member_of_slot"):
        require(uint(x["slot"]) and x["local"] is None,"missing raw slot")
        require(uint(x["member"]) if x["kind"]=="member_of_slot" else x["member"] is None,"bad slot member")
    else:
        require(x["slot"] is None and x["definition"] is None,"invented nested target definition")
        require((uint(x["local"]) and x["member"] is None) if x["kind"]=="local" else
                (uint(x["member"]) and x["local"] is None) if x["kind"]=="member" else
                x["member"] is None and x["local"] is None,"bad non-slot target")
def error(x):
    exact(x,"slot_path forwarded definition","error slot")
    require(isinstance(x["slot_path"],list) and all(uint(i) and i < 65536 for i in x["slot_path"])
            and type(x["forwarded"]) is bool and maybe_str(x["definition"]),"invalid raw error path")
def local(x):
    exact(x,"local name ty binder","closure local")
    require(uint(x["local"]) and maybe_str(x["name"]) and maybe_str(x["ty"]) and
            (x["binder"] is None or x["binder"] in MODES),"bad closure local")
def arg(x,has_root_facts):
    exact(x,"ty mode use_id temp place local release changes transient lent","argument")
    require(maybe_str(x["ty"]) and (x["mode"] is None or x["mode"] in MODES) and
            all(maybe_uint(x[k]) for k in ("use_id","temp","place","local","changes")) and
            (x["release"] is None or x["release"] in RELEASES) and
            all(x[k] is None or type(x[k]) is bool for k in ("transient","lent")),"invalid raw arg")
    require(not (x["use_id"] is not None and x["temp"] is not None),"conflicting raw arg kind")
    if not has_root_facts:
        require(all(x[k] is None for k in ("release","changes","transient","lent")),
                "invented nested/unavailable ownership facts")
def validate(report,src):
    require(all(isinstance(report.get(k),list) for k in NEW_TABLES),"old report lacks proposed actual effects projection")
    file=report["source_file"];checked={r["caller"] for r in report["checked_bodies"]}
    old_ops={}
    for row in report["expressions"]:
        if row.get("op") is not None:
            old_ops.setdefault((row["caller"],row["body"],row["phase"],row["op"]),[]).append(row)
    graphs={}
    for row in report["closure_graphs"]:
        exact(row,"origin params captures capture_modes capture_default_mode ret adapter inline blocks ops nested_table_count nested_capture_facts_count calls","closure graph")
        key=origin(row["origin"],file,checked)
        require(key[3]!="root" and key not in graphs,"duplicate/invalid closure table identity")
        require(all(isinstance(row[k],list) for k in ("params","captures","capture_modes","calls")) and
                all(uint(row[k]) for k in ("blocks","ops","nested_table_count","nested_capture_facts_count")) and
                row["capture_default_mode"]=="view" and all(x in MODES for x in row["capture_modes"]) and
                len(row["capture_modes"])<=len(row["captures"]) and maybe_str(row["ret"]) and
                row["adapter"] in ADAPTERS and type(row["inline"]) is bool,"invalid compiler closure table")
        for z in row["params"]+row["captures"]:local(z)
        for c in row["calls"]:
            exact(c,"op site target result_temp result_ty args","nested Call")
            require(uint(c["op"]) and c["op"]<row["ops"] and uint(c["result_temp"]) and maybe_str(c["result_ty"]),"nested op outside graph")
            site(c["site"],src);target(c["target"])
            require(isinstance(c["args"],list),"nested args missing")
            for a in c["args"]:arg(a,False)
        graphs[key]=row
    terms=set()
    for row in report["fallible_terms"]:
        exact(row,"origin block kind site last_op last_op_site ok interrupt catches raised","fallible term")
        key=origin(row["origin"],file,checked)
        require(uint(row["block"]) and (key,row["block"]) not in terms,"duplicate/invalid block term")
        terms.add((key,row["block"]))
        site(row["site"],src)
        if key[3]!="root":
            require(key in graphs and row["block"]<graphs[key]["blocks"],"term outside actual nested graph")
        require(isinstance(row["catches"],list),"malformed catches")
        if row["kind"]=="fallible":
            require(uint(row["ok"]) and maybe_uint(row["interrupt"]) and row["raised"] is None and
                    maybe_uint(row["last_op"]),"bad Fallible payload")
            require((row["last_op"] is None)==(row["last_op_site"] is None),"partial last-op observation")
            if row["last_op_site"] is not None:
                site(row["last_op_site"],src)
                if key[3]=="root" and row["last_op_site"]["start"] is not None:
                    s=row["last_op_site"];matches=old_ops.get((*key[:3],row["last_op"]),[])
                    require(any((r["expr_id"],r["start"],r["end"])==(s["expr_id"],s["start"],s["end"]) for r in matches),
                            "fallible last-op not same graph's existing op")
            catches=set()
            for c in row["catches"]:
                exact(c,"row error to error_temp error_ty","Catch")
                require(uint(c["row"]) and c["row"]>0 and c["row"] not in catches and uint(c["to"]) and
                        uint(c["error_temp"]) and maybe_str(c["error_ty"]),"invalid/conflicting Catch row")
                catches.add(c["row"]);error(c["error"])
                if key[3]!="root":require(c["to"]<graphs[key]["blocks"],"catch edge outside nested graph")
            if key[3]!="root":
                require(row["ok"]<graphs[key]["blocks"] and (row["interrupt"] is None or row["interrupt"]<graphs[key]["blocks"]),
                        "fallible edge outside nested graph")
        elif row["kind"]=="raise":
            require(row["ok"] is None and row["interrupt"] is None and not row["catches"] and
                    row["last_op"] is None and row["last_op_site"] is None,"bad Raise shape")
            e=row["raised"];exact(e,"row value_temp value_ty trace error","Raise")
            require(uint(e["row"]) and e["row"]>0 and uint(e["value_temp"]) and maybe_str(e["value_ty"]) and e["trace"] in ("new","pass_on"),"bad actual Raise row")
            if e["error"] is not None:error(e["error"])
        else:raise ValueError("unknown term kind")
    makes=set()
    for row in report["closure_makes"]:
        exact(row,"origin op site closure_id closure_table_scope result_temp result_ty captures","closure make")
        key=origin(row["origin"],file,checked);site(row["site"],src)
        require(uint(row["op"]) and (key,row["op"]) not in makes and uint(row["closure_id"]) and
                uint(row["result_temp"]) and maybe_str(row["result_ty"]) and isinstance(row["captures"],list),"invalid Closure maker")
        makes.add((key,row["op"]))
        scope=row["closure_table_scope"]
        require(scope in ("owner_table","owner_flat_table","nested_table_unresolved"),"unknown actual closure table scope")
        if scope=="owner_table":require(key[3]=="root","owner table must be root")
        if scope=="owner_flat_table":require(key[3]=="closure","owner flat table outside closure body")
        if scope!="nested_table_unresolved":
            target_key=(*key[:3],"closure",row["closure_id"])
            require(target_key in graphs and len(graphs[target_key]["captures"])==len(row["captures"]),"maker closure table/capture count mismatch")
        has_root_facts=row["origin"]["ownership"]=="complete_root_access"
        for x in row["captures"]:arg(x,has_root_facts)
        if key[3]=="root" and row["site"]["start"] is not None:
            s=row["site"];matches=old_ops.get((*key[:3],row["op"]),[])
            require(any(z["kind"]=="closure" and z["result_temp"]==row["result_temp"] and
                        (z["expr_id"],z["start"],z["end"])==(s["expr_id"],s["start"],s["end"]) and
                        z["args"]==row["captures"] for z in matches),"maker does not match original graph Closure op")
    for row in report["spliced_call_sites"]:
        exact(row,"origin index site entry target args captures forwarded_caps","spliced call")
        key=origin(row["origin"],file,checked);site(row["site"],src);target(row["target"])
        require(uint(row["index"]) and maybe_uint(row["entry"]) and uint(row["forwarded_caps"]) and
                isinstance(row["args"],list) and isinstance(row["captures"],list),"malformed spliced call")
        for x in row["args"]:
            exact(x,"mode place temp","spliced arg")
            require(x["mode"] in MODES and maybe_uint(x["place"]) and maybe_uint(x["temp"]),"bad spliced arg")
        for x in row["captures"]:
            exact(x,"place facts_index row","spliced capture")
            require(all(uint(x[k]) for k in ("place","facts_index","row")),"bad spliced capture")
            if key[3]=="root":
                snapshot=(*key[:3],"capture_facts",x["facts_index"])
                require(snapshot in graphs and x["row"]<len(graphs[snapshot]["captures"]),"spliced capture does not name actual snapshot row")
    return {k:len(report[k]) for k in sorted(NEW_TABLES)}
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("facts",type=Path);p.add_argument("source",type=Path)
    a=p.parse_args();print(json.dumps(validate(json.loads(a.facts.read_bytes()),a.source.read_bytes())))
if __name__=="__main__":main()

