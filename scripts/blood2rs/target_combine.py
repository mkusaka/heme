#!/usr/bin/env python3
"""Translate trusted same-package target specifications together, not as separate crates."""
import argparse
from collections import defaultdict
import json
from pathlib import Path
import subprocess
import sys

import bparse
from target import HERE, REPO, save
from target_closure import Closure, Target, TargetError, declarations, digest, snapshot, wire


def combine(blobs):
    """Keep exact roots, independent of invocation order. Never widen a test allowlist."""
    members = {}
    roots = set()
    groups = defaultdict(set)
    pins = set()
    for raw in blobs:
        spec = wire(raw)
        target = Target.parse(spec)
        if target.full_package or target.name in members:
            raise TargetError("provide distinct named slices, not @package or duplicate targets")
        members[target.name] = dict(spec_sha256=digest(raw), roots=sorted(spec["roots"]))
        pins.add((target.revision, target.package, target.namespace))
        roots.update(spec["roots"])
        selected = defaultdict(set)
        for path, symbol in target.symbols:
            if symbol.startswith("test:"):
                selected[path].add(symbol)
        for path, names in selected.items():
            groups[path].add(frozenset(names))
    if len(members) < 2 or len(pins) != 1:
        raise TargetError("require two or more slices of the same revision, package and namespace")
    if any(len(sets) != 1 for sets in groups.values()):
        raise TargetError("different named test selections in the same file")
    revision, package, namespace = pins.pop()
    spec = dict(revision=revision, package=package, namespace=namespace, roots=sorted(roots))
    spec["name"] = "combined-" + digest(json.dumps(spec, sort_keys=True).encode())[:16]
    Target.parse(spec)  # rejects whole-file + partial overlaps, including named tests
    return spec, members


def index_tests(spec, members, files):
    """Discover tests from pinned source, before invoking the compiler or executing any code."""
    closure = Closure(Target.parse(spec), files)
    closure.verify_test_selection()
    owners = defaultdict(set)
    for name, member in members.items():
        for root in member["roots"]:
            owners[root].add(name)
    cases = {}
    for path, data in sorted(closure.sources().items()):
        tests = [d for d in declarations(path, data, tests=True)[1] if d.kind == "test"]
        for test in tests:
            blood = (test.namespace + "." if test.namespace else "") + test.name
            key = path, blood
            if key in cases or files[path][test.start:test.end] != data[test.start:test.end]:
                raise TargetError(f"ambiguous or edited test: {key}")
            selector = path.removeprefix(spec["package"] + "/")
            if path not in closure.roots:
                selector += "::test:" + test.name
            names = sorted(owners[selector])
            if not names:
                raise TargetError(f"test outside member roots: {key}")
            cases[key] = dict(source=path, blood=blood, start=test.start, end=test.end,
                              original_sha256=digest(files[path]), members=names)
    return list(cases.values())


def verify_receipt(root, summary, args):
    """Compare the resulting single crate to the original test declarations, not to a sum."""
    raw = (root / "receipt.json").read_bytes()
    row = wire(raw)
    goal = "checked" if args.stage_only else "tested" if args.verify else "translated"
    if (row.get("status") != goal or row.get("checked") is not True
            or any(row.get(k) != summary[k] for k in ("spec_sha256", "target", "revision", "package"))):
        raise TargetError("target did not finish the requested combined scope")
    summary["receipt_sha256"] = digest(raw)
    if any(row["files"][t["source"]]["original_sha256"] != t["original_sha256"]
           for t in summary["tests"]):
        raise TargetError("checked sources differ from pinned test inputs")
    if not args.stage_only:
        tests = row["tests"]
        fields = ("source", "blood", "start", "end")

        def ids(cases):
            return sorted(tuple(c[f] for f in fields) for c in cases)

        if ids(tests) != ids(summary["tests"]):
            raise TargetError("translated tests differ from the pinned union")
    if args.verify:
        from scope_report import summarize
        result = summarize([root])
        expected = "release" if args.release else "dev"
        if result["distinct_original_tests"] != len(summary["tests"]) or set(result["profiles"]) != {expected}:
            raise TargetError("unverified test union or unexpected profile")
        summary["paired"] = result
    summary["status"] = goal


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for option in ("source", "blood", "compiler", "out"):
        p.add_argument("--" + option, type=Path, required=True)
    p.add_argument("--target", type=Path, action="append", required=True,
                   help="repeat for each slice (at least two)")
    p.add_argument("--cache", type=Path, help="trusted target.py parser cache")
    mode = p.add_mutually_exclusive_group()
    mode.add_argument("--stage-only", action="store_true")
    mode.add_argument("--verify", action="store_true", help="execute trusted combined tests")
    p.add_argument("--release", action="store_true")
    a = p.parse_args()
    if a.release and not a.verify:
        p.error("--release requires --verify")
    out = a.out.resolve()
    if out.exists() or any(out.is_relative_to(r.resolve()) for r in (REPO, a.source, a.blood)):
        p.error("choose a fresh output directory outside the repositories")
    out.mkdir(parents=True)
    summary = {"status": "incomplete"}
    try:
        spec, members = combine(t.read_bytes() for t in a.target)
        combined = out / "combined-target.json"
        save(combined, spec)
        summary.update(members=members, revision=spec["revision"], target=spec["name"],
                       package=spec["package"], spec_sha256=digest(combined.read_bytes()))
        tests = index_tests(spec, members, snapshot(a.source, spec["revision"], spec["package"]))
        for name, member in members.items():
            member["test_count"] = sum(name in t["members"] for t in tests)
        if a.verify and not tests:
            raise TargetError("no original tests selected")
        summary.update(tests=tests, distinct_test_count=len(tests),
                       memberships=sum(len(t["members"]) for t in tests))
        save(out / "combination.json", summary)
        run = out / "run"
        cmd = [sys.executable, "-B", str(HERE / "target.py"), "--target", str(combined),
               "--source", str(a.source), "--blood", str(a.blood), "--compiler", str(a.compiler),
               "--out", str(run)]
        if a.cache:
            cmd += ["--cache", str(a.cache)]
        cmd += [flag for flag, use in (("--verify", a.verify), ("--stage-only", a.stage_only),
                                       ("--release", a.release)) if use]
        subprocess.run(cmd, check=True)
        verify_receipt(run, summary, a)
        detail = "paired tests passed" if a.verify else "original tests selected; tests not run"
        print(summary["status"], len(tests), detail, "in one combined target:", out)
    except (TargetError, bparse.SyntaxErr, subprocess.CalledProcessError,
            OSError, TypeError, KeyError, ValueError) as exc:
        summary["error"] = str(exc)
        p.exit(1, f"combined target refused: {exc}\n")
    finally:
        save(out / "combination.json", summary)


if __name__ == "__main__":
    main()
