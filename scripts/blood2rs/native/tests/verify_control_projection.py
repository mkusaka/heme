#!/usr/bin/env python3
"""Verify actual old/new pinned Surface JSON: not an alternative parser or type checker."""
import argparse
import collections
import copy
import hashlib
import json
from pathlib import Path

TABLES = ("declarations", "expressions", "types", "patterns")
NEW_FIELDS = {
    "declarations": {"fails_kind": "", "fails_types": []},
    "expressions": {"pass_on": False, "closure_params": [], "closure_spelling": ""},
    "types": {"callable_params": [], "ret": None, "forwards_fails": False, "from_clause": None},
    "patterns": {},
}
NEW_KINDS = {"expressions": {"try", "tryresult", "fail", "closure"}, "types": {"fn", "closure"}}
MODES = {"view", "mut", "move"}
FIXTURE_SHA = "60b384ef3a627e206c1b1e24e2d3cc2bf00b39fedf57db8ab3e0995d94076cca"

def require(ok, msg):
    if not ok:
        raise ValueError(msg)

def integer(x):
    return type(x) is int and x >= 0

def read_json(path):
    def unique(pairs):
        d = {}
        for k, v in pairs:
            require(k not in d, f"duplicate JSON key: {k}")
            d[k] = v
        return d
    return json.loads(Path(path).read_bytes(), object_pairs_hook=unique)

