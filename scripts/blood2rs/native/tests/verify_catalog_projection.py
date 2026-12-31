#!/usr/bin/env python3
"""Read only actual pinned Surface reports; prove additive schema and exact source masking."""
import argparse
import collections
import copy
import hashlib
import json
from pathlib import Path

EXTRA={"namespace_spans","stage_declarations","stage_calls"}
KINDS={"fn","sig","struct","enum","const","test","trait","service","layer","layer_let","bundle","impl","derived_impl","alias","cleanup"}
TABLES=("declarations","expressions","types","patterns")
FIXTURE_SHA="37abbc4ba34d5afe67c38229dbafe089263fc583279de15226628a6f037c1da5"

def sha(b):return hashlib.sha256(b).hexdigest()
def require(ok,msg):
    if not ok:raise ValueError(msg)
def integer(x):return type(x) is int and x>=0
def load(p):
    def pairs(values):
        result={}
        for k,v in values:
            require(k not in result,"duplicate JSON field: "+k)
            result[k]=v
        return result
    return json.loads(Path(p).read_bytes(),object_pairs_hook=pairs)

def verify(src,old,new,rel):
    require(set(new)==set(old)|EXTRA and not (set(old)&EXTRA),"schema not purely additive")
    require({k:v for k,v in new.items() if k not in EXTRA}==old,"old report rows or fields changed")
    require(old["version"]==1 and old["file"]==rel and old["source_sha256"]==sha(src) and old["source_bytes"]==len(src),"source identity")
    def span(lo,hi,where,allow_empty=False):
        require(integer(lo) and integer(hi) and (lo<=hi if allow_empty else lo<hi) and hi<=len(src),where+": range")
        for i in (lo,hi):require(i==len(src) or src[i]&0xc0!=0x80,where+": UTF8 boundary")
        return src[lo:hi].decode("utf-8")
    for table in TABLES:
        for i,r in enumerate(new[table]):
            require(r["id"]==i,table+": ID")
            span(r["start"],r["end"],table+":"+str(i),True)
    ns=new["namespace_spans"];sd=new["stage_declarations"];calls=new["stage_calls"]
    require(all(type(t) is list for t in (ns,sd,calls)),"new report arrays")
    previous=0
    for n in ns:
        require(set(n)=={"ns","start","end"} and type(n["ns"]) is str and n["ns"],"namespace fields")
        require(previous<=n["start"],"namespace order")
        text=span(n["start"],n["end"],"namespace")
        require(text.startswith("namespace"),"directive range does not start at parser keyword")
        previous=n["end"]
    require(len(sd)==len(new["declarations"]),"stage declaration count")
    last=0;kindcounts=collections.Counter()
    for i,(a,d) in enumerate(zip(sd,new["declarations"])):
        require(set(a)=={"id","kind","name","ns","canonical","start","end","head","name_start","name_end","private_item","is_prop"},"stage decl fields")
        require(a["id"]==i and a["kind"] in KINDS,"stage decl identity/kind")
        require(all(a[k]==d[k] for k in ("id","name","ns","canonical","start","end","private_item")),"stage decl fields differ from old actual surface")
        require(d["kind"]=="unsupported" or d["kind"]==a["kind"],"new classification changed previously supported kind")
        require(type(a["is_prop"]) is bool and (not a["is_prop"] or a["kind"]=="test"),"prop flag")
        require(last<=a["start"]<=a["head"]<a["end"],"stage decl/head order")
        span(a["head"],a["end"],"stage decl head")
        require((a["name_start"] is None)==(a["name_end"] is None),"partial name range")
        if a["name_start"] is not None:
            require(a["head"]<=a["name_start"]<a["name_end"]<=a["end"],"name span outside declaration")
            span(a["name_start"],a["name_end"],"stage decl name")
        else:
            require(a["name"]=="","named declaration without name span")
        last=a["end"]
        kindcounts[a["kind"]]+=1
    expected=[e for e in new["expressions"] if e["kind"] in ("call","dotcall")]
    require(len(calls)==len(expected),"stage call count")
    absent=0;cc=collections.Counter()
    for c,e in zip(calls,expected):
        require(set(c)=={"id","kind","head","start","end","callee_start","callee_end"},"stage call fields")
        require(all(c[k]==e[k] for k in ("id","kind","start","end")),"stage call old identity")
        require(c["head"]==e["children"][0] and integer(c["head"]) and c["head"]<c["id"],"stage call head")
        h=new["expressions"][c["head"]]
        require(e["start"]<=c["callee_start"]==h["start"]<=h["end"]<=e["end"],"stage call head range")
        if c["kind"]=="call":
            require(c["callee_end"]==h["end"],"call must use exact head end")
        elif c["callee_end"] is None:
            absent+=1
        else:
            require(h["end"]<c["callee_end"]<=e["end"],"dotcall actual member_hi range")
        if c["callee_end"] is not None:span(c["callee_start"],c["callee_end"],"callee")
        cc[c["kind"]]+=1
    return {"source_file":rel,"source_sha256":sha(src),"old_rows_preserved":sum(len(old[t]) for t in TABLES),
            "namespace_count":len(ns),"declaration_kinds":dict(sorted(kindcounts.items())),"call_kinds":dict(sorted(cc.items())),"missing_callee_end":absent}

