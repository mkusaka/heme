#!/usr/bin/env python3
"""Compare two pinned native Blood2rs emitters on authenticated report inputs.

The controls are explicit synthetic copies of one actual compiler facts report,
not new compiler evidence. Only the local native translation entry points
(--audit and optional --manifest) are invoked; generated Rust is not executed.
No source, original reports, binaries, or manifest is edited.
"""
from __future__ import annotations

import argparse
import copy
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import stat
import sys
import time

sys.dont_write_bytecode = True

HERE = Path(__file__).resolve().parent
GUARD = HERE.parents[3] / "instance-perf" / "profile_static_instance.py"
# Public repository's existing bounded subprocess helper, not a private tool.
GUARD_SHA256 = "aef9959bdf1428e6a15b17c8bce2d845286eabad9176ca71f453ab83a37b667f"
COMPILER = "c3b7430d145ebedb7248e0b92a86780d14c8c211"
MIB = 1024**2
SKIP = {".git", ".blood", "__pycache__"}
HEX = re.compile(r"[0-9a-f]{64}\Z")


def need(ok, reason):
    if not ok:
        raise ValueError(reason)


def digest_bytes(data):
    return hashlib.sha256(data).hexdigest()


def digest_file(path):
    path = Path(path)
    before = path.lstat()
    need(stat.S_ISREG(before.st_mode) and not path.is_symlink(), f"nonregular input: {path}")
    with path.open("rb") as stream:
        opened = os.fstat(stream.fileno())
        value = hashlib.file_digest(stream, "sha256").hexdigest()
        after = os.fstat(stream.fileno())
    current = path.lstat()
    identity = lambda s: (s.st_dev, s.st_ino, s.st_size, s.st_mtime_ns)
    need(identity(before) == identity(opened) == identity(after) == identity(current),
         f"input changed during digest: {path}")
    return value


def pin(path, sha256):
    path = Path(path)
    need(path.is_absolute() and path.resolve(strict=True) == path and HEX.fullmatch(sha256 or ""),
         f"noncanonical path/digest: {path}")
    need(digest_file(path) == sha256, f"SHA-256 mismatch: {path}")
    return path


def strict_pairs(pairs):
    value = {}
    for key, item in pairs:
        need(key not in value, f"duplicate key in authenticated original: {key}")
        value[key] = item
    return value


def bad_constant(text):
    raise ValueError(f"non-RFC8259 constant: {text}")


DECODER = json.JSONDecoder(object_pairs_hook=strict_pairs, parse_constant=bad_constant)


def load_original(path):
    return DECODER.decode(Path(path).read_bytes().decode("utf-8", errors="strict"))


def encode_json(value):
    return (json.dumps(value, ensure_ascii=True, sort_keys=True, indent=2, allow_nan=False) + "\n").encode()


def write_json(path, value):
    with Path(path).open("xb") as stream:
        stream.write(encode_json(value))


def safe_fragment(name):
    return bool(name) and name not in (".", "..") and all(
        32 <= ord(c) < 127 and c not in ('"', "\\", "/") for c in name
    )


def safe_relative(relative):
    return isinstance(relative, str) and all(safe_fragment(p) for p in relative.split("/"))


def workspace_manifest(root):
    """Mirror the native v1 workspace digest, including its skip/symlink rules."""
    root = Path(root)
    need(root.is_absolute() and root.resolve(strict=True) == root and root.is_dir(), "canonical workspace root")
    rows = {}

    def walk(directory, parts, depth):
        need(depth <= 96, "workspace depth exceeds native guard")
        with os.scandir(directory) as entries:
            for entry in entries:
                if entry.name in SKIP:
                    continue
                need(safe_fragment(entry.name), "unsafe workspace path fragment")
                relative = "/".join((*parts, entry.name))
                path = Path(entry.path)
                mode = path.lstat().st_mode
                need(not stat.S_ISLNK(mode), f"workspace symlink: {relative}")
                if stat.S_ISDIR(mode):
                    walk(path, (*parts, entry.name), depth + 1)
                elif entry.name.endswith(".blood") or entry.name == "package.lock":
                    rows[relative] = digest_file(path)

    walk(root, (), 0)
    need(bool(rows), "empty workspace source map")
    return rows