def validate(src, old, new, relative_id):
    digest = hashlib.sha256(src).hexdigest()
    def span(row, where, owner=None):
        lo, hi = row["start"], row["end"]
        require(integer(lo) and integer(hi) and lo <= hi <= len(src), f"{where}: span")
        try:
            # A nonempty slice detects split start/end; zero-length offsets need an explicit byte check.
            src[lo:hi].decode("utf-8", errors="strict")
            for x in (lo, hi):
                require(x == len(src) or (src[x] & 0xc0) != 0x80, f"{where}: split UTF8 offset")
        except UnicodeDecodeError as e:
            raise ValueError(f"{where}: invalid UTF8") from e
        if owner:
            require(owner["start"] <= lo <= hi <= owner["end"], f"{where}: outside owner")
        return lo, hi
    for label, tree in (("old", old), ("new", new)):
        require(set(tree) == set(TABLES) | {"file","version","source_sha256","source_bytes"}, label+": report fields")
        require(tree["file"] == relative_id and tree["version"] == 1 and tree["source_sha256"] == digest
                and tree["source_bytes"] == len(src), label+": source identity")
        for tbl in TABLES:
            require(isinstance(tree[tbl], list), label+": arena")
            for i, row in enumerate(tree[tbl]):
                require(type(row["id"]) is int and row["id"] == i, f"{label}:{tbl}:{i}: arena ID")
                span(row, f"{label}:{tbl}:{i}")
    def ref(tbl, ident, where, owner, optional=False):
        if optional and ident is None:
            return None
        require(integer(ident) and ident < len(new[tbl]), f"{where}: invalid {tbl} ID")
        row = new[tbl][ident]
        span(row, where, owner)
        return row

    transitions = collections.Counter()
    receipts = []
    for tbl in TABLES:
        require(len(old[tbl]) == len(new[tbl]), f"{tbl}: arena count changed")
        for before, after in zip(old[tbl], new[tbl]):
            i = before["id"]; where = f"{tbl}:{i}"
            require(set(after) == set(before) | set(NEW_FIELDS[tbl]), where+": unexpected/missing row keys")
            require(all(key not in before for key in NEW_FIELDS[tbl]), where+": not a legacy baseline")
            delta = {k: v for k, v in after.items() if k in before and v != before[k]}
            require(before["start"] == after["start"] and before["end"] == after["end"], where+": changed span")
            k = after["kind"]
            default_keys = set(NEW_FIELDS[tbl])
            if tbl == "declarations" and k == "fn":
                require(not delta, where+": legacy fn changed")
                fk = after["fails_kind"]; ft = after["fails_types"]
                require(fk in ("none", "declared", "forwarded") and type(ft) is list, where+": fails fields")
                require(after["has_fails"] == (fk != "none") and (fk != "none" or ft == []), where+": fails consistency")
                refs = [ref("types", t, where, after) for t in ft]
                require(all(a["end"] <= b["start"] for a,b in zip(refs,refs[1:])), where+": error order")
                default_keys -= {"fails_kind","fails_types"}
                if fk != "none":
                    transitions["fails_"+fk] += 1
                    receipts.append({"table":tbl,"id":i,"kind":"fails_"+fk,"span":[after["start"],after["end"]],
                                     "types":ft, "source":src[after["start"]:after["end"]].decode()})
            elif tbl in NEW_KINDS and before["kind"] == "unsupported" and k in NEW_KINDS[tbl]:
                require(delta.get("kind") == k, where+": kind transition missing")
                expected_old_changes = {"kind"}
                if tbl == "expressions":
                    expected_old_changes.add("children")
                    require(type(after["children"]) is list and len(after["children"]) == 1, where+": body/operand arity")
                    child = ref("expressions", after["children"][0], where, after)
                    require(child["id"] < i, where+": child not preceding parent")
                    if k == "try":
                        expected_old_changes.add("arms")
                        require(type(after["pass_on"]) is bool, where+": nonbool pass_on")
                        require(type(after["arms"]) is list, where+": arms")
                        end = child["end"]
                        for a in after["arms"]:
                            require(set(a) == {"pat","guard","body"}, where+": arm fields")
                            p = ref("patterns",a["pat"],where,after)
                            g = ref("expressions",a["guard"],where,after,True)
                            b = ref("expressions",a["body"],where,after)
                            require(end <= p["start"] <= p["end"] <= (g or b)["start"] and
                                    (g is None or g["end"] <= b["start"]) and b["id"] < i, where+": arm order")
                            end = b["end"]
                        default_keys.remove("pass_on")
                    elif k == "closure":
                        expected_old_changes.add("ty")
                        require(after["closure_spelling"] == ("block" if child["start"] == after["start"] else "pipe"),
                                where+": resolver spelling")
                        # Body shares the closure's lo for braces; grouped nodes may share both lo and hi.
                        params = after["closure_params"]
                        require(type(params) is list, where+": parameters")
                        end = after["start"]
                        for param in params:
                            require(set(param) == {"name","ty","mode","start","end"} and
                                    type(param["name"]) is str and param["mode"] in MODES,
                                    where+": parameter fields")
                            span(param,where,after)
                            require(end <= param["start"] < param["end"] <= after["end"], where+": parameter order")
                            end = param["end"]
                            ref("types",param["ty"],where,param,True)
                        ret = ref("types",after["ty"],where,after,True)
                        if ret is not None:
                            require(end <= ret["start"], where+": return order")
                        default_keys -= {"closure_params","closure_spelling"}
                else:
                    params = after["callable_params"]
                    require(type(params) is list, where+": callable parameters")
                    last_end=after["start"]
                    for p in params:
                        require(set(p) == {"ty","mode"} and p["mode"] in MODES,where+": callable param")
                        t = ref("types",p["ty"],where,after)
                        require(t["id"] < i and last_end <= t["start"], where+": callable param order")
                        last_end=t["end"]
                    rt = ref("types",after["ret"],where,after,True)
                    if rt is not None:
                        require(rt["id"] < i and last_end <= rt["start"], where+": callable return")
                    default_keys -= {"callable_params","ret"}
                    if k == "closure":
                        require(type(after["forwards_fails"]) is bool,where+": forwards_fails")
                        fr=after["from_clause"]
                        require(fr is None or (type(fr) is list and all(type(x) is str for x in fr)),where+": from_clause")
                        default_keys -= {"forwards_fails","from_clause"}
                require(set(delta) <= expected_old_changes, where+": unrelated legacy change")
                transitions[f"{tbl}.{k}"] += 1
                receipts.append({"table":tbl,"id":i,"kind":k,"span":[after["start"],after["end"]],
                                 "source":src[after["start"]:after["end"]].decode(),
                                 "new":{key:v for key,v in after.items() if key in NEW_FIELDS[tbl] or key in delta}})
            else:
                require(not delta, where+": unrelated old fields changed")
            require(all(after[key] == NEW_FIELDS[tbl][key] for key in default_keys), where+": unexpected new metadata")

    return {"source_file":relative_id,"source_sha256":digest,
            "arena_counts":{tbl:len(old[tbl]) for tbl in TABLES},
            "unchanged_old_rows":sum(len(old[tbl]) for tbl in TABLES)-sum(c for k,c in transitions.items() if "." in k),
            "transitions":dict(sorted(transitions.items())),
            "still_unsupported":{tbl:sum(r["kind"]=="unsupported" for r in new[tbl]) for tbl in TABLES},
            "receipts":receipts}