def fixture(src,new):
    require(sha(src)==FIXTURE_SHA,"fixture source bytes")
    ns=[(x["ns"],src[x["start"]:x["end"]].decode()) for x in new["namespace_spans"]]
    require(ns==[("cat.alpha","namespace cat.alpha;"),("cat.beta","namespace cat.\n beta;"),("cat.beta","namespace cat.beta;"),("tail.end","namespace tail.end;")],f"exact namespace spans {ns!r}")
    expect=[
        ("struct","S","S"),("enum","E","E"),("alias","Alias","Alias"),("trait","T","T"),("service","Service","Service"),
        ("layer","Local","Local"),("bundle","Bundle","Bundle"),("impl","",None),("derived_impl","",None),
        ("const","C","C"),("fn","helper","helper"),("fn","S.new","S.new"),("fn","direct_call","direct_call"),
        ("fn","match","r#match"),("test","a name. with 雪",'"a name. with 雪"'),("test","binding prop",'"binding prop"'),("fn","after","after")]
    got=[(d["kind"],d["name"],None if d["name_start"] is None else src[d["name_start"]:d["name_end"]].decode()) for d in new["stage_declarations"]]
    require(got==expect,f"exact fixture declaration name spans {got!r}")
    require(new["stage_declarations"][15]["is_prop"] and not new["stage_declarations"][14]["is_prop"],"test/prop distinct")
    for i,head in [(0,b"pub struct"),(8,b"impl Eq"),(11,b"pub fn S.new"),(12,b"pub fn direct_call")]:
        d=new["stage_declarations"][i];require(src[d["head"]:d["head"]+len(head)]==head,"attribute-separated declaration head")
    expected={4:"helper",19:"helper",23:"a.b.c",27:"a.b.c",31:"(a.b).c",33:"a.r#match",
              36:"(helper)",40:"(|x: u64| x)",42:"a.call",44:"a.call().inner",48:"helper",51:"d",55:"helper",
              58:"a.map",62:"a.b.c",67:"a.b<u64>.c",70:"a.r#fn",84:"direct_call"}
    got={c["id"]:None if c["callee_end"] is None else src[c["callee_start"]:c["callee_end"]].decode() for c in new["stage_calls"]}
    require(got==expected,f"actual call head span crosswalk {got!r}")
    inner=[x for x in new["stage_calls"] if x["id"] in (42,44)]
    require(len(inner)==2 and inner[0]["callee_start"]==inner[1]["callee_start"],"same-position distinct call IDs retained")

