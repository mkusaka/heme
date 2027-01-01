#!/usr/bin/env python3
"""Inflate the exact retained synthetic fixture facts/Surface and relocate its manifest."""
import argparse
import gzip
from pathlib import Path
from pins import HERE, directory, dump, fresh, h, need, pins, read, sha, verify_manifest, workspace_digest

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    group=parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--workspace", type=Path,
                       help="prepared exact fixture workspace from fixture/prepare-fixture.py")
    group.add_argument("--selected-source-only", action="store_true",
                       help="data-only byte replay; never acceptable to native runner")
    parser.add_argument("--out", type=Path, required=True)
    a = parser.parse_args()
    want = pins("fixture")
    if a.selected_source_only:
        q=fresh(a.out,(HERE,))
        q.mkdir(mode=0o700)
        w=q/"source-slice"
        w.mkdir()
        for row in want["files"]:
            rel=row["relative"]
            source=read(HERE/"fixture"/rel,row["source_sha256"])
            dst=w/rel;dst.parent.mkdir(parents=True,exist_ok=True)
            with dst.open("xb") as f:f.write(source)
    else:
        w = directory(a.workspace)
        need(workspace_digest(w) == want["workspace_sha256"],
             "whole fixture workspace must match historical pinned tree")
        q = fresh(a.out, (w,HERE))
        q.mkdir(mode=0o700)
    m = {k:want[k] for k in ("workspace_sha256","exporter_sha256",
                              "semantic_exporter_sha256","syntax_exporter_sha256")}
    m.update(version=1,workspace_root=str(w),files=[])
    for i,row in enumerate(want["files"]):
        rel = row["relative"]
        r = {"relative": rel, "source": str(w / rel)}
        for k in ("facts","syntax"):
            n = f"{i:02d}-{k}.json"
            compressed = read(HERE / "fixture" / "reports" / (n+".gz"),
                              row[k+"_gzip_sha256"])
            raw = gzip.decompress(compressed)
            need(len(raw) == row[k+"_bytes"] and sha(raw) == row[k+"_sha256"],
                 "exact retained normalized report bytes")
            p = q / n
            with p.open("xb") as f:
                f.write(raw)
            r.update({k:str(p),k+"_sha256":sha(raw)})
        m["files"].append(r)
    path=q/"manifest.json"
    dump(path,m)
    verify_manifest("fixture",path,full_workspace=not a.selected_source_only)
    if a.selected_source_only:
        print("exact historical selected co-inputs, DATA ONLY (no whole workspace):",h(path))
    else:
        print("exact historical fixture manifest and complete workspace:",h(path))

if __name__ == "__main__":
    main()
