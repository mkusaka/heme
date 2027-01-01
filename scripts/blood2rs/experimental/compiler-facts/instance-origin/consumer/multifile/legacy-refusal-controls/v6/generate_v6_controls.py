#!/usr/bin/env python3
"""Reconstruct the ten historical v6 local-text-loan audit-only controls.

Default mode verifies mutation bytes offline; it never launches Blood. `prepare`
creates fresh mutations, optionally binding each to the exact historical 15-file
context. `replay` is an explicit opt-in for an already-built consumer and a full
verified context. The historical audit refused parse_cli later in the function;
it was not a successful whole-root conversion.
"""
from __future__ import annotations

import argparse
import copy
import gzip
import hashlib
import importlib.util
import json
import os
import shutil
import signal
import stat
import subprocess
import sys
import time
from pathlib import Path, PurePosixPath

HERE = Path(__file__).resolve().parent
DEFAULT_FIXTURES = HERE.parent / "fixtures"
OBSERVED = HERE / "observed-v6.json"
OBSERVED_SHA256 = "c5a490f6d351a465164d51a5e9cacc16222ae63ebff3fb432d39dc4e56b568a6"
MIB = 1024 ** 2
ROOT = "switchblade.parse_cli"
SOURCE = "src/cli_args.blood"
LOAN_CASES = (
    "missing-holder-loan", "wrong-representative", "wrong-erased-path",
    "view-lented", "root-release-take",
)
ACCESS_CASES = (
    "incomplete-access-facts", "wrong-access-identity", "wrong-access-defid",
    "missing-access", "duplicate-access",
)
CASES = LOAN_CASES + ACCESS_CASES


class Refusal(ValueError):
    """Refuse changed or incomplete input; never count it as a mutation pass."""


def require(ok, reason):
    if not ok:
        raise Refusal(reason)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def sha_file(path):
    with Path(path).open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def serialized(obj):
    # This is the exact historical writer from both v6 mutation runners.
    return (json.dumps(obj, sort_keys=True, indent=2, ensure_ascii=False) + "\n").encode("utf-8")


def unique(items, predicate, label):
    found = [x for x in items if predicate(x)]
    require(len(found) == 1, "expected one exact original " + label)
    return found[0]


def regular_file(path):
    p = Path(path)
    require(p.is_absolute() and p.resolve(strict=True) == p and stat.S_ISREG(p.lstat().st_mode),
            "expected canonical absolute regular file")
    return p


def canonical_dir(path):
    p = Path(path)
    require(p.is_absolute() and p.resolve(strict=True) == p and p.is_dir() and not p.is_symlink(),
            "expected canonical absolute directory")
    return p


def exact_gzip(path, size, digest):
    # Do not unzip arbitrary amounts from an altered fixture.
    with gzip.open(path, "rb") as f:
        data = f.read(size + 1)
    require(len(data) == size and sha(data) == digest, "exact shared fixture bytes mismatch")
    return data


def observation():
    data = OBSERVED.read_bytes()
    require(sha(data) == OBSERVED_SHA256, "historical observation bytes mismatch")
    o = json.loads(data)
    require(o["schema"] == "blood2rs-v6-local-loan-historical-actual-regression-pins-v1",
            "historical observation schema mismatch")
    require(o["root"] == ROOT and o["source_relative"] == SOURCE and
            [x["name"] for x in o["mutations"]] == list(CASES) and
            o["base_facts_sha256"] == "e71a6060271c112c760615efb3006e7314d0ea3ace9a59a0ab3fad5195a4d566" and
            o["base_facts_bytes"] == 3250289 and
            o["native_reexecuted_by_handoff"] is False, "historical controls or base differs")
    require(len(o["exact_ordered_context_files"]) == 15 and
            len({x["relative"] for x in o["exact_ordered_context_files"]}) == 15,
            "exact fifteen-file context absent")
    return o


