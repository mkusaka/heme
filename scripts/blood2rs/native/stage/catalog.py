#!/usr/bin/env python3
"""Compatibility producer and differential replay harness for the Blood stage.

The catalog producer indexes source, not dependency selections. The replay
harness reconstructs Python's old stages and binds each *recorded* compiler
status to its stage hashes before asking the Blood executable to reproduce it.
It never counts replay as a new compiler check.
"""
import argparse
from dataclasses import asdict
import hashlib
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1]))
import bparse
from b2r import dotted, walk
from target_closure import Closure, Target, TargetError, declarations, digest, snapshot, wire


def compact(x):
    return (json.dumps(x, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n").encode()


def write_new(path, x):
    with path.open("xb") as f:
        f.write(compact(x))


def call_sites(path, data):
    """Original direct, AST-indexed callee coordinates (not a text grep)."""
    from bisect import bisect_right
    starts = [0, *(i + 1 for i, b in enumerate(data) if b == 10)]
    try:
        items, _ = bparse.parse_src(data.decode(), strict=True)
        result = {}
        for node in walk(items):
            if node.k != "call" or node.f.k != "dot":
                continue
            name = dotted(node.f)
            if not name:
                continue
            start, end = node.f.start, node.f.end
            line = bisect_right(starts, start)
            column = 1 + start - starts[line - 1]
            result[line, column, start, end, name] = dict(line=line, column=column,
                                                          start=start, end=end, spelling=name)
        return sorted(result.values(), key=lambda x:(x["line"],x["column"],x["spelling"],x["end"])), ""
    except (bparse.SyntaxErr, UnicodeError) as err:
        return [], str(err)


def build_catalog(spec, blobs):
    t = Target.parse(spec)
    manifest_path = t.package + "/package.blood"
    test_files = {p for p,s in t.symbols if s.startswith("test:")}
    # Verify the same pinned blob manifest, even when the real stage will
    # use a deliberately capability-free synthetic package.
    raw_manifest = blobs[manifest_path]
    files = []
    manifests = []
    for path, data in sorted(blobs.items()):
        if path.endswith("/package.blood"):
            manifests.append(dict(path=path, source=data.decode(), original_sha256=digest(data)))
            continue
        ns, ds = [], []
        parse_error = ""
        try:
            ns, ds = declarations(path, data, tests=path in test_files)
        except (bparse.SyntaxErr, UnicodeError) as err:
            parse_error = str(err)
        calls, call_error = call_sites(path, data)
        files.append(dict(path=path, source=data.decode(), original_sha256=digest(data),
                          namespaces=[dict(start=a,end=b) for a,b in ns],
                          declarations=[asdict(d) for d in ds], parse_error=parse_error,
                          call_sites=calls, call_error=call_error,
                          test_indexed=path in test_files))
    return dict(version=1, producer="python-strict-index-v1", spec=spec, files=files, manifests=manifests,
                package_manifest_sha256=digest(raw_manifest))


def reuse_catalog(spec, blobs, old):
    """Reuse immutable parser observations, never old selection decisions."""
    t = Target.parse(spec)
    before = Target.parse(old["spec"])
    if old["version"] != 1 or old["producer"] != "python-strict-index-v1" or (t.revision,t.package)!=(before.revision,before.package):
        raise TargetError("catalog pin/package/producer differs")
    if {p for p,s in t.symbols if s.startswith("test:")} != {p for p,s in before.symbols if s.startswith("test:")}:
        raise TargetError("catalog's test indexing scope differs")
    actual={}
    for row in [*old["files"],*old["manifests"]]:
        path = row["path"]
        data = row["source"].encode()
        if path in actual or digest(data)!=row["original_sha256"]:
            raise TargetError("catalog has duplicate or corrupt blob")
        actual[path]=data
    if actual!=blobs:
        raise TargetError("catalog original committed blobs differ")
    return {**old,"spec":spec}


def bound_transcript(target, blobs, evidence):
    """Recorded replay inputs: bind check records to legacy source-stage hashes.

    Refuse a sequence that fails to reproduce its archived receipt, including
    each added definition, unresolved set, and exact final staged hashes.
    """
    archived = wire((evidence/"receipt.json").read_bytes())
    if archived["revision"] != target.revision or not archived["checked"]:
        raise TargetError("archived evidence revision or checked state mismatch")
    closure = Closure(target, blobs)
    live = []
    for i in range(64):
        check = evidence/f"check-{i}.json"
        raw = check.read_bytes()
        status = wire(raw)
        rc = 0 if status.get("ok") is True else 1  # recorded check-status, not a newly observed exit
        files = closure.manifest()
        live.append(dict(stage_files=[dict(path=p,sha256=v["staged_sha256"]) for p,v in sorted(files.items())],
                         check_sha256=digest(raw), check_json=raw.decode()))
        from target import checked_package
        expected = target.namespace if target.full_package else target.namespace.split(".")[0]
        if checked_package(status, rc, expected):
            closure.verify_test_selection()
            if files != archived["files"] or closure.history != archived["rounds"]:
                raise TargetError("archived receipt differs from reconstructed Python fixpoint")
            return dict(version=1, origin="archived-official-check", rounds=live), closure
        if not closure.include_requested(status["diagnostics"]):
            raise TargetError("recorded check does not make progress")
    raise TargetError("recorded stage exceeded 64 rounds")


def normalize_compare(report, closure):
    if report["version"] != 1 or report["origin"] != "archived-official-check" or report["checked_live"]:
        raise TargetError("unexpected replay status")
    if not report["reproduced_final_check"] or report["rounds"] != closure.history:
        raise TargetError("Blood and Python dependency decisions differ")
    actual = {}
    for row in report["files"]:
        path = row["path"]
        if path in actual:
            raise TargetError("duplicate staged output path")
        manifest = {k:row[k] for k in ("root","original_sha256","staged_sha256","bytes","declarations")}
        if digest(row["source"].encode()) != manifest["staged_sha256"]:
            raise TargetError("output hash mismatch")
        if row["source"].encode() != closure.sources()[path]:
            raise TargetError(f"stage bytes differ: {path}")
        actual[path] = manifest
    if actual != closure.manifest():
        raise TargetError("staged path/hash/span manifest differs")
    if report.get("test_selection",{}) != closure.test_selection():
        raise TargetError("test selection differs")
    return dict(files=len(actual), added_declarations=len(closure.selected-closure.entries),
                rounds=len(closure.history), byte_identical=True,
                selected_tests=sum(len(v["selected"]) for v in closure.test_selection().values()),
                unselected_tests=sum(len(v["unselected"]) for v in closure.test_selection().values()))


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--repo", required=True, type=Path)
    ap.add_argument("--spec", required=True, type=Path)
    ap.add_argument("--out", required=True, type=Path)
    ap.add_argument("--evidence", type=Path, help="archived official check & receipt directory")
    ap.add_argument("--reuse-catalog",type=Path,help="trusted prior index with identical pinned blobs/test-index scope")
    ap.add_argument("--stage-exe", type=Path, help="Blood executable for byte-for-byte comparison")
    args = ap.parse_args()
    spec = wire(args.spec.read_bytes())
    target = Target.parse(spec)
    blobs = snapshot(args.repo, target.revision, target.package)
    args.out.mkdir(parents=True, exist_ok=False)
    catalog = (reuse_catalog(spec,blobs,wire(args.reuse_catalog.read_bytes())) if args.reuse_catalog else build_catalog(spec,blobs))
    cp = args.out/"catalog.json"
    write_new(cp,catalog)
    if args.evidence is None:
        return 0
    transcript, old = bound_transcript(target, blobs, args.evidence)
    tp = args.out/"transcript.json"
    write_new(tp,transcript)
    if args.stage_exe is None:
        return 0
    rp = args.out/"report.json"
    cmd = [str(args.stage_exe.resolve()), "--replay", str(cp.resolve()), digest(cp.read_bytes()),
           str(tp.resolve()), digest(tp.read_bytes()), str(rp.resolve())]
    with (args.out/"replay.stdout").open("xb") as stdout,(args.out/"replay.stderr").open("xb") as stderr:
        subprocess.run(cmd,stdout=stdout,stderr=stderr,check=True)
    result=normalize_compare(wire(rp.read_bytes()),old)
    result.update(revision=target.revision,catalog_sha256=digest(cp.read_bytes()),
                  transcript_sha256=digest(tp.read_bytes()),report_sha256=digest(rp.read_bytes()),
                  executable_sha256=digest(args.stage_exe.read_bytes()))
    write_new(args.out/"comparison.json",result)
    print(json.dumps(result,sort_keys=True))
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (TargetError, OSError, ValueError, subprocess.SubprocessError) as err:
        print(err,file=sys.stderr)
        raise SystemExit(2)

