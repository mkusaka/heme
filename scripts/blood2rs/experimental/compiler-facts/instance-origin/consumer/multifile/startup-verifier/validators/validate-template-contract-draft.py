#!/usr/bin/env python3
"""Fail-closed consumer-side structural audit of optional contract/template draft.
This validates provenance and coordinate shape, not compiler correctness or Rust semantics.
"""
import argparse
import json
import re
from pathlib import Path
HASH=re.compile(r"[a-f0-9]{64}\Z")

def need(test, text):
    if not test: raise ValueError(text)
def word(x):
    return type(x) is int and x>=0
def path(p):
    need(isinstance(p,dict),"path object required")
    slots=p["slots"]; hops=p["hops"]
    need(isinstance(slots,list) and all(word(s) and s<=65535 for s in slots),"raw slots")
    need(type(p["forwarded"]) is bool and isinstance(hops,list),"path shape")
    need(p["status"] in {"exact","unavailable","forwarded_unavailable"},"path status")
    if p["forwarded"]:
        need(p["status"]!="exact" and not hops,"forwarded path was guessed")
    need(len(hops)<=max(1,len(slots)),"extra path hops")
    if p["status"]=="exact":
        need(len(hops)==max(1,len(slots)) and not p["forwarded"],"incomplete exact path")
    for i,h in enumerate(hops):
        need(word(h["id_hi"]) and word(h["id_lo"]),"lineage shape")
        if p["status"]=="exact":
            need(bool(h["name"]) and bool(h["kind"]) and bool(HASH.fullmatch(h["sig_hash"] or "")),
                 "exact path missing compiler identity")
            need(type(h["takes_evidence"]) is bool,"missing evidence classification")
        if i+1<len(hops):
            need(bool(h["name"]) and bool(h["kind"]),"incomplete intermediate hop")
def values(c):
    rows=c["values"]
    need([x["id"] for x in rows]==list(range(len(rows))),"non-dense Sig.values")
    for row in rows:
        need(all(word(i) and i<row["id"] for i in row["children"]),"nonpreceding default children")
        if row.get("path") is not None:path(row["path"])
    fields=c["fields"]+[f for v in c["variants"] for f in v["fields"]]
    for f in fields:
        at=f["default_value"]
        need(type(f["has_default"]) is bool,"invalid default flag")
        need(at is None or (f["has_default"] and word(at) and at<len(rows)),"invalid field default index")
    for st in c["state"]:
        at=st["init"]
        need(at is None or word(at) and at<len(rows),"invalid layer state init")
    for clean in c["cleanups"]:
        at=clean["call"]
        need(word(at) and at<len(rows),"invalid cleanup reference")
def graphs(gs):
    ids=set()
    for g in gs:
        key=(g["file"],g["caller"],g["body"],g["phase"])
        need(key not in ids,"duplicate graph identity")
        ids.add(key)
        rows=g["rows"]
        need([x["id"] for x in rows]==list(range(len(rows))),"non-dense evidence table")
        for r in rows:
            need(all(word(i) and i<len(rows) for i in r["inner"]),"bad evidence inner")
            if r["kind"]=="bound":
                need(word(r["parameter"]) and word(r["bound"]) and r["path"] is None,"bound turned into provider")
            else:
                need(r["kind"]=="impl" and r["path"] is not None,"unknown evidence")
                path(r["path"])
def validate(report):
    for k in ("contracts","evidence_graphs","open_template_proofs","provide_checks"):
        need(isinstance(report.get(k),list),"missing actual compiler "+k)
    names=set()
    for c in report["contracts"]:
        key=(c["id_hi"],c["id_lo"])
        need(all(word(w) for w in key) and key not in names,"duplicate contract identity")
        names.add(key)
        need(c["file"]==report["source_file"] and word(c["start"]) and c["end"]>c["start"],"contract source identity")
        need(bool(HASH.fullmatch(c["sig_hash"])) and bool(HASH.fullmatch(c["def_hash"])),"missing contract hash")
        for k in ("needs","fails","services","bundle_members"):
            for p in c[k]:path(p)
        for op in c["ops"]:
            for p in op["fails"]:path(p)
        values(c)
    graphs(report["evidence_graphs"])
    templates={x["caller"]:x for x in report["access_body_kinds"] if x["kind"]=="solved_template"}
    checked={x["caller"] for x in report["checked_bodies"]}
    seen=set()
    for t in report["open_template_proofs"]:
        n=t["caller"]
        need(n in templates and n not in seen and n not in checked,"template lacks exclusive identity")
        seen.add(n);a=templates[n]
        need(t["file"]==a["file"]==report["source_file"] and (t["id_hi"],t["id_lo"])==(a["id_hi"],a["id_lo"]),"template source lineage")
        need(a["identity_match"] is True and a["facts_complete"] is None,"legacy template wrongly promoted")
        need(t["facts_complete"] is True and t["proof_scope"]=="open_template" and t["phase"]=="template_checked","not complete open proof")
        need(t["body"]==n+"#open_template" and t["ownership"]["caller"]==n,"wrong template ownership scope")
        need(len(t["declarations"])==1,"missing unique open graph")
        for row in t["declarations"]+t["expressions"]:
            need((row["caller"],row["file"],row["body"],row["phase"])==(n,t["file"],t["body"],t["phase"]),"mixed graph data")
        graphs(t["evidence_graphs"])
    for p in report["provide_checks"]:
        need(p["file"]==report["source_file"],"wrong provide file")
        need((p["start"] is None)==(p["end"] is None),"partial provide span")
        if p["start"] is not None:need(word(p["start"]) and p["end"]>=p["start"],"provide span")
        for k in ("avail","ceiling","test_caps"):need(word(p[k]) and p[k]<2**32,"invalid capabilities")
        for layer in p["layers"]:
            path(layer["path"])
            need(layer["ffi"] in {"none","raw_held","raw_held_and_bridge","raw_unheld"},"unknown ffi classification")
        for grant in p["outer"]:path(grant["path"]);need(word(grant["caps"]) and grant["caps"]<2**32,"invalid grant")
    return {"contracts":len(report["contracts"]),"open_template_proofs":len(seen),"open_templates_observed":len(templates),
            "graph_evidence_tables":len(report["evidence_graphs"]),"provide_checks":len(report["provide_checks"])}
if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("report",type=Path)
    a=p.parse_args()
    print(json.dumps(validate(json.loads(a.report.read_text())),sort_keys=True))