def base_fixture(fixture_dir, observed):
    d = Path(fixture_dir)
    facts = exact_gzip(d / "cli_args.facts.json.gz", observed["base_facts_bytes"],
                       observed["base_facts_sha256"])
    surface = exact_gzip(d / "cli_args.syntax.json.gz", 400594, observed["base_syntax_sha256"])
    f = json.loads(facts)
    s = json.loads(surface)
    require(f["source_file"] == s["file"] == SOURCE and
            f["source_sha256"] == s["source_sha256"] == observed["base_source_sha256"] and
            s["source_bytes"] == 24528 and
            f["workspace_sha256"] == observed["exact_manifest_header"]["workspace_sha256"] and
            f["compiler_sha"] == observed["compiler_source_commit"] and
            f["exporter_sha256"] == observed["exact_manifest_header"]["semantic_exporter_sha256"],
            "shared original producer/source/world mismatch")
    return facts, surface, f


def mutation(base, name):
    """Exact historical semantic edits, all against immutable original data."""
    require(name in CASES, "unknown v6 mutation")
    f = copy.deepcopy(base)
    if name in LOAN_CASES:
        owner = unique(f["checked_bodies"], lambda x: x["caller"] == ROOT, "checked body")
        loan = unique(owner["loans"], lambda x: x["holder"] == 8, "holder Place8 loan")
        require(loan["kind"] == "view" and loan["lenders"] == [103] and
                loan["starts"] == "before:68", "original borrowed representative differs")
        if name == "missing-holder-loan":
            owner["loans"].remove(loan)
        elif name == "wrong-representative":
            loan["lenders"] = [9]
        elif name == "wrong-erased-path":
            loan["lenders"] = [3]
        elif name == "view-lented":
            e = unique(f["expressions"], lambda x: x["caller"] == ROOT and
                       x["phase"] == "checked" and x["op"] == 100, "checked op100")
            arg = e["args"][0]
            require(arg["place"] == 8 and arg["use_id"] == 13 and arg["lent"] is False and
                    arg["mode"] == "view" and arg["release"] == "read" and arg["transient"] is True,
                    "original checked borrowed view differs")
            arg["lent"] = True
        else:
            graph = unique(f["place_graphs"], lambda x: x["caller"] == ROOT and
                           x["phase"] == "checked", "checked place graph")
            use = graph["uses"][5]
            require(use == {"acquire_op": 66, "consumer_op": 68, "how": "view", "id": 5,
                            "place": 3, "release": "read"}, "original root release differs")
            use["release"] = "take"
            for op in (66, 68):
                e = unique(f["expressions"], lambda x: x["caller"] == ROOT and
                           x["phase"] == "checked" and x["op"] == op, "checked root release operation")
                arg = e["args"][0]
                require(arg["place"] == 3 and arg["use_id"] == 5 and arg["release"] == "read" and
                        arg["mode"] == "view", "original checked root argument differs")
                arg["release"] = "take"
        expected = ({"checked_bodies"} if name in LOAN_CASES[:3] else
                    {"expressions"} if name == "view-lented" else {"expressions", "place_graphs"})
    else:
        access = f["access_body_kinds"]
        indices = [i for i, x in enumerate(access) if x["caller"] == ROOT]
        require(len(indices) == 1, "unique original Access row required")
        idx = indices[0]
        row = access[idx]
        require(row == {"body": ROOT + "#cfg", "caller": ROOT, "facts_complete": True,
                        "file": SOURCE, "id_hi": 7, "id_lo": 13329, "identity_match": True,
                        "kind": "solved_concrete"}, "exact original Access row differs")
        if name == "incomplete-access-facts":
            row["facts_complete"] = False
        elif name == "wrong-access-identity":
            row["identity_match"] = False
        elif name == "wrong-access-defid":
            row["id_lo"] += 1
        elif name == "missing-access":
            del access[idx]
        else:
            access.insert(idx, copy.deepcopy(row))
        expected = {"access_body_kinds"}
    require(set(f) == set(base) and {k for k in f if f[k] != base[k]} == expected,
            "mutation changed an unexpected facts table")
    return f


def verified_mutation(base, case):
    value = mutation(base, case["name"])
    data = serialized(value)
    require(len(data) == case["mutated_facts_bytes"] and sha(data) == case["mutated_facts_sha256"],
            "mutated bytes differ from historical actual control: " + case["name"])
    return data


def unique_json_object(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, "duplicate manifest JSON key")
        result[key] = value
    return result


