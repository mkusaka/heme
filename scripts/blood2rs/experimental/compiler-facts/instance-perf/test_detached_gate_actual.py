
"""Actual-report mutation controls only; no changed report is accepted or written."""
from pathlib import Path
import argparse,copy,importlib.util,json,tempfile

HERE=Path(__file__).resolve().parent
O=HERE.parent
def loadmod(name,p):
    s=importlib.util.spec_from_file_location(name,p)
    m=importlib.util.module_from_spec(s);s.loader.exec_module(m);return m

def main():
    a=argparse.ArgumentParser()
    a.add_argument("--run",type=Path,required=True)
    a.add_argument("--gate",type=Path,required=True)
    a.add_argument("--compiler-source",type=Path,required=True)
    a.add_argument("--old-validator",type=Path,required=True,
                   help="reviewed original validate-instance-proof-rev2.py")
    a.add_argument("--mixed-report",type=Path,required=True)
    a.add_argument("--mixed-root",type=Path,required=True)
    q=a.parse_args()
    gate=loadmod("new",q.gate/"validate-instance-proof-detached.py")
    old=loadmod("old",q.old_validator)
    place=gate.place_validator
    source_evidence=place.verify_source_evidence(q.compiler_source)
    report=json.loads((q.run/"cold/stdout.json").read_bytes())
    r=next(r for r in report["instances"] if r.get("proof") and
           any(x["up"] is None and x["steps"] for x in r["proof"]["place_graph"]["places"]))
    p=r["proof"];src=(q.run/"cold/root"/r["file"]).read_bytes()
    cfg,facts=bytes.fromhex(p["cfg_hex"]),bytes.fromhex(p["facts_hex"])
    g,o,ops=p["place_graph"],p["ownership"],p["operations"]
    dpaths=[x["id"] for x in g["paths"] if x["up"] is None and x["steps"]]
    dplaces=[x["id"] for x in g["places"] if x["up"] is None and x["steps"]]
    dp,dq=dpaths[0],dplaces[0]
    detdrops=[i for i,x in enumerate(o["drops"]) if x["place"] in dplaces]
    assert dpaths and dplaces and detdrops
    place.graph(g,src,ownership=o,operations=ops,cfg_bytes=cfg,facts_bytes=facts,source_evidence=source_evidence)
    try:old.place_validator.graph(g,src)
    except ValueError as e:assert str(e)=="projected place missing parent"
    else:raise AssertionError("original strict rejection disappeared")
    failures=[]
    def refuse(label,mutate,contains):
        x,y,z=copy.deepcopy(g),copy.deepcopy(o),copy.deepcopy(ops)
        state={"g":x,"o":y,"ops":z,"cfg":cfg,"facts":facts,"source":source_evidence}
        mutate(state)
        try:
            place.graph(state["g"],src,ownership=state["o"],operations=state["ops"],
                        cfg_bytes=state["cfg"],facts_bytes=state["facts"],source_evidence=state["source"])
        except (ValueError,KeyError) as e:
            assert contains in str(e),(label,str(e),contains)
            failures.append({"label":label,"refusal":str(e)})
        else:raise AssertionError(label+" accepted")
    refuse("wrong_phase",lambda s:s["g"].update(phase="checked"),"only allowed")
    refuse("unverified_source_evidence",lambda s:s.update(source={}),"pinned materializer")
    refuse("unpaired_suffix",lambda s:s["g"]["places"][dq].update(up=0),"unpaired")
    prior=next(x["id"] for x in g["paths"] if x["steps"] and x["up"] is not None)
    refuse("nontrailing_detached_row",lambda s:s["g"]["paths"][prior].update(up=None),"unpaired")
    refuse("nonlocal_root",lambda s:s["g"]["paths"][dp].update(root_kind="temp"),"unsupported detached root")
    refuse("wrong_path_pair",lambda s:s["g"]["places"][dq].update(path_id=dpaths[-1]),"paired identity mismatch")
    refuse("out_of_range_type",lambda s:s["g"]["places"][dq].update(type_id=g["type_count"]),"type coordinate")
    oldty=g["places"][dq]["type_id"]
    refuse("different_in_range_type_id",lambda s:s["g"]["places"][dq].update(type_id=(oldty+1)%g["type_count"]),"not unique exact packed CFG")
    refuse("syntactic_parent_targets_detached",lambda s:s["g"]["paths"][prior].update(up=dp),"actual parent")
    refuse("syntactic_place_targets_detached_path",lambda s:s["g"]["places"][0].update(path_id=dp),"syntactic place")
    refuse("actual_use_targets_detached",lambda s:s["g"]["uses"][0].update(place=dq),"actual source use")
    tr=next(i for i,x in enumerate(g["transfers"]) if x["kind"]=="fill")
    refuse("actual_transfer_targets_detached",lambda s:s["g"]["transfers"][tr].update(target_place=dq),"actual transfer")
    oi,ai=next((i,j) for i,x in enumerate(ops) for j,a in enumerate(x["args"]) if a.get("place") is not None)
    refuse("actual_call_arg_targets_detached",lambda s:s["ops"][oi]["args"][ai].update(place=dq),"actual call argument")
    refuse("loan_holder_targets_detached",lambda s:s["o"]["loans"][0].update(holder=dq),"actual loan")
    refuse("loan_lender_targets_detached",lambda s:s["o"]["loans"][0]["lenders"].append(dq),"actual loan")
    di=detdrops[0]
    refuse("out_of_range_drop_point",lambda s:s["o"]["drops"][di].update(at=f"entry:{g['block_count']}"),"outside graph")
    alteredpoint="entry:0" if o["drops"][di]["at"]!="entry:0" else "entry:1"
    refuse("forged_in_range_drop_point",lambda s:s["o"]["drops"][di].update(at=alteredpoint),"not unique exact packed Facts")
    refuse("forged_additional_drop",lambda s:s["o"]["drops"].append({"place":dq,"at":"entry:0"}),"not unique exact packed Facts")
    prev=g["uses"][0]["release"]
    refuse("altered_release",lambda s:s["g"]["uses"][0].update(release="read" if prev!="read" else "copy"),"not unique exact packed Facts")
    def synth_parents(s):
        # Deliberately invalid negative control: invented exact-prefix links.
        # Do not synthesize these in any accepted result.
        for table in ("paths","places"):
            rows=s["g"][table]
            for x in rows:
                if x["up"] is None and x["steps"]:
                    c=[z["id"] for z in rows if (z["root_kind"],z["root_id"],z["steps"])==
                       (x["root_kind"],x["root_id"],x["steps"][:-1])]
                    assert len(c)==1
                    x["up"]=c[0]
    refuse("all_detached_up_links_fabricated",synth_parents,"not unique exact packed CFG")
    coff=place.bind_cfg_projection(g,cfg)
    foff=place.bind_facts_projection(g,o,facts)
    def flip(data,i):
        b=bytearray(data);b[i]^=1;return bytes(b)
    refuse("packed_cfg_table_altered",lambda s:s.update(cfg=flip(cfg,coff)),"not unique exact packed CFG")
    refuse("packed_facts_table_altered",lambda s:s.update(facts=flip(facts,foff)),"not unique exact packed Facts")
    try:place.verify_source_evidence(q.run/"cold/root")
    except (ValueError,FileNotFoundError):failures.append({"label":"wrong_pinned_compiler_tree","refusal":"source evidence not present/exact"})
    else:raise AssertionError("wrong source evidence accepted")
    mixed=json.loads(q.mixed_report.read_bytes())
    small=gate.verify(mixed,q.mixed_root,q.compiler_source)
    assert small["checked_instances"]==1 and small["unavailable_instances"]==1 and small["detached_place_rows"]==0
    print(json.dumps({"schema":1,"actual_positive_caller":r["caller"],"actual_detached_paths":len(dpaths),
                      "actual_detached_places":len(dplaces),"old_refusal_preserved":True,
                      "negative_controls":failures,"strict_prior_nonprojected_fixture_pass":True,
                      "prior_fixture_counts":{k:small[k] for k in ("checked_instances","unavailable_instances","captured_source_defs")},
                      "new_compiler_query_executed":False,"raw_never_mutated":True},sort_keys=True,indent=2))

if __name__=="__main__":main()