def fixture_expected(src, report):
    require(hashlib.sha256(src).hexdigest() == FIXTURE_SHA, "fixture bytes altered")
    er = {13:("fail",12),22:("fail",21),43:("try",36),51:("try",49),
          56:("tryresult",55),62:("tryresult",61),66:("tryresult",65),
          74:("closure",73),77:("closure",76),80:("closure",79),83:("closure",82),
          85:("closure",84),91:("closure",90),97:("closure",96),102:("closure",101),
          106:("closure",105),135:("closure",134)}
    def expr(i):return report["expressions"][i]
    def ty(i):return report["types"][i]
    for i,(k,child) in er.items():
        require((expr(i)["kind"],expr(i)["children"]) == (k,[child]), f"fixture expr {i}")
    require(expr(43)["arms"] == [{"pat":1,"guard":39,"body":40},
                                    {"pat":2,"guard":None,"body":41},
                                    {"pat":3,"guard":None,"body":42}] and not expr(43)["pass_on"], "fixture ordered guards")
    require(expr(51)["arms"] == [{"pat":5,"guard":None,"body":50}] and expr(51)["pass_on"], "fixture passthrough (no synthetic sentinel)")
    for i,ch in [(30,29),(35,34),(48,47),(60,59),(129,128)]:
        require((expr(i)["kind"],expr(i)["children"]) == ("propagate",[ch]), f"fixture old propagate {i}")
    cl = {
        74:("pipe",38,[("a",35,"view","a: u64"),("b",None,"mut","mut b"),("c",36,"move","move c: str"),("",37,"view","_: u32"),("_",None,"view","r#_")]),
        77:("block",41,[("x",39,"view","x: u64"),("y",None,"mut","mut y"),("z",40,"move","move z: str")]),
        80:("block",None,[("value",42,"view","value: u64")]),83:("block",None,[]),
        85:("pipe",None,[("x",43,"view","x: u64")]),91:("pipe",None,[]),
        97:("pipe",None,[("",45,"view","_: u64")]),102:("block",None,[("x",47,"view","x: u64")]),
        106:("pipe",56,[("a",50,"view","a: Option<Vec<str>>"),("b",53,"view","b: (u64, u8)")]),
        135:("block",None,[("x",None,"view","x")]),
    }
    for i,(spelling,result,params) in cl.items():
        r=expr(i); require((r["closure_spelling"],r["ty"]) == (spelling,result),f"fixture closure style/ret {i}")
        # The exact source slice checks every emitted parameter half-open byte range; it
        # does not compute the source coordinates from a second parser.
        got=[(p["name"],p["ty"],p["mode"],src[p["start"]:p["end"]].decode()) for p in r["closure_params"]]
        require(got == params, f"fixture closure params {i}: {got!r}")
    ct = {
        23:("fn",[(19,"view"),(20,"mut"),(21,"move")],22,False,None),
        27:("closure",[(24,"view"),(25,"mut")],26,True,[]),
        30:("closure",[(28,"view")],29,False,None),
        32:("closure",[],31,False,None),
        61:("closure",[(58,"view")],60,False,["a"]),
        65:("closure",[(63,"view")],64,True,None),
        68:("fn",[],None,False,None),
        69:("closure",[],None,False,None),
    }
    for i,(kind,params,ret,forwards,ceiling) in ct.items():
        r=ty(i);want=(kind,params,ret,forwards,ceiling)
        got=(r["kind"],[(p["ty"],p["mode"]) for p in r["callable_params"]],r["ret"],r["forwards_fails"],r["from_clause"])
        require(want == got, f"fixture callable type {i}: {got!r}")
    fs = {2:("none",[]),3:("declared",[6,7]),4:("declared",[10,11]),5:("none",[]),
          6:("declared",[16,17]),7:("none",[]),8:("forwarded",[34]),9:("none",[]),
          11:("forwarded",[]),12:("declared",[]),13:("none",[])}
    for i,want in fs.items():
        r=report["declarations"][i]
        require((r["fails_kind"],r["fails_types"]) == want, f"fixture fails {i}")
    require(report["declarations"][2]["budget_args"] == [{"key":"max_heap_allocs","value":2}], "fixture budget")
    require(expr(98)["types"] == [44] and expr(98)["modes"] == ["view","mut","move","view"], "fixture call arg order/modes")
    require(expr(103)["types"] == [46] and expr(103)["modes"] == ["view"], "fixture dotcall typed trailing arg")
    actual={i:r["kind"] for i,r in enumerate(report["expressions"]) if r["kind"] in NEW_KINDS["expressions"]}
    require(actual == {i:k for i,(k,_) in er.items()}, "fixture exact control denominator")