def validate_context(manifest_path, observed, base_bytes, surface_bytes):
    """Admit only the same 15 original report/source identities, with relocated paths.

    A 15-file manifest is required for an actual v6 audit. A singleton/empty
    dependency manifest is NOT a valid negative test. Validate every original
    report and source before any mutation is created or any emitter runs.
    """
    manifest_path = regular_file(Path(manifest_path).absolute())
    m = json.loads(manifest_path.read_bytes(), object_pairs_hook=unique_json_object)
    hdr = observed["exact_manifest_header"]
    require(set(m) == set(hdr) | {"workspace_root", "files"} and
            {k: m[k] for k in hdr} == hdr, "original manifest world/producer header differs")
    w = canonical_dir(m["workspace_root"])
    files = m["files"]
    pins = observed["exact_ordered_context_files"]
    require(isinstance(files, list) and len(files) == len(pins) == 15,
            "full historical fifteen-file context required")
    for f, pin in zip(files, pins):
        require(set(f) == {"relative", "source", "facts", "facts_sha256", "syntax", "syntax_sha256"} and
                {k: f[k] for k in pin} == pin, "exact ordered context descriptor mismatch")
        rel = PurePosixPath(f["relative"])
        require(not rel.is_absolute() and ".." not in rel.parts and rel.as_posix() == f["relative"],
                "noncanonical source-relative path")
        source, facts, syntax = map(regular_file, (f["source"], f["facts"], f["syntax"]))
        require(source == w / rel and sha_file(facts) == pin["facts_sha256"] and
                sha_file(syntax) == pin["syntax_sha256"], "original facts/Surface/source path mismatch")
        jf, js = json.loads(facts.read_bytes()), json.loads(syntax.read_bytes())
        source_sha = sha_file(source)
        require(jf["source_file"] == js["file"] == rel.as_posix() and
                jf["source_sha256"] == js["source_sha256"] == source_sha and
                js["source_bytes"] == source.stat().st_size and
                jf["workspace_sha256"] == hdr["workspace_sha256"] and
                jf["exporter_sha256"] == hdr["semantic_exporter_sha256"] and
                jf["compiler_sha"] == observed["compiler_source_commit"],
                "actual original source/report identity mismatch")
        if rel.as_posix() == SOURCE:
            require(facts.read_bytes() == base_bytes and syntax.read_bytes() == surface_bytes and
                    source_sha == observed["base_source_sha256"], "target original differs from shared fixture")
    return m


def verify_full_replay_workspace(context, observed):
    # Native mode additionally requires the complete pinned source projection.
    # The standalone historical-data smoke may instead verify just the 15
    # original files declared in the manifest. Never promote that to a native
    # full-workspace proof.
    helper = HERE.parent / "common" / "prepare_original.py"
    spec = importlib.util.spec_from_file_location("blood2rs_common_prepare", helper)
    require(spec is not None and spec.loader is not None and helper.is_file(),
            "common full-workspace preparation helper required for replay")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    pins, source_map = module.pins()
    require(len(source_map) == 2267 and
            pins["workspace_sha256"] == observed["exact_manifest_header"]["workspace_sha256"],
            "full workspace pins differ from historical original")
    workspace = canonical_dir(context["workspace_root"])
    actual = module.verify_workspace(workspace, source_map, pins)
    require(actual == workspace, "full workspace verification failed")
    return workspace


def fresh_dir(path):
    p = Path(path).absolute()
    require(not p.exists(), "output directory must be fresh")
    p.mkdir(mode=0o700, parents=False)
    return p.resolve(strict=True)


def write_new(path, data):
    with Path(path).open("xb") as f:
        f.write(data)


def prepare_cases(out, observed, base, context=None):
    for record in observed["mutations"]:
        tag = record["name"]
        work = out / tag
        work.mkdir(mode=0o700)
        f = work / "mutated-facts.json"
        data = verified_mutation(base, record)
        write_new(f, data)
        if context is not None:
            m = copy.deepcopy(context)
            row = unique(m["files"], lambda x: x["relative"] == SOURCE, "manifest source descriptor")
            row["facts"], row["facts_sha256"] = str(f), sha(data)
            # Inverse test: only these two fields may differ from original.
            original = unique(context["files"], lambda x: x["relative"] == SOURCE, "original descriptor")
            inv = copy.deepcopy(m)
            x = unique(inv["files"], lambda x: x["relative"] == SOURCE, "mutated descriptor")
            x["facts"], x["facts_sha256"] = original["facts"], original["facts_sha256"]
            require(inv == context, "only target manifest facts path and SHA may change")
            write_new(work / "manifest.json", serialized(m))