def workspace_digest(rows):
    return digest_bytes(json.dumps(rows, sort_keys=True, separators=(",", ":"), ensure_ascii=True).encode())


class Inputs:
    def __init__(self, path, sha256, relative):
        self.path = pin(path, sha256)
        self.sha256 = sha256
        raw = self.path.read_bytes()
        need(digest_bytes(raw) == sha256, "authenticated manifest bytes changed")
        self.manifest = DECODER.decode(raw.decode("utf-8", errors="strict"))
        m = self.manifest
        need(type(m) is dict and m.get("version") == 1 and type(m.get("files")) is list and m["files"],
             "native manifest schema")
        self.root = Path(m["workspace_root"])
        self.sources = workspace_manifest(self.root)
        need(workspace_digest(self.sources) == m.get("workspace_sha256"), "native workspace digest mismatch")
        sem = m.get("semantic_exporter_sha256") or m.get("exporter_sha256")
        syn = m.get("syntax_exporter_sha256") or m.get("exporter_sha256")
        need(HEX.fullmatch(sem or "") and HEX.fullmatch(syn or "") and sem == m.get("exporter_sha256"),
             "split producer identity")
        self.semantic_exporter = sem
        self.syntax_exporter = syn
        self.files = {}
        for i, desc in enumerate(m["files"]):
            rel = desc["relative"]
            need(safe_relative(rel) and rel in self.sources and rel not in self.files, "exact selected source path")
            source = pin(desc["source"], self.sources[rel])
            need(source == self.root / rel, "source path/relative mismatch")
            pin(desc["syntax"], desc["syntax_sha256"])
            pin(desc["facts"], desc["facts_sha256"])
            self.files[rel] = (i, desc)
        if relative is None:
            need(len(self.files) == 1, "--control-file is required for a multi-file manifest")
            relative = next(iter(self.files))
        need(relative in self.files, "control file not selected")
        self.relative = relative
        self.index, self.descriptor = self.files[relative]

    def verify(self):
        pin(self.path, self.sha256)
        need(workspace_manifest(self.root) == self.sources, "original workspace changed")
        for rel, (_, desc) in self.files.items():
            pin(desc["source"], self.sources[rel])
            pin(desc["syntax"], desc["syntax_sha256"])
            pin(desc["facts"], desc["facts_sha256"])

    def synthetic_manifest(self, facts_path, facts_sha256):
        result = copy.deepcopy(self.manifest)
        result["files"][self.index]["facts"] = str(facts_path)
        result["files"][self.index]["facts_sha256"] = facts_sha256
        return result


def skip_ws(text, n):
    while n < len(text) and text[n] in " \t\r\n":
        n += 1
    return n


def top_members(text):
    """Return original decoded fields and character ranges; no reserialization."""
    n = skip_ws(text, 0)
    need(n < len(text) and text[n] == "{", "original facts object required")
    start = n
    n = skip_ws(text, n + 1)
    fields = {}
    if n < len(text) and text[n] != "}":
        while True:
            key, n = DECODER.raw_decode(text, n)
            need(type(key) is str and key not in fields, "duplicate original top-level key")
            n = skip_ws(text, n)
            need(n < len(text) and text[n] == ":", "original member separator")
            a = skip_ws(text, n + 1)
            value, b = DECODER.raw_decode(text, a)
            fields[key] = (value, a, b)
            n = skip_ws(text, b)
            if n < len(text) and text[n] == "}":
                break
            need(n < len(text) and text[n] == ",", "original member delimiter")
            n = skip_ws(text, n + 1)
    need(n < len(text) and text[n] == "}" and skip_ws(text, n + 1) == len(text),
         "original complete single JSON object")
    return fields, start, n


