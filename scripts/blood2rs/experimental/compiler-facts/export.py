#!/usr/bin/env python3
"""Run the isolated Blood facts reader against a fresh, offline source workspace."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

PIN = "c3b7430d145ebedb7248e0b92a86780d14c8c211"
DEFAULT_FILE = "apps/bbench/baseline.blood"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--blood", type=Path, required=True)
    parser.add_argument("--exporter", type=Path, required=True)
    parser.add_argument("--file", default=DEFAULT_FILE)
    args = parser.parse_args()
    root = args.blood.resolve()
    git_root = subprocess.check_output(
        ["git", "-C", str(root), "rev-parse", "--show-toplevel"], text=True
    ).strip()
    if Path(git_root).resolve() != root:
        parser.error("--blood must be the upstream checkout root")
    revision = subprocess.check_output(
        ["git", "-C", str(root), "rev-parse", "HEAD"], text=True
    ).strip()
    if revision != PIN:
        parser.error(f"expected Blood {PIN}, found {revision}")
    members = ("std", "pkg/binfmt", "pkg/rational", "apps/bbench")
    dirty = subprocess.check_output(["git", "-C", str(root), "status", "--porcelain",
                                     "--untracked-files=all", "--", "workspace.blood", *members])
    if dirty:
        parser.error("Blood source workspace has local changes under the input packages")
    relative = Path(args.file)
    if relative.is_absolute() or ".." in relative.parts:
        parser.error("file must be relative to the Blood checkout")
    with tempfile.TemporaryDirectory(prefix="blood2rs-facts-") as work:
        work = Path(work)
        checkout = work / "src"
        checkout.mkdir()
        with subprocess.Popen(["git", "-C", str(root), "archive", PIN, *members],
                              stdout=subprocess.PIPE) as archive:
            subprocess.run(["tar", "-x", "-C", str(checkout)], stdin=archive.stdout, check=True)
            if archive.wait() != 0:
                raise SystemExit("cannot materialize the pinned Blood files")
        (checkout / "workspace.blood").write_text(
            'Workspace { members: ["std", "pkg/**", "apps/*"] }\n'
        )
        subprocess.run(["git", "init", "-q", str(checkout)], check=True)
        if not (checkout / relative).is_file() or relative.suffix != ".blood":
            parser.error("expected a .blood source below the staged packages")
        source = (checkout / relative).read_bytes()
        result = subprocess.run(
            [str(args.exporter.resolve()), str(checkout), str(work / "db"), str(relative)],
            check=True, text=True, stdout=subprocess.PIPE, cwd=checkout,
            env={**os.environ, "BLOOD_CACHE_DIR": str(work / "cache"), "BLOOD_STD_STORE": "0",
                 "BLOOD_JOBS": "1", "BLOOD_THREADS": "1", "BLOOD_QUERY_CACHE_MB": "256"},
        )
        report = json.loads(result.stdout)
    if report.get("version") != 1 or not report.get("calls"):
        raise SystemExit("no compiler calls exported")
    seen = set()
    for row in report["calls"]:
        key = (row["file"], row["start"], row["end"])
        if row["file"] != str(relative) or not 0 <= row["start"] < row["end"] <= len(source):
            raise SystemExit(f"invalid source span: {key}")
        if key in seen:
            raise SystemExit(f"ambiguous source span: {key}")
        seen.add(key)
        source[row["start"]:row["end"]].decode()
    report["compiler_sha"] = revision
    patch = Path(__file__).with_name("compiler.patch")
    report["adapter_patch_sha256"] = hashlib.sha256(patch.read_bytes()).hexdigest()
    report["exporter_sha256"] = hashlib.sha256(args.exporter.read_bytes()).hexdigest()
    report["source_sha256"] = hashlib.sha256(source).hexdigest()
    report["calls"].sort(key=lambda item: (item["start"], item["end"]))
    report["bodies"].sort(key=lambda item: item["caller"])
    print(json.dumps(report, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
