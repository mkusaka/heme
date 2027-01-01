#!/usr/bin/env python3
"""Supplemental lifetime interface projection shape, no ownership/lifetime inference."""
import argparse,json
from pathlib import Path
def need(ok,msg):
    if not ok:raise ValueError(msg)
def uint(x):return type(x) is int and 0<=x<2**32
def steps(rows,depth=0):
    need(isinstance(rows,list) and depth<64,"unbounded origin step path")
    for s in rows:
        need(set(s)=={"kind","name","index","steps"},"invalid from step fields")
        k=s["kind"]
        need(k in {"field","position","element","rest","repeat"},"unknown from step")
        need((isinstance(s["name"],str) and bool(s["name"])) if k=="field" else s["name"] is None,"incorrect field step")
        need(uint(s["index"]) if k=="position" else s["index"] is None,"incorrect position step")
        need(isinstance(s["steps"],list),"missing repeat payload")
        if k=="repeat":steps(s["steps"],depth+1)
        else:need(not s["steps"],"nonrepeat nested path")
def from_rows(rows,params):
    need(isinstance(rows,list),"missing actual from rows")
    for r in rows:
        need(set(r)=={"root_kind","root_index","origins"},"invalid from row")
        k=r["root_kind"];i=r["root_index"]
        need(k in {"result","param","callback"},"invalid escaping root")
        need(i is None if k=="result" else uint(i) and i<len(params),"escaping root index")
        need(isinstance(r["origins"],list),"missing origins")
        for o in r["origins"]:
            need(set(o)=={"selection","param","steps"} and o["selection"] in {"value","place","slots"} and uint(o["param"]),"invalid origin")
            # Callback row sources index closure formals, not outer formals.
            # This contract schema doesn't expose that structural closure arity.
            if k!="callback":need(o["param"]<len(params),"origin parameter out of range")
            steps(o["steps"])
def validate(r):
    need(isinstance(r.get("contracts"),list),"actual contracts missing")
    n=0
    for c in r["contracts"]:
        from_rows(c.get("from_rows"),c["params"]);n+=len(c["from_rows"])
        for op in c["ops"]:from_rows(op.get("from_rows"),op["params"]);n+=len(op["from_rows"])
    return n
if __name__=="__main__":
    p=argparse.ArgumentParser();p.add_argument("report",type=Path)
    print(json.dumps({"from_rows":validate(json.loads(p.parse_args().report.read_bytes()))}))