def build_controls(raw):
    """Deterministic byte insertions. Expectations are tested by actual CLI, not Python."""
    text = raw.decode("utf-8", errors="strict")
    fields, lo, hi = top_members(text)
    need(type(fields.get("expressions", (None,))[0]) is list and type(fields.get("calls", (None,))[0]) is list,
         "original must contain both actual arrays")
    byte_at = lambda n: len(text[:n].encode("utf-8"))
    lo, hi = byte_at(lo + 1), byte_at(hi)

    def insert(offset, data):
        return {"offset": offset, "insert_hex": data.hex()}

    cases = [
        ("shadow-expressions-wrong-kind", insert(lo, b'"expressions":false,'), "unchanged"),
        ("shadow-expressions-bad-semantic-row", insert(lo, b'"expressions":[{"caller":"shadowed-invalid"}],'), "unchanged"),
        ("shadow-calls-wrong-kind", insert(lo, b'"calls":null,'), "unchanged"),
        ("escaped-final-expressions-wrong-kind", insert(hi, b',"\\u0065xpressions":false'), "identity"),
        ("escaped-final-calls-wrong-kind", insert(hi, b',"\\u0063alls":false'), "identity"),
        ("shadowed-array-malformed", insert(lo, b'"expressions":[,],'), "json"),
        ("shadowed-escaped-value-malformed", insert(lo, b'"calls":"\\uXYZ0",'), "json"),
        ("identity-plus-malformed-tail", insert(hi, b',"version":9,"unknown":[}'), "json"),
        ("concatenated-doc", insert(len(raw), b'\n{}\n'), "json"),
        ("last-nonstreamed-version", insert(hi, b',"version":2'), "identity"),
        ("nonobject-array", {"replacement_hex": b"[]\n".hex()}, "identity"),
        ("depth127-unknown", insert(hi, b',"unknown":' + b"[" * 127 + b"0" + b"]" * 127), "ordinary-parity"),
        ("depth128-unknown", insert(hi, b',"unknown":' + b"[" * 128 + b"0" + b"]" * 128), "ordinary-parity"),
    ]
    # Locate one actual authored row with an existing args member using raw
    # character ranges. No assumption that a malformed final args is rejected
    # in all source scopes: some graphs have no detached rows.
    chosen = None
    array_start, array_end = fields["expressions"][1:]
    n = skip_ws(text, array_start + 1)
    while n < array_end and text[n] != "]":
        row, end = DECODER.raw_decode(text, n)
        if type(row) is dict and "args" in row:
            chosen = (byte_at(n + 1), byte_at(end - 1))
            break
        n = skip_ws(text, end)
        if text[n] == "]":
            break
        need(text[n] == ",", "actual array row delimiter")
        n = skip_ws(text, n + 1)
    omissions = []
    if chosen is not None:
        cases.extend([
            ("nested-row-shadow-args-wrongkind", insert(chosen[0], b'"args":false,'), "unchanged"),
            ("nested-row-final-args-wrongkind", insert(chosen[1], b',"\\u0061rgs":false'), "ordinary-parity"),
        ])
    else:
        omissions = [{"case": c, "reason": "no original expression row has an args member"} for c in
                     ("nested-row-shadow-args-wrongkind", "nested-row-final-args-wrongkind")]
    return [{"name": n, "edit": e, "expected": x} for n, e, x in cases], omissions, {
        k: v[0] for k, v in fields.items() if k in ("source_file", "source_sha256", "compiler_sha",
                                                  "workspace_sha256", "exporter_sha256", "schema", "version")
    }


def mutate(raw, edit):
    if "replacement_hex" in edit:
        return bytes.fromhex(edit["replacement_hex"]), False
    offset, extra = edit["offset"], bytes.fromhex(edit["insert_hex"])
    need(0 <= offset <= len(raw) and extra, "exact insertion range")
    changed = raw[:offset] + extra + raw[offset:]
    need(changed[offset:offset + len(extra)] == extra and changed[:offset] + changed[offset + len(extra):] == raw,
         "inverse exact insertion")
    return changed, True