def real_expected(report, src, relative_id):
    """Hand-checked crosswalk of the pinned real original, not adjusted or staged bodies."""
    expected={
        "src/input/text.blood": {349:("closure",348),379:("tryresult",378),390:("tryresult",389),398:("tryresult",397),503:("tryresult",502)},
        "src/calc/calc_math.blood": {673:("tryresult",672)},
        "src/calc/datetime.blood": {2881:("tryresult",2880)},
        "src/calc/locale.blood": {900:("tryresult",899)},
    }
    known=set(expected)|{
        "src/calc/color.blood","src/calc/color_format.blood","src/calc/color_tests.blood",
        "src/input/text_tests.blood","src/calc/calc.blood","src/calc/calc_tests.blood",
        "src/calc/datetime_calc.blood","src/calc/datetime_zones.blood",
    }
    if relative_id not in known:
        return
    found={r["id"]:(r["kind"],r["children"][0]) for r in report["expressions"]
           if r["kind"] in NEW_KINDS["expressions"]}
    require(found == expected.get(relative_id,{}), "pinned original real control denominator")
    if relative_id == "src/input/text.blood":
        c=report["expressions"][349]
        require(c["closure_spelling"]=="pipe" and c["ty"]==27
            and c["closure_params"]==[{"name":"b","ty":26,"mode":"view","start":3456,"end":3461}],
            "pinned original text closure parameter (must be actual UTF8 span)")
        require(src[3456:3461].decode()=="b: u8", "pinned original text spelling")
    for t in TABLES:
        require(all(r["kind"]!="unsupported" for r in report[t]), f"pinned original remaining syntax unsupported {t}")

def negative_tests(src, old, new, relative_id):
    def must_refuse(mut, name):
        bad=copy.deepcopy(new)
        mut(bad)
        try:
            validate(src,old,bad,relative_id);fixture_expected(src,bad)
        except ValueError:
            return name
        raise ValueError("negative unexpectedly accepted: "+name)
    checks=[
        (lambda r:r["expressions"][43].__setitem__("arms",[]),"missing catch arms"),
        (lambda r:r["expressions"][51].__setitem__("pass_on",False),"lost pass-on"),
        (lambda r:r["expressions"][74]["closure_params"][1].__setitem__("mode","move"),"changed binder"),
        (lambda r:r["expressions"][74]["closure_params"][0].__setitem__("ty",None),"lost written type"),
        (lambda r:r["expressions"][74].__setitem__("children",[74]),"cyclic body"),
        (lambda r:r["expressions"][74].__setitem__("closure_spelling","block"),"wrong literal spelling"),
        (lambda r:r["types"][27].__setitem__("from_clause",None),"missing explicit empty ceiling"),
        (lambda r:r["types"][23]["callable_params"][0].__setitem__("ty",99999),"bad type ID"),
        (lambda r:r["declarations"][3].__setitem__("fails_types",[7,6]),"reordered error IDs"),
        (lambda r:r["declarations"][11].__setitem__("fails_kind","declared"),"lost forwarding"),
        (lambda r:r["expressions"][30].__setitem__("children",[]),"old propagate changed"),
        (lambda r:r["declarations"][2].__setitem__("budget_args",[]),"old budget changed"),
        (lambda r:r["expressions"][74].pop("closure_params"),"missing projected field"),
        (lambda r:r["expressions"][74].__setitem__("id",73),"duplicate ID"),
        (lambda r:r.__setitem__("source_sha256","0"*64),"wrong source digest"),
        (lambda r:r["expressions"][43].__setitem__("start",79),"wrong span"),
    ]
    return [must_refuse(mut,name) for mut,name in checks]

def main():
    p=argparse.ArgumentParser()
    p.add_argument("source",type=Path);p.add_argument("old",type=Path);p.add_argument("new",type=Path)
    p.add_argument("--id",required=True)
    p.add_argument("--fixture",action="store_true")
    p.add_argument("--real-pinned",action="store_true",help="Exact original union12 crosswalk; no staged renumbering")
    a=p.parse_args()
    src=a.source.read_bytes();old=read_json(a.old);new=read_json(a.new)
    result=validate(src,old,new,a.id)
    if a.real_pinned:
        real_expected(new,src,a.id)
        result["real_pinned_crosswalk"]="checked"
    if a.fixture:
        fixture_expected(src,new)
        result["fixture_assertions"]="passed"
        result["negative_refusals"]=negative_tests(src,old,new,a.id)
    print(json.dumps(result,ensure_ascii=False,indent=2,sort_keys=True))
if __name__ == "__main__":
    main()
