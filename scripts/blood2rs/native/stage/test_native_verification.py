#!/usr/bin/env python3
"""Optional independent refusal tests for the native Cargo/paired CLIs.

The ordinary verifier does not require this Python harness. Supply actual
successful direct and native Cargo-check receipts and reviewed tool paths.
Only private malformed receipt/config copies are changed; no original or
emitted source and no successful test execution is expected.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inputs(path):
    if not path.is_absolute() or path.resolve() != path or not path.exists():
        raise ValueError(f"expected existing canonical input: {path}")
    return path


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("stage", "direct", "cargo-receipt", "heme", "git", "blood",
                "cargo", "rustc", "clang", "mold", "cargo-home", "out"):
        p.add_argument("--" + key, required=True, type=Path)
    a = p.parse_args()
    tool_names = ("stage", "git", "blood", "cargo", "rustc", "clang", "mold")
    for key in (*tool_names, "direct", "cargo_receipt", "heme", "cargo_home"):
        inputs(getattr(a, key))
    out = a.out
    if not out.is_absolute() or out.resolve() != out or out.exists():
        p.error("fresh canonical absolute output required")
    protected = [a.direct.parent, a.cargo_receipt.parent, a.heme, a.cargo_home]
    if any(out.is_relative_to(x) for x in protected):
        p.error("output must be outside all protected inputs")
    os.umask(0o077)
    out.mkdir()
    (out / "home").mkdir()
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "HOME": str(out / "home")}
    droot, croot = a.direct.parent, a.cargo_receipt.parent
    paths = [
        a.direct, a.cargo_receipt, droot / "generated.rs",
        droot / "manifest.json", droot / "audit.json",
        droot / "batch.stdout.jsonl", droot / "stage/receipt.json",
        droot / "index/catalog.json", croot / "crate/Cargo.toml",
        croot / "crate/Cargo.lock", croot / "crate/src/lib.rs",
        croot / "cargo-lock-provenance.json", croot / "cargo-resolve.stdout",
        *(getattr(a, k) for k in tool_names),
    ]
    before = {str(x): sha(inputs(x)) for x in paths}
    original = json.loads(a.direct.read_bytes())
    check = json.loads(a.cargo_receipt.read_bytes())
    if (original.get("status") != "translated"
            or check.get("status") != "cargo-checked"
            or check.get("direct_receipt_sha256") != sha(a.direct)):
        p.error("actual matching successful input receipts required")

    def mutated(name, prior, **changes):
        d = out / name
        d.mkdir()
        path = d / "receipt.json"
        path.write_text(json.dumps(dict(prior, **changes), separators=(",", ":")) + "\n")
        return path

    bad_direct = mutated("bad-direct", original, adapter_patch_sha256="0" * 64)
    bad_check = mutated("bad-check", check, profile="release")
    dirty_home = out / "dirty-offline-cache"
    dirty_home.mkdir()
    (dirty_home / "config.toml").write_text("[build]\njobs = 1\n")

    def pair(result, direct=a.direct, cargo_receipt=a.cargo_receipt,
             clang_sha=None, mold_sha=None, direct_sha=None, home=a.cargo_home):
        return [a.stage, "--test-paired", direct, direct_sha or sha(direct),
                cargo_receipt, sha(cargo_receipt), a.heme,
                a.git, sha(a.git), a.blood, sha(a.blood), a.cargo, sha(a.cargo),
                a.rustc, sha(a.rustc), a.clang, clang_sha or sha(a.clang),
                a.mold, mold_sha or sha(a.mold), home, result]

    def cargo(result, direct=a.direct, cargo_sha=None, home=a.cargo_home):
        return [a.stage, "--cargo-check", direct, sha(direct), a.heme,
                a.cargo, cargo_sha or sha(a.cargo), a.rustc, sha(a.rustc),
                home, result]

    rows = []

    def refuse(name, command, result):
        assert not result.exists(), result
        args = list(map(str, command))
        cp = subprocess.run(args, env=env, capture_output=True, timeout=90)
        (out / (name + ".stdout")).write_bytes(cp.stdout)
        (out / (name + ".stderr")).write_bytes(cp.stderr)
        (out / (name + ".argv.json")).write_text(json.dumps(args) + "\n")
        (out / (name + ".exit")).write_text(str(cp.returncode) + "\n")
        assert cp.returncode == 2 and cp.stderr and not result.exists(), (
            name, cp.returncode, cp.stderr.decode(errors="replace"))
        rows.append({"name": name, "exit": cp.returncode,
                     "no_output_created": True,
                     "stdout_sha256": hashlib.sha256(cp.stdout).hexdigest(),
                     "stderr_sha256": hashlib.sha256(cp.stderr).hexdigest()})

    for name, kw in [
        ("paired-bad-clang-pin", {"clang_sha": "0" * 64}),
        ("paired-bad-mold-pin", {"mold_sha": "0" * 64}),
        ("paired-bad-source-pin", {"direct_sha": "0" * 64}),
        ("paired-bad-profile", {"cargo_receipt": bad_check}),
        ("paired-bad-source-adapter", {"direct": bad_direct}),
        ("paired-dirty-cargo-config", {"home": dirty_home}),
    ]:
        result = out / (name + "-result")
        refuse(name, pair(result, **kw), result)
    result = bad_direct.parent / "nested-result"
    refuse("paired-contained-output", pair(result, direct=bad_direct), result)
    for name, kw in [
        ("cargo-bad-tool-pin", {"cargo_sha": "0" * 64}),
        ("cargo-bad-source-adapter", {"direct": bad_direct}),
        ("cargo-dirty-config", {"home": dirty_home}),
    ]:
        result = out / (name + "-result")
        refuse(name, cargo(result, **kw), result)
    result = bad_direct.parent / "nested-cargo-result"
    refuse("cargo-contained-output", cargo(result, direct=bad_direct), result)
    assert before == {name: sha(Path(name)) for name in before}
    summary = {"refused": len(rows), "all_protected_input_hashes_unchanged": True,
               "protected_input_count": len(before), "rows": rows}
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(summary))


if __name__ == "__main__":
    main()