def load_guard(path):
    path = pin(path, GUARD_SHA256)
    spec = importlib.util.spec_from_file_location("exact_profile_guard", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    pin(path, GUARD_SHA256)
    return mod


def check_start(guard, o, args):
    need(guard.available() >= args.start_ram_mib * MIB and shutil.disk_usage(o).free >= args.start_disk_mib * MIB,
         "resource start guard (no converter launched)")


def run_one(guard, args, inputs, elf, manifest, manifest_sha, out, mode, roots, synthetic=None):
    check_start(guard, out.parent, args)
    inputs.verify()
    pin(elf["path"], elf["sha256"])
    pin(manifest, manifest_sha)
    if synthetic:
        pin(synthetic["path"], synthetic["sha256"])
    out.mkdir(mode=0o700)
    (out / "home").mkdir()
    (out / "tmp").mkdir()
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "HOME": str(out / "home"),
           "TMPDIR": str(out / "tmp"), "BLOOD_JOBS": "1", "BLOOD_THREADS": "1",
           "BLOOD_OFFLINE": "1", "RUST_BACKTRACE": "0"}
    target = out / ("audit.json" if mode == "--audit" else "generated.rs")
    argv = ["/usr/bin/nice", "-n", "19", str(elf["path"]), mode, str(manifest), str(target), *roots]
    result = guard.controlled(argv, inputs.root, env, out, args.timeout, args.as_mib,
                              args.stop_ram_mib, args.stop_disk_mib)
    inputs.verify()
    pin(elf["path"], elf["sha256"])
    pin(manifest, manifest_sha)
    if synthetic:
        pin(synthetic["path"], synthetic["sha256"])
    result.update({"actual_elf_sha256": elf["sha256"], "manifest_sha256": manifest_sha,
                   "source_and_all_original_inputs_unchanged": True, "actual_mode": mode,
                   "actual_requested_roots": roots, "command_sha256": digest_file(out / "command.json"),
                   "stdout_sha256": digest_file(out / "stdout.json"), "stderr_sha256": digest_file(out / "stderr.log"),
                   "output_sha256": digest_file(target) if target.is_file() else None,
                   "no_application_or_rust_execution": True})
    status = "nonordinary"
    if result["guard"] is None and result["exit_signal"] is None:
        if mode == "--audit" and target.is_file() and result["exit_code"] in (0, 1):
            audit = load_original(target)
            need(audit.get("workspace_sha256") == inputs.manifest["workspace_sha256"]
                 and audit.get("semantic_exporter_sha256") == inputs.semantic_exporter
                 and audit.get("syntax_exporter_sha256") == inputs.syntax_exporter
                 and audit.get("source_files") == len(inputs.manifest["files"])
                 and (not roots or audit.get("requested_roots") == roots)
                 and set(audit["emitted"]) <= set(audit["selected"]), "actual audit identity")
            status = "audit"
        elif mode == "--manifest" and target.is_file() and result["exit_code"] == 0:
            with target.open("rb") as stream:
                need(stream.read(len(b"// Blood-native blood2rs output;")) == b"// Blood-native blood2rs output;", "actual generated Rust prefix")
            status = "generated"
        elif not target.exists() and result["exit_code"] == 2:
            status = "import-refusal"
    result["actual_status"] = status
    write_json(out / "result.json", result)
    return result


