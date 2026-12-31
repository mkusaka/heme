"""Correlate a local --export-only run's semantic and syntax records.

Usage after --export-only with --adapter-patch: python3 audit_export.py OUT > audit.json
The result is an observation ledger, **not** a call tree or proof. In
particular a derived impl can have a synthetic compiler anchor. Never use
an anchor as a declaration's original source slice without independent
evidence from the syntax tree. Input digests detect drift, not a malicious
replacement of a trusted run and all of its signatures.
"""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path

from target import check_references, dependency_graph, read_export, wire
from target_closure import TargetError, digest, relative


def declaration_index(surfaces):
    index = defaultdict(list)
    for path, surface in surfaces.items():
        for decl in surface["declarations"]:
            name = decl.get("name")
            ns = decl.get("ns")
            if not name:
                continue
            key = (path, decl.get("kind"), f"{ns}.{name}" if ns else name)
            index[key].append((decl["start"], decl["end"]))
    return index


def anchor_match(edge, index, sources):
    anchor = edge["definition"]
    if anchor is None:
        return "location_unavailable"
    path = anchor["file"]
    if path not in sources:
        return "stdlib_unindexed"
    key = (path, edge["kind"], edge["name"])
    spans = index.get(key, ())
    if not spans:
        return "no_named_syntax_decl"
    if len(spans) != 1:
        return "ambiguous"
    start, end = spans[0]
    if end != anchor["end"]:
        return "span_difference"
    if start == anchor["start"]:
        return "exact"
    if anchor["start"] < start:
        prefix = sources[path][anchor["start"]:start]
        if prefix.strip() and all(not line.strip() or line.lstrip().startswith(b"///")
                                  for line in prefix.splitlines()):
            return "leading_doc_comments"
    return "span_difference"


def audit(out):
    out = out.resolve()
    root = out / "pinned"
    receipt = wire((out / "receipt.json").read_bytes())
    sources = {}
    for path, info in receipt["files"].items():
        path = relative(path)
        file = root / path
        if file.resolve() != file or not file.is_file():
            raise TargetError(f"invalid source path: {path}")
        data = file.read_bytes()
        if digest(data) != info["staged_sha256"]:
            raise TargetError(f"changed source: {path}")
        sources[path] = data
    facts = read_export(out, sources, receipt)
    std = {p.relative_to(root).as_posix(): p.read_bytes()
           for p in (root / "std").rglob("*.blood")}
    refs = {}
    surfaces = {}
    phases = Counter()
    totals = Counter()
    for path, report in facts.items():
        surfaces[path] = wire((out / "native" / path / "syntax.json").read_bytes())
        refs[path] = report["references"]
        anchors = check_references(root, sources, std, refs[path])
        if anchors != receipt["facts"][path]["anchors"]:
            raise TargetError(f"{path}: reference counts differ")
        for field in ("bodies", "calls", "expressions", "references"):
            totals[field] += len(report[field])
            if len(report[field]) != receipt["facts"][path][field]:
                raise TargetError(f"{path}: {field} count differs")
        if report.get("schema_revision")==1:
            totals["conditions"]+=len(report["conditions"])
            if len(report["conditions"])!=receipt["facts"][path].get("conditions"):
                raise TargetError(f"{path}: conditions count differs")
        phases.update(e["phase"] for e in report["expressions"])
    edges = dependency_graph(refs)
    if edges != wire((out / "dependencies.json").read_bytes()):
        raise TargetError("dependency records differ from the original reports")
    index = declaration_index(surfaces)
    reasons = Counter()
    for edge in edges:
        reason = anchor_match(edge, index, sources)
        edge["declaration_match"] = reason
        reasons[reason] += 1
    return {"version": 1, "target": receipt["target"], "revision": receipt["revision"],
            "manifest_sha256": receipt["reused_manifest_sha256"],
            "files": len(sources), "rows": totals, "expression_rows": phases,
            "dependency_edges": len(edges), "declaration_matches": reasons, "edges": edges}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    try:
        print(json.dumps(audit(parser.parse_args().out), indent=2, sort_keys=True))
    except (OSError, ValueError, TypeError, KeyError, TargetError) as exc:
        parser.error(str(exc))