def negative(src,old,new,rel):
    checks=[
        ("changed old closure/propagation",lambda d:d["expressions"][38].__setitem__("kind","path")),
        ("missing namespace",lambda d:d["namespace_spans"].pop()),
        ("missing trailing namespace semicolon",lambda d:d["namespace_spans"][-1].__setitem__("end",d["namespace_spans"][-1]["end"]-1)),
        ("escaped name range incorrect",lambda d:d["stage_declarations"][13].__setitem__("name_start",d["stage_declarations"][13]["name_start"]+2)),
        ("fabricated unnamed declaration span",lambda d:d["stage_declarations"][7].update(name_start=0,name_end=1)),
        ("property test flag lost",lambda d:d["stage_declarations"][15].__setitem__("is_prop",False)),
        ("unrecognized raw declaration kind",lambda d:d["stage_declarations"][5].__setitem__("kind","fn")),
        ("same-position call discarded",lambda d:d["stage_calls"].pop(9)),
        ("member argument swallowed",lambda d:next(c for c in d["stage_calls"] if c["id"]==27).__setitem__("callee_end",757)),
        ("call head mismatched",lambda d:next(c for c in d["stage_calls"] if c["id"]==27).__setitem__("head",23)),
        ("missing actual member_hi",lambda d:next(c for c in d["stage_calls"] if c["id"]==33).__setitem__("callee_end",None)),
        ("changed source hash",lambda d:d.__setitem__("source_sha256","0"*64)),
    ]
    for name,mut in checks:
        bad=copy.deepcopy(new);mut(bad)
        try:verify(src,old,bad,rel);fixture(src,bad)
        except ValueError:continue
        raise ValueError("negative accepted: "+name)
    return [n for n,_ in checks]

def mask(src, spans):
    result=bytearray(b if b in (10,13) else 32 for b in src)
    for lo,hi in spans:
        require(0<=lo<hi<=len(src),"invalid mask span")
        result[lo:hi]=src[lo:hi]
    return bytes(result)

def mask_proof(src,report,staged,receipt,rel):
    require(receipt["original_sha256"]==sha(src) and receipt["staged_sha256"]==sha(staged),"actual checked receipt source")
    require(receipt["bytes"]==len(src)==len(staged),"coordinate-preserving receipt length")
    if receipt["root"]:
        require(src==staged and receipt["declarations"]==[],"root changed")
        return {"file":rel,"root":True,"exact_bytes":True,"decl_span_matches":0,"decl_span_mismatches":[]}
    fields=("kind","name","ns")
    spans=[(n["start"],n["end"]) for n in report["namespace_spans"]]
    matched=0;diffs=[]
    for old in receipt["declarations"]:
        require(old["path"]==rel,"selected declaration wrong source")
        candidates=[x for x in report["stage_declarations"] if (x["kind"],x["name"],x["ns"])==(old["kind"],old["name"],old["namespace"])]
        exact=[x for x in candidates if (x["start"],x["end"])==(old["start"],old["end"])]
        if len(exact)==1:
            a=exact[0];matched+=1;spans.append((a["start"],a["end"]))
        else:
            diffs.append({"old":old,"actual_candidates":[{k:x[k] for k in ("kind","name","ns","start","end","id")} for x in candidates]})
    rebuilt=mask(src,spans)
    diff_count=sum(a!=b for a,b in zip(rebuilt,staged))
    return {"file":rel,"root":False,"exact_bytes":not diffs and rebuilt==staged,
            "decl_span_matches":matched,"decl_span_mismatches":diffs,"selected_count":len(receipt["declarations"]),
            "namespace_spans":report["namespace_spans"],"stage_sha256":sha(staged),"rebuilt_sha256":sha(rebuilt),"changed_bytes_vs_actual":diff_count}

def main():
    p=argparse.ArgumentParser()
    p.add_argument("source",type=Path);p.add_argument("old",type=Path);p.add_argument("new",type=Path);p.add_argument("--id",required=True)
    p.add_argument("--fixture",action="store_true");p.add_argument("--no-namespace",action="store_true")
    p.add_argument("--receipt",type=Path);p.add_argument("--staged",type=Path)
    a=p.parse_args();src=a.source.read_bytes();old=load(a.old);new=load(a.new)
    result=verify(src,old,new,a.id)
    if a.fixture:
        fixture(src,new);result["fixture_passed"]=True;result["negative_refusals"]=negative(src,old,new,a.id)
    if a.no_namespace:require(new["namespace_spans"]==[],"fabricated namespace")
    if a.receipt or a.staged:
        require(a.receipt and a.staged,"mask proof requires actual receipt and bytes")
        receipt=load(a.receipt)
        require(receipt["checked"] is True and receipt["revision"]=="2398cb866bc79787ecbebb255540b96c3591e1c4","actual checked pinned stage receipt")
        result["mask_proof"]=mask_proof(src,new,a.staged.read_bytes(),receipt["files"][a.id],a.id)
    print(json.dumps(result,sort_keys=True,indent=2,ensure_ascii=False))
if __name__=="__main__":main()
