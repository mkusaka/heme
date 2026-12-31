"""Count original test identities in paired, trusted target and graph runs.

This is an evidence roll-up, not a verifier of the translator or an estimate
of the percentage of an application port. Run directories and their logs must
be locally trusted. No input program, probe or command is executed.
"""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re

from target import verify_native, verify_rust
from target_closure import TargetError, digest, relative, wire


def require(ok, reason):
    if not ok:
        raise TargetError(reason)


def sha(value):
    require(isinstance(value, str) and re.fullmatch("[0-9a-f]{64}", value), "invalid SHA-256")
    return value


def count(row, key, expected):
    require(type(row.get(key)) is int and row[key] == expected, f"incorrect {key}")


def identity(path, name, row, originals):
    start, end = row["start"], row["end"]
    require(path in originals and isinstance(name, str) and name and type(start) is int
            and type(end) is int and 0 <= start < end, "invalid original test identity")
    return path, originals[path], start, end, name


def case_id(case, originals):
    require(isinstance(case.get("rust"), str) and case["rust"], "missing Rust test")
    return identity(case["source"], case["blood"], case, originals)


def selector_ids(entries, path, originals):
    ids = []
    for d in entries:
        require(d["path"] == path and d["kind"] == "test", "invalid test selector")
        name = (d["namespace"] + "." if d["namespace"] else "") + d["name"]
        ids.append(identity(path, name, d, originals))
    require(len(ids) == len(set(ids)), "duplicate test selectors")
    return set(ids)


def selection(row, cases, originals):
    result = set()
    selectors = row.get("test_selection", {})
    requested = defaultdict(Counter)
    for root in row["roots"]:
        path, separator, name = root.partition("::test:")
        if separator:
            requested[path][name] += 1
    require(set(selectors) == set(requested), "missing explicit test selection metadata")
    for path, detail in selectors.items():
        require(detail["whole_file"] is False and detail["original_sha256"] == originals[path],
                "wrong selected-file provenance")
        selected = selector_ids(detail["selected"], path, originals)
        skipped = selector_ids(detail["unselected"], path, originals)
        require(requested[path] == Counter(d["name"] for d in detail["selected"]),
                "named test roots differ from selected tests")
        require(not skipped or row["files"][path]["staged_sha256"] != originals[path],
                "unselected tests present in unmodified input")
        require(selected and selected == {c for c in cases if c[0] == path}
                and not selected & skipped, "test selection differs from execution")
        result.update(skipped)
    return result


def graph(root, row):
    require(row.get("graph_compiled") is True and row["plan"]
            and set(row["packages"]) == set(row["plan"]), "incomplete graph")
    originals = {relative(path): sha(h) for path, h in row["original_file_sha256"].items()
                 if path.endswith(".blood") and not path.endswith("/package.blood")}
    groups = []
    for name, pkg in row["plan"].items():
        crate = relative(pkg["crate"])
        require("/" not in crate, "invalid graph crate")
        part = row["packages"][name]
        tests = part["tests"]
        require(part["status"] == "checked-rust" and tests
                and all(c["source"].startswith(relative(pkg["path"]) + "/") for c in tests),
                "incomplete graph package or incorrect source attribution")
        count(part, "test_count", len(tests))
        count(part, "verified_tests", len(tests))
        groups.append((root / "crates" / crate, tests))
    require(len({p for p, _ in groups}) == len(groups), "duplicate graph crate")
    return originals, set(originals), groups


