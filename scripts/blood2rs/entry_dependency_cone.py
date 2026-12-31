"""Deterministic forward reachability from *observed compiler references*.

A file not yet read is a frontier, not an inferred definition. A checked
body is not a Rust implementation. External runtime/host/callback and
unknown binding routes remain explicit. No text-search fallback.
"""
from collections import Counter, defaultdict, deque
import json

import bparse
from target_closure import TargetError


def source_anchor_matches(data, a, b, c, d):
    """Same original end; only leading doc/comment/whitespace drift allowed."""
    if any(type(x) is not int for x in (a,b,c,d)) or not (
            0<=a<b<=len(data) and 0<=c<d<=len(data) and b==d):
        return False
    if a==c:return True
    try:
        text=data[min(a,c):max(a,c)].decode()
        return all(t.k=="eof" for t in bparse.lex(text))
    except (bparse.SyntaxErr,UnicodeError):
        return False


def observation_identity(report, data, name, start, end, syntax=None):
    """Never collapse a file-private name or generated declaration by spelling alone."""
    rows=[r for r in report["declarations"] if r.get("caller")==name and
          source_anchor_matches(data,start,end,r.get("start"),r.get("end"))]
    identities={(r["start"],r["end"],r.get("kind")) for r in rows}
    if not identities and syntax is not None:
        # An actual compiler definition reference can name a source-only
        # type contract for which this semantic reader did not emit a
        # declaration row. The same canonical Surface item and exact
        # original byte anchor identify the contract, not its semantics.
        kinds=("struct","enum","alias","trait","service","layer","bundle")
        def matches(table):
            return [r for r in table if r.get("canonical")==name and r.get("kind") in kinds and
                    source_anchor_matches(data,start,end,r.get("start"),r.get("end"))]
        rows=matches(syntax["declarations"])
        projection="surface"
        if not rows and "stage_declarations" in syntax:
            rows=matches(syntax["stage_declarations"])
            projection="compiler-catalog"
        if len(rows)==1:
            row=rows[0]
            return {"file":report["source_file"],"name":name,"start":row["start"],"end":row["end"],
                    "kind":row["kind"],"body":None,"phases":{},"complete_access":False,
                    "contract_source_anchor_only":True,"contract_source_projection":projection}
        return None
    if len(identities)!=1:return None
    a,b,kind=next(iter(identities))
    # A service layer/impl can have one source definition with multiple
    # operation bodies (caller#cfg, caller#op:N). Preserve the actual IDs and
    # phase counts. The older caller-keyed CheckedBody table cannot prove
    # complete ownership of multiple operation bodies, so never merge them.
    by_body=defaultdict(list)
    for row in rows:
        body=row.get("body")
        if not isinstance(body,str) or not body:return None
        by_body[body].append(row)
    summaries=[]
    for body,items in sorted(by_body.items()):
        phases=Counter(r.get("phase") for r in items)
        if phases["typed"]!=1 or phases["checked"]>1 or set(phases)-{"typed","checked"}:
            return None
        summaries.append({"body":body,"phases":dict(phases),
                         "op_count":max((r.get("op_count",0) for r in items),default=0)})
    checked=[r for r in report["checked_bodies"] if r.get("caller")==name]
    only_body=summaries[0]["body"] if len(summaries)==1 else None
    access=[r for r in report.get("access_body_kinds",[]) if r.get("caller")==name and r.get("body")==only_body]
    complete=(only_body is not None and len(checked)==1 and bool(access) and all(
        r.get("identity_match") is True and r.get("facts_complete") is True for r in access))
    return {"file":report["source_file"],"name":name,"start":a,"end":b,"kind":kind,
            "body":only_body,"body_projections":summaries,"phases":dict(Counter(r.get("phase") for r in rows)),
            "complete_access":complete,"caller_only_ownership_unjoined":len(summaries)>1}


def plan(entry, files, facts, edges, syntax=None):
    """Return pending original source files and all known boundary/refusal routes."""
    by_caller=defaultdict(list)
    for r in edges:
        ref=r["reference"]
        by_caller[(ref["request_file"],ref["caller"])].append(r)
    queue=deque([(entry["file"],entry["name"],entry["start"],entry["end"],0)])
    observed={};frontier=defaultdict(set);paths=[];unresolved=[];boundaries=[];call_only=[]
    while queue:
        file,name,a,b,depth=queue.popleft()
        if file not in files:
            raise TargetError(f"application anchor outside original source: {file}")
        if file not in facts:
            frontier[file].add((name,a,b,depth));continue
        report=facts[file]
        identity=observation_identity(report,files[file],name,a,b,(syntax or {}).get(file))
        if identity is None:
            missing={"file":file,"name":name,"start":a,"end":b,
                     "reason":"no unique exact original compiler declaration"}
            if missing not in unresolved:unresolved.append(missing)
            continue
        key=(file,name,identity["start"],identity["end"])
        if key in observed:continue
        identity["depth"]=depth
        observed[key]=identity
        refs=by_caller[(file,name)]
        seen_names={r["reference"]["name"] for r in refs}
        for call in report["calls"]:
            if call.get("caller")==name and call.get("callee") not in seen_names:
                # A materialized call is not necessarily a static source binding.
                # Preserve its actual record, never look up by short name.
                call_only.append({"source":file,"caller":name,"call":call,
                                  "reason":"checked call lacks observed definition-reference identity"})
        for row in refs:
            ref=row["reference"]
            edge={"from":identity,"to":ref,"occurrences":row["occurrences"]}
            paths.append(edge)
            cls=ref["source_class"]
            if cls=="application":
                queue.append((ref["file"],ref["name"],ref["start"],ref["end"],depth+1))
            elif cls in ("std","locked"):
                boundaries.append(edge)
            elif cls=="unavailable":
                unresolved.append({"file":file,"name":name,"reference":ref,
                                   "reason":"compiler definition location unavailable"})
            else:
                raise TargetError(f"unknown compiler reference class: {cls}")
    nodes=list(observed.values())
    typed_only=[r for r in nodes if not r["complete_access"] and
                (r["kind"] in ("fn","const","impl") or any(
                     body["op_count"]>0 for body in r.get("body_projections",[])))]
    contract_only=[r for r in nodes if r.get("contract_source_anchor_only")]
    ws={"scope":"actual forward compiler-reference observation only; not translation or proof of complete runtime reachability",
        "entry":entry,"observed_declarations":nodes,
        "pending_application_files":[{"file":p,"min_depth":min(x[3] for x in targets),
                 "targets":[{"name":n,"start":a,"end":b,"depth":depth}
                 for n,a,b,depth in sorted(targets)]} for p,targets in
                 sorted(frontier.items(),key=lambda row:(min(x[3] for x in row[1]),row[0]))],
        "edges":paths,"external_runtime_boundaries":boundaries,
        "unresolved":unresolved,"calls_without_definition_reference":call_only,
        "bodies_without_complete_access":typed_only,"contracts_without_semantic_projection":contract_only,
        "counts":{"observed":len(nodes),"observed_files":len({r["file"] for r in nodes}),
                  "frontier_files":len(frontier),"external_boundaries":len(boundaries),
                  "unresolved":len(unresolved),"calls_without_definition_reference":len(call_only),
                  "bodies_without_complete_access":len(typed_only),"contracts_without_semantic_projection":len(contract_only)}}
    ws["application_reference_frontier_closed"]=not (frontier or unresolved or call_only or typed_only or contract_only)
    ws["rust_ready"]=False
    return ws
