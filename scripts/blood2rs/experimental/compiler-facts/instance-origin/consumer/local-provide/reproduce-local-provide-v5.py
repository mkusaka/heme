#!/usr/bin/env python3
"""Portable exact-source preparation and receipt checks for the narrow v5 fixture.

This helper never invokes a compiler or executes a test. Fresh actual tool
commands are documented separately. Exact measured-output fingerprints are
a deliberately strict reproduction gate, not a general proof verifier.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess

PIN = "c3b7430d145ebedb7248e0b92a86780d14c8c211"
ROOT, SERVICE, LAYER = "app.main", "app.Counter", "app.One"
TEST = "app.explicit stateless local provider returns scalar"
FILES = ["app/provide.blood", "app/provide_tests.blood"]
FIXTURE = {
    "app/package.blood": b'Package { name: "app", version: "0.1.0" }\n',
    "app/provide.blood": b"namespace app;\n\npub service Counter { fn get() -> u64 }\npub layer One: Counter { fn get() -> u64 { 1u64 } }\n\npub fn main() -> u64 {\n    provide { One } { Counter.get() }\n}\n",
    "app/provide_tests.blood": b'namespace app;\n\ntest "explicit stateless local provider returns scalar" {\n    assert main() == 1u64\n}\n',
    "workspace.blood": b'Workspace { toolchain: "0.0.28", members: ["app", "std"] }\n',
}
PINS = {
    "stock-blood": "988ce52183d0709b86602a9cc49d8a83282b25a636c196c384806868568cba10",
    "reader": "164e0f38f9b90f168b64cf16d4094498152c5c505faaa91519d6f6968bb584af",
    "syntax-reader": "bc3541f7aabf433be00bdba9afefcc778f67ce99bd2c376ae1fc4eb58b7e770b",
    "emitter": "0f0a7a582be7e6cf4e597d358c91ec2a4aaeb6dfa135230da9cea7f95ced1bbf",
    "rustc": "4b5fa0c9e8728ad557ac46724cfeee63b8e5849dd3c3e93f9f21ff32967730df",
    "clang": "0a3c55936ac43954fbe4914e6e73b577ca9e35e75d89ef13d3e28c187f41ca1a",
    "mold": "1b32f316229b0dc8af1a46c2116370dfada02db6d6cfa34413e9e2200fbaa192",
    "llvm": "3523f50f635d2a1ea47518a392451f2854b92823ceaf1345fb806099dd1a3b8a",
}
RAW = {
    "normal": "07843287be49a97db71788f37007ceb41c418358d0f403710d4574836d301138",
    "closed": "db55627412d80523ed57d3bbf67322aa8a4a33dd8f1be65c9c60e87401e185be",
    "provider-syntax": "89773f457c851e09066ecef2e71adf9ba91ed6ee62bc10ed5c3db8e932e4ac2f",
    "test-syntax": "797e15b41be2984f52b4774c2d9eeb56032d3aa8ac8ba453c1330fe0affeb02d",
}
WORKSPACE = "6f0ede81be53a915e7579d74922f970bce6c886eb6fb78e3bd4c932f2d5b8b7e"
STD = "b60123d34de18777a73e9a5a02286b14bcb7f9bc2d7d580e0ae13c150bfccf68"
TREE = "b52acdf145e99cb126243bd3e04e3695435e09b2"
ROOT_RUST = "e0ef0d8cc2deb60c4de087eb5ac21976c928ec642681a063288559e6d81c5888"
TEST_RUST = "0cbc3a635e0f2c0d2a506f25ab63b0bac6a7abca1b4ccac44faa2b22b808f290"


def need(ok, reason):
    if not ok:
        raise ValueError(reason)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def digest(path):
    path = Path(path)
    need(path.is_file() and not path.is_symlink(), "regular file required")
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def canonical(rows):
    return sha(json.dumps(rows, sort_keys=True, separators=(",", ":"), ensure_ascii=True).encode())


def git(root, *args):
    return subprocess.check_output(
        ["git", "-C", str(root), *args],
        env={**os.environ, "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": os.devnull,
             "GIT_NO_REPLACE_OBJECTS": "1", "GIT_NO_LAZY_FETCH": "1",
             "GIT_ALLOW_PROTOCOL": "file", "GIT_TERMINAL_PROMPT": "0",
             "GIT_AUTHOR_NAME": "fixture", "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
             "GIT_COMMITTER_NAME": "fixture", "GIT_COMMITTER_EMAIL": "fixture@example.invalid"},
    )


def safe_rel(p):
    q = PurePosixPath(p)
    return q.as_posix() == p and not q.is_absolute() and all(x not in ("", ".", "..") and x.isascii() for x in q.parts)


def read_workspace(work):
    work = work.resolve(strict=True)
    m = {}
    for path in work.rglob("*"):
        rel = path.relative_to(work).as_posix()
        if rel.split("/")[0] in (".git", ".blood", "__pycache__"):
            continue
        need(not path.is_symlink() and safe_rel(rel), "unsafe staged path")
        if path.is_file() and (path.suffix == ".blood" or path.name == "package.lock"):
            m[rel] = digest(path)
    need(len(m) == 685 and canonical(m) == WORKSPACE, "exact staged workspace source set differs")
    need(canonical({p[4:]: h for p, h in m.items() if p.startswith("std/")}) == STD, "exact std source manifest differs")
    need(all((work / p).read_bytes() == b for p, b in FIXTURE.items()), "authored fixture bytes changed")
    return m


def prepare(a):
    source = a.blood_source.resolve(strict=True)
    need(git(source, "rev-parse", "HEAD").decode().strip() == PIN, "exact pinned Blood checkout required")
    out = a.out.absolute()
    need(not out.exists() and source not in out.parents, "fresh output outside source")
    out.mkdir()
    work = out / "pinned"
    work.mkdir()
    rows = git(source, "ls-tree", "-r", "-z", PIN, "--", "std")
    n = 0
    for entry in rows.split(b"\0"):
        if not entry:
            continue
        meta, name = entry.split(b"\t", 1)
        rel = name.decode("ascii")
        if not rel.endswith(".blood"):
            continue
        mode, kind, oid = meta.decode("ascii").split()
        need(safe_rel(rel) and rel.startswith("std/") and mode in ("100644", "100755") and kind == "blob", "unsafe committed std source")
        dest = work / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        with dest.open("xb") as f:
            f.write(git(source, "cat-file", "blob", oid))
        dest.chmod(0o755 if mode == "100755" else 0o644)
        n += 1
    need(n == 681, "pinned std source count differs")
    for rel, b in FIXTURE.items():
        dest = work / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        with dest.open("xb") as f:
            f.write(b)
        dest.chmod(0o644)
    m = read_workspace(work)
    git(work, "init", "-q")
    git(work, "add", ".")
    need(git(work, "write-tree").decode().strip() == TREE, "exact committed source tree differs")
    git(work, "commit", "-qm", "exact pure local provider fixture")
    (out / "source.json").write_text(json.dumps({"blood_pin": PIN, "workspace_sha256": WORKSPACE, "tree": TREE, "source_files": m, "compiler_executed": False}, indent=2) + "\n")
    print("Prepared exact 685-file source workspace", WORKSPACE)


def pin_tools(a):
    for name, want in PINS.items():
        path = getattr(a, name.replace("-", "_"))
        concrete = path.absolute()
        need(concrete.resolve(strict=True) == concrete and digest(concrete) == want, f"{name}: measured executable/library identity differs")
    print("All eight exact measured tool/library pins match")


def manifest(a):
    work = a.workspace.resolve(strict=True)
    read_workspace(work)
    for name, want in RAW.items():
        path = getattr(a, name.replace("-", "_")).resolve(strict=True)
        need(digest(path) == want, f"{name}: actual fresh raw receipt differs from exact measured evidence")
    # Only exact prior independently accepted raw receipt bytes qualify here.
    # The full v5 native CLI additionally recomputes complete Link/selected
    # cone/source/checked provider gates. A new raw report is not accepted by
    # changing these recorded fingerprints.
    out = a.out.absolute()
    need(not out.exists() and work not in out.parents, "fresh manifest output outside workspace")
    out.mkdir()
    reports = {}
    for line in a.normal.read_bytes().splitlines():
        v = json.loads(line)
        if v["kind"] != "facts":
            continue
        d = v["report"]
        rel = d["source_file"]
        need(rel in FILES and rel not in reports and d["source_sha256"] == digest(work / rel), "actual source facts identity")
        head = b'{"kind":"facts","report":'
        need(line.startswith(head) and line.endswith(b"}"), "actual facts envelope")
        f = out / (Path(rel).stem + ".facts.json")
        f.write_bytes(line[len(head):-1])
        need(json.loads(f.read_text()) == d, "actual exact inner report")
        reports[rel] = f
    need(set(reports) == set(FILES), "actual report source set")
    rows = []
    for rel, sp in zip(FILES, (a.provider_syntax, a.test_syntax)):
        d = json.loads(sp.read_text())
        need(d["file"] == rel and d["source_sha256"] == digest(work / rel), "actual Surface source identity")
        rows.append({"relative": rel, "source": str(work / rel), "facts": str(reports[rel]), "syntax": str(sp.resolve()), "facts_sha256": digest(reports[rel]), "syntax_sha256": digest(sp)})
    c = json.loads(a.closed.read_text())
    need(c["entry"] == ROOT and len(c["link_products"]) == 462 and len(c["instances"]) == 2 and c["target"] == "x86_64-unknown-linux-gnu" and {r["caller"]: r["status"] for r in c["instances"]} == {ROOT:"checked_plain", LAYER:"checked_layer_op"}, "exact measured root/layer proof shape")
    d = {"version":1,"workspace_root":str(work),"workspace_sha256":WORKSPACE,"exporter_sha256":PINS["reader"],"semantic_exporter_sha256":PINS["reader"],"syntax_exporter_sha256":PINS["syntax-reader"],"files":rows}
    (out / "manifest.json").write_text(json.dumps(d, indent=2) + "\n")
    (out / "exact-reference.json").write_text(json.dumps({"workspace_sha256":WORKSPACE,"raw_sha256":RAW,"manifest_sha256":digest(out/"manifest.json"),"exact_actual_independent_root_proof_sha256":"ac3b32e71ec1d1ae36c1a42874a26bf85cdd0e2585cc072a5dfbe37a99eb58be","exact_actual_original_test_static_audit_sha256":"2fb43cf58510f94b7f6b17a9c0b18b0023c74ec9ada257ff48d957be2c31f6fc","new_compiler_execution_claim":False,"scope":"exact measured evidence reproduction, not a new independent proof"},indent=2)+"\n")
    print("Exact measured static proof input bytes match; native converter still must validate them")


def check_list(a):
    read_workspace(a.workspace)
    need(digest(a.root_rust) == ROOT_RUST and digest(a.authored_rust) == TEST_RUST and a.authored_rust.read_bytes().startswith(a.root_rust.read_bytes()), "exact unedited generated Rust/prefix differs")
    x = json.loads(a.blood_list.read_text())
    need(x["route"]=="query-v2" and x["listing"] is True and x["requested_engine"]=="auto" and x["head"]==x["evaluated"] and x["listed"]==x["picked"]==1 and x["executed"]==x["passed"]==x["cached"]==0 and x["ok"] is True and x["exit_code"]==0 and not x["refusals"] and not x["exclusions"] and len(x["choices"])==1, "actual selection-only list differs")
    c = x["choices"][0]
    need(c["name"]==TEST and c["path"]==FILES[1] and c["id"]=="7:3" and c["reason"]=="Direct" and c["process"] is False and c["tier"]==c["engine"]=="" and c["cases"]==0 and c["observation"] is None and not c["refusal"], "actual exact selected authored test differs")
    print("Exactly one source-authored test selected; listing does not report execution tier")
    return x


def check_pair(a):
    listed = check_list(a)
    d = json.loads(a.blood_result.read_text())
    need(d["route"]=="query-v2" and d["listing"] is False and d["requested_engine"]=="native" and d["ok"] is True and d["head"]==d["evaluated"]==listed["head"] and d["compiler_hash"]==listed["compiler_hash"] and d["target"]==listed["target"] and d["scope"]==listed["scope"] and d["picked"]==d["executed"]==d["passed"]==1 and all(d[k]==0 for k in ("cached","failed","skipped","refused","omitted","listed","exit_code")) and not d["refusals"] and not d["exclusions"] and len(d["choices"])==1, "actual uncached native Blood result differs")
    c = d["choices"][0]
    need(c["name"]==TEST and c["path"]==FILES[1] and c["id"]=="7:3" and c["tier"] in ("Pure","TargetPure") and c["engine"]=="native" and not c["process"] and not c["cached"] and c["cases"]==1 and c["observation"]["stop"]=="Complete" and c["observation"]["ran"]==1 and not c["observation"]["budget_reached"] and c["observation"]["stdout"]==c["observation"]["stderr"]=="", "actual original authored pure assertion result differs")
    lst = a.rust_list.read_text().splitlines()
    need([s for s in lst if s.endswith(": test")]==["b2r_test_3: test"] and "1 test, 0 benchmarks" in lst, "actual emitted Rust test list differs")
    text = a.rust_result.read_text()
    need([s for s in text.splitlines() if s.startswith("test ") and not s.startswith("test result:")]==["test b2r_test_3 ... ok"] and "1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out" in text, "actual emitted Rust test execution differs")
    print("Exact authored Pure/TargetPure Blood 1/1 uncached and emitted Rust 1/1; narrow fixture only")


def main():
    cli=argparse.ArgumentParser(description=__doc__)
    sub=cli.add_subparsers(dest="command",required=True)
    p=sub.add_parser("prepare");p.add_argument("--blood-source",type=Path,required=True);p.add_argument("--out",type=Path,required=True);p.set_defaults(fn=prepare)
    p=sub.add_parser("pin-tools")
    for k in PINS:p.add_argument("--"+k,type=Path,required=True)
    p.set_defaults(fn=pin_tools)
    p=sub.add_parser("manifest")
    for k in ("workspace","normal","closed","provider-syntax","test-syntax","out"):p.add_argument("--"+k,type=Path,required=True)
    p.set_defaults(fn=manifest)
    for name,fn in (("verify-list",check_list),("verify-pair",check_pair)):
        p=sub.add_parser(name)
        for k in ("workspace","root-rust","authored-rust","blood-list"):p.add_argument("--"+k,type=Path,required=True)
        if name=="verify-pair":
            for k in ("blood-result","rust-list","rust-result"):p.add_argument("--"+k,type=Path,required=True)
        p.set_defaults(fn=fn)
    a=cli.parse_args()
    a.fn(a)


if __name__=="__main__":
    main()