def read(root):
    path = root / "receipt.json"
    raw = path.read_bytes()
    row = wire(raw)
    profile = row.get("verify_profile")
    require(row.get("checked") is True and row.get("verified_test_identities") is True
            and profile in ("release", "dev"), "need paired receipts with explicit execution profile")
    if row.get("status") == "tested-rust-graph":
        kind = "graph"
        originals, whole, groups = graph(root, row)
    else:
        require(row.get("status") == "tested" and row.get("cargo_check") is True, "unverified slice")
        kind = ("named-test-slice" if row.get("test_selection") else
                "package" if row.get("package_manifest", {}).get("original") is True else "slice")
        originals = {relative(p): sha(rec["original_sha256"]) for p, rec in row["files"].items()}
        whole = {p for p, h in originals.items() if h == sha(row["files"][p]["staged_sha256"])}
        outputs = [relative(path) for path in row["source_outputs"].values()]
        require(set(originals) == set(row["source_outputs"])
                and len(outputs) == len(set(outputs)) and all(o.endswith(".rs") for o in outputs),
                "incomplete source inventory or duplicate Rust output")
        require(kind != "package" or whole == set(originals), "masked source in full package")
        count(row, "selected_files", len(originals))
        count(row, "translated_files", len(originals))
        groups = [(root, row["tests"])]
    tests = [t for _, cases in groups for t in cases]
    require(tests and originals, "empty run")
    count(row, "verified_tests", len(tests))
    count(row, "test_count", len(tests))
    cases = {case_id(t, originals) for t in tests}
    require(len(cases) == len(tests), "duplicate original test in one run")
    skipped = selection(row, cases, originals) if kind != "graph" else set()
    native = (root / "blood-test.stdout").read_bytes()
    observed = verify_native(tests, wire(native), release=profile == "release")
    for key, value in observed.items():
        count(row["native_counts"], key, value)
    rust_hashes = []
    for crate, labels in groups:
        log = (crate / "cargo-test.stdout").read_bytes()
        verify_rust(labels, log.decode())
        build = (crate / "cargo-test.stderr").read_bytes()
        expected = "release" if profile == "release" else "test"
        require(re.findall(r"^\s*Finished `([^`]+)` profile ", build.decode(), re.M) == [expected],
                "Cargo profile differs from native verification profile")
        rust_hashes.append(dict(stdout=digest(log), stderr=digest(build)))
    revision = row["revision"]
    require(re.fullmatch(r"[0-9a-f]{40}(?:[0-9a-f]{24})?", revision), "invalid revision")
    require(re.fullmatch(r"[0-9a-f]{40}(?:[0-9a-f]{24})?", row["compiler_sha"]), "invalid compiler revision")
    key = (revision, row["compiler_sha"], sha(row["compiler_sha256"]))
    metadata = dict(kind=kind, profile=profile, receipt_sha256=digest(raw),
                    blood_log_sha256=digest(native), cargo_log_sha256=rust_hashes,
                    cases=len(cases), files=len(originals), full_files=len(whole),
                    explicitly_unselected=len(skipped))
    return key, originals, whole, cases, skipped, metadata


def summarize(roots):
    seen, rows, pins = set(), [], set()
    original, positions, names = {}, {}, {}
    full, omitted = set(), set()
    profiles = defaultdict(Counter)
    for root in roots:
        key, inputs, whole, cases, skipped, meta = read(root)
        pins.add(key)
        require(len(pins) == 1, "source revision or compiler changed across runs")
        require(meta["receipt_sha256"] not in seen, "duplicate receipt")
        seen.add(meta["receipt_sha256"])
        for p, h in inputs.items():
            require(original.setdefault(p, h) == h, "original source digest changed")
        for p, h, a, b, name in cases | skipped:
            require(positions.setdefault((p, name), (a, b)) == (a, b), "original test moved")
            require(names.setdefault((p, a, b), name) == name, "original test renamed")
        profiles[meta["profile"]].update(cases)
        omitted.update(skipped)
        full.update(whole)
        rows.append(meta)
    require(rows, "no verified runs")
    revision, compiler, binary = pins.pop()
    total = sum(profiles.values(), Counter())
    return dict(version=1, scope="Verified selected inputs only; not a full application port",
                revision=revision, compiler_sha=compiler, compiler_sha256=binary, runs=rows,
                paired_executions=sum(total.values()), distinct_original_tests=len(total),
                repeated_executions=sum(total.values()) - len(total),
                profiles={p: dict(paired_executions=sum(c.values()), distinct_original_tests=len(c))
                          for p, c in profiles.items()},
                explicitly_unselected_not_run_elsewhere=len(omitted - total.keys()),
                unique_source_paths=len(original), whole_files=len(full),
                partial_only_files=len(original.keys() - full))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("runs", type=Path, nargs="+", help="trusted target.py or package_graph.py output")
    args = p.parse_args()
    try:
        result = summarize(args.runs)
    except (TargetError, OSError, KeyError, TypeError, ValueError, AttributeError) as exc:
        p.error(str(exc))
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
