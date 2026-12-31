#!/usr/bin/env python3
"""Check the five pinned Rational calls and same-graph owner-drop witnesses."""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path

PIN = "c3b7430d145ebedb7248e0b92a86780d14c8c211"
FILE = "apps/bbench/baseline.blood"
RATIONAL = "rational.Rational"
CONTRACTS = {
    "parse": ("rational.Rational.parse(s)", ("str",), RATIONAL),
    "mul_i64": ("c.mul_i64(100)", (RATIONAL, "i64"), RATIONAL),
    "gt": ("c.mul_i64(100).gt(b.mul(p.add_i64(100)))", (RATIONAL, RATIONAL), "bool"),
    "mul": ("b.mul(p.add_i64(100))", (RATIONAL, RATIONAL), RATIONAL),
    "add_i64": ("p.add_i64(100)", (RATIONAL, "i64"), RATIONAL),
}


def require(condition, message):
    if not condition:
        raise SystemExit(f"Compiler facts: {message}")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("facts", type=Path)
    parser.add_argument("blood", type=Path)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--exporter", type=Path, help="verify the actual reader executable digest")
    mode.add_argument("--recorded-exporter-sha256", help="recorded evidence only; executable is absent")
    args = parser.parse_args()
    root = args.blood.resolve()
    git_root = subprocess.check_output(["git", "-C", str(root), "rev-parse", "--show-toplevel"], text=True).strip()
    require(Path(git_root).resolve() == root, "Blood checkout root required")
    revision = subprocess.check_output(["git", "-C", str(root), "rev-parse", "HEAD"], text=True).strip()
    require(revision == PIN, "Blood checkout must match the pinned revision")
    require(not subprocess.check_output(["git", "-C", str(root), "status", "--porcelain",
                                         "--untracked-files=all"]),
            "use a clean pinned Blood checkout")
    report = json.loads(args.facts.read_bytes())
    source = (root / FILE).read_bytes()
    patch = Path(__file__).with_name("compiler.patch")
    require(report["version"] == 1 and report["compiler_sha"] == PIN, "wrong version or source revision")
    require(report["source_sha256"] == hashlib.sha256(source).hexdigest(), "source hash mismatch")
    require(report["adapter_patch_sha256"] == digest(patch), "patch hash mismatch")
    if args.exporter is not None:
        require(report["exporter_sha256"] == digest(args.exporter), "exporter hash mismatch")
    else:
        recorded = args.recorded_exporter_sha256
        require(len(recorded) == 64 and all(c in "0123456789abcdef" for c in recorded),
                "invalid recorded executable digest")
        require(report["exporter_sha256"] == recorded, "recorded exporter hash mismatch")
        print("Recorded evidence only; executable bytes not verified.")

    want = CONTRACTS.copy()
    drops = {(body["caller"], drop["place"], drop["at"])
             for body in report["bodies"] for drop in body["drops"]}
    require(len({body["caller"] for body in report["bodies"]}) == len(report["bodies"]),
            "duplicate body")
    rows = [row for row in report["calls"] if row["callee"].startswith(RATIONAL + ".")]
    local_count = 0
    for row in rows:
        name = row["callee"].rsplit(".", 1)[1]
        require(name in want, f"unexpected or duplicate call: {name}")
        span, params, result = want.pop(name)
        caller = "bbench.shortest_rational" if name == "parse" else "bbench.exceeds_regression_pct"
        start, end = row["start"], row["end"]
        require(row["file"] == FILE and row["caller"] == caller
                and type(start) is int and type(end) is int and 0 <= start < end <= len(source)
                and source[start:end].decode("utf-8") == span,
                f"{name}: caller or span mismatch")
        require(row["result"] == result and tuple(arg["ty"] for arg in row["args"]) == params,
                f"{name}: argument or return type mismatch")
        require(sorted(row["fails"]) == (["std.DivByZero", "std.Malformed"] if name == "parse" else []),
                f"{name}: failure set mismatch")
        for arg in row["args"]:
            require(arg["mode"] == "view" and arg["changes"] == 0
                    and arg["transient"] is True and arg["lent"] is False,
                    f"{name}: expected a non-escaping read-only argument")
            place = arg["place"]
            if place is not None:
                require(type(place) is int and arg["release"] == "read"
                        and (row["caller"], place, f"after:{row['op']}") in drops,
                        f"{name}: local owner drop missing")
                local_count += 1
            else:
                require(arg["release"] is None, f"{name}: expected no use-site release")
    require(not want and len(rows) == 5 and local_count == 4, "incomplete call/drop evidence")
    print(f"Verified Rational calls: {len(rows)}; matching local owner drops: {local_count}")


if __name__ == "__main__":
    main()
