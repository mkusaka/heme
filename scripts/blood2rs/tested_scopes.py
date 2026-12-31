#!/usr/bin/env python3
"""Reproduce a nonoverlapping Switchblade acceptance set. Only --verify executes tests."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys

from acceptance import fresh
from scope_report import summarize
from target import HERE, REPO, save
from target_closure import TargetError, wire

MERGED = ("matcher", "calc", "color", "datetime", "convert")
LEAVES = ("spring", "handoff", "render-plan", "doc", "authority")


def plan(a):
    def target(name):
        return HERE / "targets" / f"switchblade-{name}.json"

    revision = wire(target("app").read_bytes())["revision"]
    if any(wire(target(n).read_bytes())["revision"] != revision for n in (*MERGED, *LEAVES)):
        raise TargetError("inconsistent target revisions")
    common = ["--source", a.source, "--compiler", a.compiler, "--blood", a.blood]
    merged = [flag for n in MERGED for flag in ("--target", target(n))]
    leaves = [flag for n in LEAVES for flag in ("--slice", n)]
    graph = ["--root-package", "plugin.host", "--revision", revision,
             "--cargo-target-dir", a.out / "cargo-target"]
    cache = ["--cache", a.out / "features/parser-cache"]
    commands = {
        "features": ("acceptance.py", leaves),
        "combined": ("target_combine.py", [*merged, *cache, "--verify"]),
        "graph": ("package_graph.py", [*graph, *cache, "--verify", "--release"]),
    }
    return {
        name: list(map(str, [sys.executable, "-B", HERE / entry, *common, "--out", a.out / name, *flags]))
        for name, (entry, flags) in commands.items()
    }


def collect(out):
    runs = [out / "features" / n for n in LEAVES] + [out / "combined/run", out / "graph"]
    report = summarize(runs)
    if (report["repeated_executions"] or report["paired_executions"] != report["distinct_original_tests"]
            or [r["profile"] for r in report["runs"]] != ["dev"] * (len(LEAVES) + 1) + ["release"]):
        raise TargetError("unexpected coverage overlap or profile mismatch")
    return report


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("source", "compiler", "blood", "out"):
        p.add_argument("--" + key, type=lambda v: Path(v).resolve(), required=True)
    p.add_argument("--verify", action="store_true", help="run all trusted native and Rust tests")
    a = p.parse_args()
    try:
        jobs = plan(a)
        if not a.verify:
            print(json.dumps(jobs, indent=2))
            return
        out = fresh(a.out, (a.source, a.blood, REPO))
        out.mkdir(parents=True)
        env = dict(os.environ, CARGO_TARGET_DIR=str(out / "cargo-target"), B2R_JOBS="1", CARGO_BUILD_JOBS="1")
        summary = {"status": "incomplete", "completed": [], "scope": "selected targets; not the full application"}
        for name, command in jobs.items():
            summary["current"] = name
            save(out / "summary.json", summary)
            with (out / (name + ".log")).open("wb") as log:
                result = subprocess.run(command, cwd=REPO, env=env, stdout=log, stderr=subprocess.STDOUT)
            if result.returncode:
                raise TargetError(f"{name} failed: see {out / (name + '.log')}")
            summary["completed"].append(name)
        summary.update(current=None, report=collect(out), status="selected-scopes-verified")
        save(out / "summary.json", summary)
        print(out / "summary.json")
    except (TargetError, OSError, KeyError, TypeError, ValueError) as exc:
        p.exit(1, f"acceptance refused: {exc}\n")


if __name__ == "__main__":
    main()