def compare_pair(base, tuned):
    keys = ("exit_code", "actual_status", "output_sha256", "stdout_sha256", "stderr_sha256")
    status = base["actual_status"]
    ordinary = (status == "audit" and base["exit_code"] in (0, 1) and base["output_sha256"] is not None) or (
        status == "generated" and base["exit_code"] == 0 and base["output_sha256"] is not None) or (
        status == "import-refusal" and base["exit_code"] == 2 and base["output_sha256"] is None)
    need(ordinary and all(base[k] == tuned[k] for k in keys),
         "actual ordinary exit/output/stdout/stderr parity refused")
    return {k: base[k] for k in keys}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("baseline", "tuned"):
        parser.add_argument(f"--{name}-elf", type=Path, required=True)
        parser.add_argument(f"--{name}-sha256", required=True)
    parser.add_argument("--manifest", type=Path, required=True)
    parser.add_argument("--manifest-sha256", required=True)
    parser.add_argument("--control-file")
    parser.add_argument("--root", action="append", default=[])
    parser.add_argument("--check-generated", action="store_true")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--guard-module", type=Path, default=GUARD)
    parser.add_argument("--as-mib", type=int, required=True)
    parser.add_argument("--start-ram-mib", type=int, default=7200)
    parser.add_argument("--stop-ram-mib", type=int, default=5632)
    parser.add_argument("--start-disk-mib", type=int, default=6144)
    parser.add_argument("--stop-disk-mib", type=int, default=5120)
    parser.add_argument("--timeout", type=int, default=300)
    parser.add_argument("--max-total-seconds", type=int, default=1800)
    parser.add_argument("--max-control-mib", type=int, default=16)
    parser.add_argument("--case", action="append", default=[])
    parser.add_argument("--prepare-only", action="store_true")
    args = parser.parse_args()
    need(512 <= args.as_mib <= 65536 and 1 <= args.timeout <= 900 and args.timeout <= args.max_total_seconds <= 7200
         and 1 <= args.max_control_mib <= 64
         and 1024 <= args.stop_ram_mib < args.start_ram_mib
         and 1024 <= args.stop_disk_mib < args.start_disk_mib, "bounded resource settings")
    need(not args.check_generated or bool(args.root), "--check-generated requires an exact requested root")
    need(all(r and "\0" not in r for r in args.root) and len(set(args.root)) == len(args.root), "exact distinct roots")
    guard = load_guard(args.guard_module)
    check_start(guard, args.out.parent, args)
    inputs = Inputs(args.manifest, args.manifest_sha256, args.control_file)
    out = args.out
    need(out.is_absolute() and not out.exists() and out.parent.resolve(strict=True) == out.parent
         and out.resolve() == out and not out.is_relative_to(inputs.root), "fresh output outside original workspace")
    binaries = {}
    for name in ("baseline", "tuned"):
        path = getattr(args, name + "_elf")
        sha256 = getattr(args, name + "_sha256")
        pin(path, sha256)
        need(os.access(path, os.X_OK) and path.open("rb").read(4) == b"\x7fELF", "executable ELF input")
        binaries[name] = {"path": path, "sha256": sha256}
    need(binaries["baseline"]["sha256"] != binaries["tuned"]["sha256"], "distinct authenticated emitters")
    desc = inputs.descriptor
    actual_facts = pin(desc["facts"], desc["facts_sha256"])
    need(actual_facts.stat().st_size <= args.max_control_mib * MIB,
         "control report exceeds bounded synthetic-copy size; choose a smaller authenticated report")
    raw = actual_facts.read_bytes()
    need(digest_bytes(raw) == desc["facts_sha256"], "authenticated control facts changed while reading")
    cases, omissions, header = build_controls(raw)
    need(header.get("version") == 1 and header.get("schema") == 2 and header.get("compiler_sha") == COMPILER
         and header.get("source_file") == inputs.relative and header.get("source_sha256") == inputs.sources[inputs.relative],
         "actual control source and pinned compiler identity")
    if "workspace_sha256" in header:
        need(header["workspace_sha256"] == inputs.manifest["workspace_sha256"], "actual report workspace identity")
    if "exporter_sha256" in header:
        need(header["exporter_sha256"] == inputs.semantic_exporter, "actual report reader identity")
    if args.case:
        need(len(set(args.case)) == len(args.case) and all(n in {c["name"] for c in cases} for n in args.case),
             "requested case unavailable")
        cases = [c for c in cases if c["name"] in args.case]
    for c in cases:
        mutated, inverse = mutate(raw, c["edit"])
        c.update({"synthetic_facts_sha256": digest_bytes(mutated), "bytes": len(mutated),
                  "inverse_single_insertion_exact": inverse})
    out.mkdir(mode=0o700)
    write_json(out / "input.json", {"schema": "blood2rs-streaming-facts-import-verifier-v1",
                                    "authenticated_manifest_sha256": args.manifest_sha256,
                                    "workspace_sha256": inputs.manifest["workspace_sha256"],
                                    "control_file": inputs.relative, "actual_facts_sha256": desc["facts_sha256"],
                                    "baseline_elf_sha256": binaries["baseline"]["sha256"],
                                    "tuned_elf_sha256": binaries["tuned"]["sha256"], "cases": cases,
                                    "unavailable_controls": omissions, "roots": args.root,
                                    "generated_parity_requested": args.check_generated,
                                    "as_mib": args.as_mib, "start_ram_mib": args.start_ram_mib,
                                    "stop_ram_mib": args.stop_ram_mib, "start_disk_mib": args.start_disk_mib,
                                    "stop_disk_mib": args.stop_disk_mib, "timeout": args.timeout,
                                    "max_total_seconds": args.max_total_seconds,
                                    "prepare_only": args.prepare_only, "synthetic_not_compiler_evidence": True})
    if args.prepare_only:
        print("PREPARED", digest_file(out / "input.json"))
        return
    events = []
    started = time.monotonic()
    def event(row):
        events.append(row)
        with (out / "events.jsonl").open("a", encoding="utf-8") as stream:
            stream.write(json.dumps(row, sort_keys=True) + "\n")
    def pair(directory, manifest, mh, mode, synthetic=None):
        directory.mkdir(mode=0o700)
        results = {}
        for name, b in binaries.items():
            need(time.monotonic() - started + args.timeout <= args.max_total_seconds, "sequence time guard (no next converter launched)")
            results[name] = run_one(guard, args, inputs, b, manifest, mh, directory / name, mode, args.root, synthetic)
        observed = compare_pair(results["baseline"], results["tuned"])
        observed["baseline_result_sha256"] = digest_file(directory / "baseline/result.json")
        observed["tuned_result_sha256"] = digest_file(directory / "tuned/result.json")
        write_json(directory / "comparison.json", observed)
        return observed
    original = None
    prior_generated = None
    try:
        control = out / "original"
        control.mkdir(mode=0o700)
        original = pair(control / "audit", inputs.path, inputs.sha256, "--audit")
        need(original["actual_status"] == "audit", "original control did not produce an actual audit")
        if args.check_generated:
            need(original["exit_code"] == 0 and load_original(control / "audit/baseline/audit.json").get("emission_ok") is True,
                 "positive root requires an actual successful audit")
            prior_generated = pair(control / "emit", inputs.path, inputs.sha256, "--manifest")
            need(prior_generated["actual_status"] == "generated", "positive root did not generate Rust")
        event({"case": "unchanged-original", "audit": original, "generated": prior_generated})
        for c in cases:
            work = out / c["name"]
            work.mkdir(mode=0o700)
            changed, inverse = mutate(raw, c["edit"])
            need(digest_bytes(changed) == c["synthetic_facts_sha256"] and inverse == c["inverse_single_insertion_exact"],
                 "exact prepared synthetic bytes")
            facts = work / "synthetic-facts.json"
            with facts.open("xb") as stream:
                stream.write(changed)
            manifest = work / "manifest.json"
            write_json(manifest, inputs.synthetic_manifest(facts, c["synthetic_facts_sha256"]))
            mh = digest_file(manifest)
            synthetic = {"path": facts, "sha256": c["synthetic_facts_sha256"]}
            audit = pair(work / "audit", manifest, mh, "--audit", synthetic)
            expected = c["expected"]
            generated = None
            if expected == "unchanged":
                need(all(audit[k] == original[k] for k in ("exit_code", "actual_status", "output_sha256", "stdout_sha256", "stderr_sha256")),
                     "shadowed value changed actual original behavior")
                if args.check_generated:
                    generated = pair(work / "emit", manifest, mh, "--manifest", synthetic)
                    need(all(generated[k] == prior_generated[k] for k in ("exit_code", "actual_status", "output_sha256", "stdout_sha256", "stderr_sha256")),
                         "shadowed value changed original generated Rust")
            elif expected in ("identity", "json"):
                message = ("facts identity mismatch" if expected == "identity" else "facts JSON refused") + " " + inputs.relative + "\n"
                need(audit["actual_status"] == "import-refusal" and audit["exit_code"] == 2
                     and audit["output_sha256"] is None and
                     (work / "audit/baseline/stderr.log").read_bytes() == message.encode(),
                     "precise expected import refusal did not occur")
            else:
                need(expected == "ordinary-parity", "unknown expectation")
            event({"case": c["name"], "expected": expected, "manifest_sha256": mh, "audit": audit, "generated": generated})
    except Exception as exc:
        write_json(out / "partial-summary.json", {"actual_completed_events": events,
                                                  "all_requested_cases_passed": False,
                                                  "observed_failure": str(exc),
                                                  "no_performance_or_unverified_parity_claim": True})
        raise
    inputs.verify()
    for b in binaries.values():
        pin(b["path"], b["sha256"])
    write_json(out / "summary.json", {"actual_completed_events": events, "actual_elapsed_seconds": time.monotonic() - started,
                                      "all_requested_cases_passed": len(events) == len(cases) + 1,
                                      "unavailable_controls": omissions, "all_original_inputs_unchanged": True,
                                      "no_application_or_rust_execution": True, "no_performance_or_whole_app_claim": True})
    print("VERIFIED", digest_file(out / "summary.json"))


if __name__ == "__main__":
    main()