def verify_prepared_case(work, context, observed_case):
    """Verify the exact mutation and sole manifest path/digest replacement."""
    f = regular_file(work / "mutated-facts.json")
    require(f.stat().st_size == observed_case["mutated_facts_bytes"] and
            sha_file(f) == observed_case["mutated_facts_sha256"], "prepared mutation changed")
    expected = copy.deepcopy(context)
    row = unique(expected["files"], lambda x: x["relative"] == SOURCE, "prepared manifest row")
    row["facts"], row["facts_sha256"] = str(f), observed_case["mutated_facts_sha256"]
    mp = regular_file(work / "manifest.json")
    require(mp.read_bytes() == serialized(expected), "prepared manifest differs from exact relocation")
    return mp


def mem_available():
    with Path("/proc/meminfo").open() as f:
        for line in f:
            if line.startswith("MemAvailable:"):
                return int(line.split()[1]) * 1024
    raise Refusal("Linux available-memory observation required for native replay")


def audit_actual(emitter, manifest, work, workspace, emitter_sha, expected):
    """Explicit Linux opt-in. A guard/absence/import error is never a test success."""
    require(sys.platform.startswith("linux") and sha_file(emitter) == emitter_sha,
            "Linux and pinned emitter required for native replay")
    require(mem_available() >= 6656 * MIB and shutil.disk_usage(work).free >= 6144 * MIB,
            "native replay start resource guard refused; not an actual test")
    for n in ("home", "tmp"):
        (work / n).mkdir(mode=0o700)
    target = work / "audit.json"
    argv = ["/usr/bin/prlimit", "--as=1610612736", "--", "/usr/bin/nice", "-n", "19", str(emitter),
            "--audit", str(manifest), str(target), ROOT]
    env = {"PATH": "/usr/bin:/bin", "HOME": str(work / "home"), "TMPDIR": str(work / "tmp"),
           "LC_ALL": "C", "BLOOD_OFFLINE": "1", "BLOOD_JOBS": "1", "BLOOD_THREADS": "1",
           "RUST_BACKTRACE": "0"}
    start = time.monotonic()
    with (work / "stdout.log").open("xb") as stdout, (work / "stderr.log").open("xb") as stderr:
        p = subprocess.Popen(argv, cwd=workspace, env=env, stdout=stdout, stderr=stderr,
                             stdin=subprocess.DEVNULL, start_new_session=True)
        guard = None
        try:
            while p.poll() is None:
                if time.monotonic() - start > 120:
                    guard = "time"
                elif mem_available() < 5632 * MIB:
                    guard = "memory"
                elif shutil.disk_usage(work).free < 5120 * MIB:
                    guard = "disk"
                if guard:
                    break
                time.sleep(0.1)
        finally:
            if p.poll() is None:
                try:
                    os.killpg(p.pid, signal.SIGTERM)
                except ProcessLookupError:
                    pass
                try:
                    p.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    os.killpg(p.pid, signal.SIGKILL)
                    p.wait()
    r = {"actual_exit": p.returncode, "actual_guard": guard, "actual_audit_sha256": None,
         "actual_stdout_sha256": sha_file(work / "stdout.log"),
         "actual_stderr_sha256": sha_file(work / "stderr.log"), "passed": False}
    if target.is_file() and not target.is_symlink():
        r["actual_audit_sha256"] = sha_file(target)
    # Historical all ten cases gave ordinary exit1 with exact audit. Strictly
    # require this, rather than accepting an arbitrary refusal or missing audit.
    try:
        require(guard is None and p.returncode == expected["actual_exit_code"] == 1 and target.is_file(),
                "native replay did not complete an ordinary audit")
        require(r["actual_audit_sha256"] == expected["actual_audit_sha256"] and
                json.loads(target.read_bytes()) == expected["expected_audit"] and
                r["actual_stdout_sha256"] == expected["actual_stdout_sha256"] and
                r["actual_stderr_sha256"] == expected["actual_stderr_sha256"],
                "native replay differs from historical actual audit verdict")
        require(sha_file(emitter) == emitter_sha, "emitter changed")
        r["passed"] = True
    finally:
        write_new(work / "observed-result.json", serialized(r))
    return r


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("verify-data", "prepare", "replay"), nargs="?", default="verify-data")
    parser.add_argument("--fixture-dir", type=Path, default=DEFAULT_FIXTURES)
    parser.add_argument("--manifest", type=Path, help="relocated full authenticated 15-file manifest")
    parser.add_argument("--out", type=Path, help="fresh output directory (prepare/replay)")
    parser.add_argument("--emitter", type=Path, help="explicit already-built native v6 consumer (replay only)")
    parser.add_argument("--emitter-sha256", help="caller-pinned exact consumer bytes (replay only)")
    args = parser.parse_args(argv)
    observed = observation()
    try:
        base_bytes, surface_bytes, base = base_fixture(args.fixture_dir, observed)
        before = sha(base_bytes)
        context = validate_context(args.manifest, observed, base_bytes, surface_bytes) if args.manifest else None
        if args.mode == "verify-data":
            require(args.out is None and args.emitter is None and args.emitter_sha256 is None,
                    "verify-data never launches or writes native files")
            for case in observed["mutations"]:
                verified_mutation(base, case)
            require(sha(base_bytes) == before and json.loads(base_bytes) == base,
                    "original fixture changed")
            print(json.dumps({"offline_exact_historical_mutation_bytes": 10,
                              "exact_15_manifest_context_verified": context is not None,
                              "full2267_workspace_verified_by_this_data_only_command": False,
                              "historical_native_audit_reexecuted": False}, sort_keys=True))
            return 0
        require(args.out is not None, "fresh --out required")
        if args.mode == "prepare":
            require(args.emitter is None and args.emitter_sha256 is None, "prepare does not launch native tools")
        else:
            require(context is not None and args.emitter is not None and args.emitter_sha256 is not None,
                    "replay requires full exact manifest and explicit pinned emitter")
            workspace = verify_full_replay_workspace(context, observed)
            emitter = regular_file(args.emitter.absolute())
            require(os.access(emitter, os.X_OK) and sha_file(emitter) == args.emitter_sha256,
                    "exact runnable emitter pin mismatch")
        out = fresh_dir(args.out)
        prepare_cases(out, observed, base, context)
        require(sha(base_bytes) == before and json.loads(base_bytes) == base, "original fixture changed")
        if args.mode == "prepare":
            print(json.dumps({"prepared_exact_historical_mutations": 10,
                              "prepared_exact_15_context_manifests": 10 if context is not None else 0,
                              "full2267_workspace_verified_by_this_data_only_command": False,
                              "historical_native_audit_reexecuted": False}, sort_keys=True))
            return 0
        original = out / "original"
        original.mkdir(mode=0o700)
        # This positive control is mandatory: the unmutated root must advance
        # past the old site and match the actual historical later diagnostics.
        replayed = {"original": audit_actual(emitter, args.manifest.absolute(), original,
                                             workspace, args.emitter_sha256,
                                             observed["original_actual_audit"])}
        for case in observed["mutations"]:
            d = out / case["name"]
            mp = verify_prepared_case(d, context, case)
            replayed[case["name"]] = audit_actual(emitter, mp, d, workspace, args.emitter_sha256, case)
            verify_prepared_case(d, context, case)
        require(validate_context(args.manifest, observed, base_bytes, surface_bytes) == context,
                "original manifest/context changed after replay")
        require(verify_full_replay_workspace(context, observed) == workspace,
                "original full workspace changed after replay")
        write_new(out / "replay-summary.json", serialized({"actual_native_calls": len(replayed),
                   "historical_exact_elf": args.emitter_sha256 == observed["actual_candidate_elf_sha256"],
                   "actual_all_ordinary_audits_match": True, "actual_emitter_sha256": args.emitter_sha256,
                   "actual_pre_and_post_full2267_workspace_verified": True, "actual_replayed": replayed, "source_or_Rust_runtime_executed": False}))
        print(json.dumps({"actual_native_audits_matched": len(replayed), "historical_exact_elf":
                          args.emitter_sha256 == observed["actual_candidate_elf_sha256"]}, sort_keys=True))
        return 0
    except (Refusal, OSError, ValueError, KeyError, TypeError) as err:
        print(f"refused: {err}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
