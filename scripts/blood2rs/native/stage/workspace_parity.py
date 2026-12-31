#!/usr/bin/env python3
"""Audit real native check-only workspace parity with the older Python gate.

This is a comparison of already executed official checker evidence, not a
new check or a dependency-selection/import route. A PASS requires the
actual native fresh receipt to validate and exact original stage, compiler
binding, package, archive, and locked dependency identities to agree.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from native_stage_import import git_env
from native_workspace_import import all_files, bounded_regular, validate_workspace_result, required


def sha(data):
    return hashlib.sha256(data).hexdigest()


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    for name in ("native", "prior", "source", "provider", "archive-index", "git", "blood", "exe"):
        ap.add_argument("--" + name, type=Path, required=True)
    ap.add_argument("--revision", required=True)
    ap.add_argument("--entry", required=True)
    a = ap.parse_args()
    for name in ("native", "prior", "source", "provider", "archive_index", "git", "blood", "exe"):
        setattr(a, name, getattr(a, name).resolve())
    index_raw = bounded_regular(a.archive_index)
    hashes = {"compiler": sha(bounded_regular(a.blood, 268435456)),
              "git": sha(bounded_regular(a.git, 268435456))}
    current, graph, files, raw = validate_workspace_result(a.native, a.source, a.revision, a.entry, a.provider,
        index_raw, hashes, a.git, git_env(a.native / "home"))
    prior_raw = bounded_regular(a.prior / "receipt.json")
    prior = json.loads(prior_raw)
    old_graph = prior["workspace"]
    old_check_path = a.prior / "workspace-check.json"
    new_check_path = a.native / "workspace-check.json"
    old_raw = bounded_regular(old_check_path)
    new_raw = bounded_regular(new_check_path)
    old_check, new_check = json.loads(old_raw), json.loads(new_raw)
    required(prior["checked"] is True and prior["status"] == "workspace-checked" and
             prior["revision"] == a.revision and prior["compiler_sha"] == current["compiler_sha"]
             and prior["compiler_sha256"] == hashes["compiler"] and prior["rust_ready"] is False,
             "prior workspace oracle identity mismatch")
    equal = {
        "all_committed_file_bytes": all_files(a.prior / "pinned", source_stage=True) == files,
        "source_workspace_sha256": prior["workspace_sha256"] == current["workspace_sha256"],
        "tracked_file_count": prior["tracked_files"] == current["tracked_files"],
        "workspace_manifest_sha256": old_graph["workspace_manifest_sha256"] == graph["workspace_manifest_sha256"],
        "package_lock_sha256": old_graph["lock_sha256"] == graph["lock_sha256"],
        "local_members_metadata": old_graph["members"] == graph["members"],
        "locked_dependencies": old_graph["locked"] == {
            name: {key: row[key] for key in ("url", "commit", "path", "hash", "deps")}
            for name, row in graph["locked"].items()},
        "entry_dependency_order": old_graph["declared_dependency_order"] == graph["declared_dependency_order"],
        "outside_entry_packages": old_graph["outside_entry"] == graph["outside_entry"],
        "native_slots": old_graph["native_slots"] == {
            k: {"files": v["files"], "file_hashes_sha256": v["file_hashes_sha256"]}
            for k, v in current["native_slots"].items()},
        "frozen_dependency_resolution": old_graph["frozen_packages"] is current["frozen_packages"] is True,
        "official_checked_packages": old_check["packages"] == new_check["packages"] == current["checked_packages"]
            == old_graph["checked_packages"],
        "official_binding_identity": old_check["bindings"] == new_check["bindings"] == current["bindings"]
            == old_graph["bindings"],
        "official_checked_definitions": old_check["defs"] == new_check["defs"] == current["definitions"],
        "official_clean_diagnostics": old_check["ok"] is new_check["ok"] is True and
            old_check["stage"] == new_check["stage"] == "check" and old_check["diagnostics"] == new_check["diagnostics"] == [],
    }
    fetch_parity = {}
    for name in ("fetch", "fetch-frozen"):
        p = bounded_regular(a.prior / (name + ".json"))
        n = bounded_regular(a.native / (name + ".json"))
        fetch_parity[name] = {"semantic_equal": json.loads(p) == json.loads(n), "raw_equal": p == n,
                              "prior_sha256": sha(p), "native_sha256": sha(n)}
        equal[name + "_identities"] = fetch_parity[name]["semantic_equal"]
    report = {
        "pass": all(equal.values()), "kind": "already executed full native/old official check parity (not conversion)",
        "revision": current["revision"], "compiler_sha": current["compiler_sha"],
        "compiler_sha256": hashes["compiler"], "native_stage_exe_sha256": sha(bounded_regular(a.exe, 268435456)),
        "native_receipt_sha256": sha(raw), "prior_receipt_sha256": sha(prior_raw),
        "native_inputs_sha256": current["inputs_sha256"], "native_check_sha256": sha(new_raw),
        "prior_check_sha256": sha(old_raw), "native_archive_index_sha256": sha(index_raw),
        "staged_tree_sha256": current["staged_tree_sha256"], "workspace_sha256": current["workspace_sha256"],
        "local_packages": len(graph["members"]), "locked_packages": len(graph["locked"]),
        "checked_packages": current["checked_packages"], "tracked_files": current["tracked_files"],
        "blood_files": current["blood_files"], "definitions": current["definitions"],
        "bindings": current["bindings"], "native_archive_files": sum(x["files"] for x in current["native_slots"].values()),
        "assertions": equal, "archive_fetches": fetch_parity,
        "observed_compiler_raw_fields_equal": {k: old_check.get(k) == new_check.get(k)
            for k in ("route", "head", "evaluated", "roots", "answers", "causes", "records", "pages", "producers", "peak_rss_bytes")},
        "original_lock_unchanged": True, "rust_generated": False, "application_runtime_executed": False,
        "scope": "exact original complete workspace official offline check; no Rust or application/host/FFI execution",
    }
    print(json.dumps(report, indent=2, sort_keys=True))
    raise SystemExit(0 if report["pass"] else 1)


if __name__ == "__main__":
    main()
