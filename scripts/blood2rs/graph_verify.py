"""Opt-in paired test gate for a trusted, pure package graph.

Never a substitute for exercising the application or its host. These tests
execute native code, so require an explicit --verify, even on caps:[] inputs.
"""
from collections import Counter
import re
import subprocess

import b2r
import bparse
from checked_facts import workspace_digest
from target import run, verify_native, verify_rust
from target_closure import TargetError, digest, wire


def expected_tests(pkg, paths, outputs):
    """Index original declarations independently of generated/test-run output."""
    prefix = pkg["path"] + "/"
    sources = sorted(p for p in paths if p.startswith(prefix) and p.endswith(".blood")
                     and not p.endswith("/package.blood"))
    if (not sources or not isinstance(outputs, dict) or set(outputs) != set(sources)
            or not all(isinstance(v, str) and v.endswith(".rs") for v in outputs.values())
            or len(set(outputs.values())) != len(sources)):
        raise TargetError(f"{prefix}incomplete or ambiguous source map")
    tests = []
    for path in sources:
        items, _ = bparse.parse_src(paths[path].decode(), strict=True)
        module = b2r.rn(re.sub(r"\W+", "_", outputs[path][:-3]))
        for item in items:
            if item.k == "test":
                tests.append(dict(source=path, start=item.start, end=item.end,
                                  blood=(item.ns + "." if item.ns else "") + item.name,
                                  rust=module + "::" + b2r.snake(item.name)))
    if (not tests or len(set(t["rust"] for t in tests)) != len(tests)
            or len(set((t["source"], t["blood"]) for t in tests)) != len(tests)):
        raise TargetError(f"{prefix}requires nonempty, unambiguous test declarations")
    return tests


def check_bytes(root, paths, crates, summary):
    """Refuse changed or extra source after generation and between test phases."""
    if (workspace_digest(root) != summary["staged_workspace_sha256"]
            or any((root / p).read_bytes() != content for p, content in paths.items())):
        raise TargetError("staged graph changed after check")
    for name, pkg in summary["plan"].items():
        crate = crates / pkg["crate"]
        row = summary["packages"][name]
        hashes = {p.relative_to(crate / "src").as_posix(): digest(p.read_bytes())
                  for p in (crate / "src").rglob("*.rs")}
        if (row["status"] != "checked-rust" or not hashes or hashes != row["rust_sha256"]
                or digest((crate / "Cargo.toml").read_bytes()) != row["manifest_sha256"]
                or digest((crate / "Cargo.lock").read_bytes()) != row["lock_sha256"]
                or digest((crate / "source-outputs.json").read_bytes()) != row["outputs_sha256"]):
            raise TargetError(f"{name}: graph inputs changed after cargo check")


def verify_graph(a, paths, workspace, env, summary, save):
    """One offline Blood workspace, then one locked Cargo test per generated crate."""
    root = a.out / "pinned"
    crates = a.out / "crates"
    plan = summary["plan"]
    summary.update(status="verifying", verify_profile="release" if a.release else "dev")
    save(a.out / "receipt.json", summary)
    check_bytes(root, paths, crates, summary)
    all_tests = []
    for name, pkg in plan.items():
        outputs = wire((crates / pkg["crate"] / "source-outputs.json").read_bytes())
        tests = expected_tests(pkg, paths, outputs)
        summary["packages"][name].update(tests=tests, test_count=len(tests))
        all_tests.extend(tests)
    if any(count != 1 for count in Counter((t["source"], t["blood"]) for t in all_tests).values()):
        raise TargetError("ambiguous graph-wide Blood test identity")
    summary["test_count"] = len(all_tests)
    save(a.out / "receipt.json", summary)

    oracle = a.out / "oracle"
    subprocess.run(["git", "init", "-q", str(oracle)], check=True)
    (oracle / "workspace.blood").write_bytes(workspace)
    for p, data in paths.items():
        path = oracle / p
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    oracle_sha = workspace_digest(oracle)
    summary["oracle_workspace_sha256"] = oracle_sha
    flags = ["--release"] if a.release else []
    native = run(a.out, "blood-test", [a.compiler, "test", "--offline", "--engine", "native",
                                        *flags, "--json", "--no-color", "--db", a.out / "test-db"],
                 oracle, dict(env, BLOOD_NO_VERDICT_CACHE="1"))
    if (workspace_digest(oracle) != oracle_sha
            or any((oracle / p).read_bytes() != data for p, data in paths.items())):
        raise TargetError("Blood test workspace changed")
    summary["native_counts"] = verify_native(all_tests, wire(native), release=a.release)
    save(a.out / "receipt.json", summary)
    for name, pkg in plan.items():
        crate = crates / pkg["crate"]
        row = summary["packages"][name]
        check_bytes(root, paths, crates, summary)
        rust = run(crate, "cargo-test", ["cargo", "test", "--offline", "--locked", "--lib",
                                           *flags, "--", "--format", "pretty", "--color", "never"],
                   crate, dict(env, CARGO_TARGET_DIR=str(a.cargo_target_dir or a.out / "cargo-target")))
        verify_rust(row["tests"], rust)
        row["verified_tests"] = row["test_count"]
        save(a.out / "receipt.json", summary)
    check_bytes(root, paths, crates, summary)
    summary.update(status="tested-rust-graph", verified_tests=len(all_tests),
                   verified_test_identities=True)
    save(a.out / "receipt.json", summary)
