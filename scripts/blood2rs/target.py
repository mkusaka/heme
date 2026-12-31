#!/usr/bin/env python3
"""Check a pinned Blood workspace or translate and verify a package slice. See targets/README.md."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib

import bparse
from target_closure import Closure, Target, TargetError, digest, relative, snapshot, wire
from budget_policy import BudgetError


HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
UPSTREAM = tomllib.loads((REPO / "conformance/upstream.toml").read_text())
BLOOD = UPSTREAM["commit"]
VERSION = UPSTREAM["tag"].removeprefix("v")


def save(path, data):
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n")
    tmp.replace(path)


def run(out, name, cmd, cwd, env=None):
    stdout = out / (name + ".stdout")
    stderr = out / (name + ".stderr")
    with stdout.open("wb") as log, stderr.open("wb") as errors:
        result = subprocess.run(list(map(str, cmd)), cwd=cwd, env=env, stdout=log, stderr=errors)
    if result.returncode:
        raise TargetError(f"{name} exited {result.returncode}; see {out}/{name}.*")
    return stdout.read_text()


def progress(receipt, closure):
    """Counts refer to files unless the key explicitly says declarations."""
    receipt["files"] = closure.manifest()
    receipt["root_files"] = len(closure.roots | {d.path for d in closure.entries})
    receipt["root_declarations"] = len(closure.entries)
    receipt["selected_files"] = len(receipt["files"])
    receipt["added_declarations"] = len(closure.selected - closure.entries)
    if closure.test_files:
        receipt["test_selection"] = closure.test_selection()


def output_paths(target, sources, out_name):
    """Detect colliding test-module basenames before writing generated files."""
    result = {}
    occupied = {"mods.rs": "module index", "lib.rs": "crate root"}
    for path in sorted(sources):
        rel = path.removeprefix(target.package + "/")
        dest = out_name(rel)
        if dest in occupied:
            raise TargetError(f"output collision at {dest}: {path} and {occupied[dest]}")
        result[path] = dest
        occupied[dest] = path
    return result


def dependency_graph(reports):
    """Describe direct compiler observations, keeping provenance and absent locations."""
    edges = {}
    for file, rows in sorted(reports.items()):
        for row in rows:
            caller, name, kind, provenance = (row.get(k) for k in
                                              ("caller", "name", "kind", "provenance"))
            if not all(isinstance(k, str) and k for k in (caller, name, kind, provenance)):
                raise TargetError(f"{file}: incomplete typed reference")
            anchor = tuple(row.get(k) for k in ("file", "start", "end"))
            key = (file, caller, name, kind, anchor)
            if key not in edges:
                definition = (dict(zip(("file", "start", "end"), anchor))
                              if row["status"] == "item_anchor" else None)
                edges[key] = {"source": file, "caller": caller, "name": name, "kind": kind,
                              "definition": definition, "provenance": Counter()}
            edges[key]["provenance"][provenance] += 1
    return sorted(edges.values(), key=lambda edge: json.dumps(edge, sort_keys=True))


def leaf_manifest(target, raw):
    """Allow only a dependency-free, explicitly capability-free library."""
    from target_workspace import array, fields, string
    tokens = bparse.lex(raw.decode())
    if not tokens or tokens[0].v != "Package":
        raise TargetError("expected a literal Package manifest")
    record = fields(tokens, "Package")
    extra = record.keys() - {"name", "version", "caps", "batches"}
    if extra or "caps" not in record or array(record, "caps"):
        raise TargetError("@package requires caps: [] and no dependencies, FFI, entry or platform fields")
    if string(record, "name") != target.namespace:
        raise TargetError("package name and namespace must match")
    return raw


def checked_package(status, returncode, expected):
    """A load failure may request more sources. Only a matching check can pass."""
    if (not isinstance(status, dict) or status.get("stage") not in ("load", "check")
            or not isinstance(status.get("diagnostics"), list)
            or any(not isinstance(d, str) for d in status["diagnostics"])):
        raise TargetError("unexpected compiler result")
    if returncode and status.get("ok") is False and status["diagnostics"]:
        return False
    if (returncode or status.get("ok") is not True or status["stage"] != "check"
            or status["diagnostics"] or status.get("packages") != [expected]):
        raise TargetError(f"compiler did not check exactly {expected}")
    return True


def checked_stage(out, compiler, closure, receipt):
    root = out / "pinned"
    target = closure.target
    package = root / target.package
    package.mkdir(parents=True)
    if target.full_package:
        manifest = leaf_manifest(target, closure.package_manifest)
    else:
        name = target.namespace.split(".")[0]
        manifest = f'Package {{ name: "{name}", version: "0.1.0", caps: [] }}\n'.encode()
    (package / "package.blood").write_bytes(manifest)
    receipt["package_manifest"] = {"original": target.full_package, "sha256": digest(manifest)}
    (root / "workspace.blood").write_text(
        f'Workspace {{ toolchain: "{VERSION}", members: ["{target.package}"] }}\n')
    subprocess.run(["git", "init", "-q", str(root)], check=True)
    receipt["rounds"] = closure.history
    receipt["roots"] = [*sorted(closure.roots), *(f"{p}::{n}" for p, n in target.symbols)]
    receipt["input_files"] = len(closure.files)
    for i in range(64):
        closure.stage(root)
        progress(receipt, closure)
        save(out / "receipt.json", receipt)
        check = subprocess.run(
            [str(compiler), "check", "--offline", "--all-errors", "--json",
             "--db", str(out / "check-db")], cwd=root, capture_output=True)
        (out / f"check-{i}.json").write_bytes(check.stdout)
        (out / f"check-{i}.stderr").write_bytes(check.stderr)
        status = wire(check.stdout)
        expected = target.namespace if target.full_package else target.namespace.split(".")[0]
        if checked_package(status, check.returncode, expected):
            closure.verify_test_selection()
            receipt["checked"] = True
            receipt["checked_root"] = status.get("roots")
            save(out / "receipt.json", receipt)
            return
        if not closure.include_requested(status.get("diagnostics", [])):
            raise TargetError(f"unresolved dependencies or diagnostics; see {out}/check-{i}.json")
    raise TargetError("dependency closure exceeded 64 rounds")


def inspect_sources(closure):
    """Separate std names in call and value positions; neither implies support."""
    import b2r
    refs = {"calls": Counter(), "values": Counter()}
    tests = []
    for path, data in closure.sources().items():
        try:
            items, _ = bparse.parse_src(data.decode(), strict=True)
        except bparse.SyntaxErr as err:
            raise TargetError(f"{path}: {err}") from err
        for it in items:
            if it.k == "test":
                tests.append({"source": path, "start": it.start, "end": it.end,
                              "blood": f"{it.ns}.{it.name}" if it.ns else it.name,
                              "rust_fn": b2r.snake(it.name)})
        nodes = list(b2r.walk(items))
        calls = {id(n.f) for n in nodes if n.k == "call"}
        parts = {id(n.e) for n in nodes if n.k == "dot"}
        for n in nodes:
            if n.k == "dot" and id(n) not in parts:
                full = b2r.dotted(n)
                if full.startswith("std."):
                    refs["calls" if id(n) in calls else "values"][full] += 1
    return refs, tests


def check_references(root, sources, std, rows):
    """Resolve typed definition anchors within the checked source snapshot.

    A definition anchor is NOT an expression or the call site. The compiler
    may record references without an item location; report those as such.
    """
    counts = Counter()
    for row in rows:
        path, start, end = (row.get(key) for key in ("file", "start", "end"))
        if row.get("status") == "location_unavailable" and (path, start, end) == (None, None, None):
            counts["location_unavailable"] += 1
            continue
        if (row.get("status") != "item_anchor" or not isinstance(path, str)
                or type(start) is not int or type(end) is not int):
            raise TargetError("malformed compiler definition anchor")
        resolved = (root / path).resolve()
        if not resolved.is_relative_to(root):
            raise TargetError(f"definition outside workspace: {path}")
        rel = resolved.relative_to(root).as_posix()
        data = sources.get(rel, std.get(rel))
        if data is None or not 0 <= start < end <= len(data) or not data[start:end].decode().strip():
            raise TargetError(f"invalid or unstaged definition: {path}:{start}..{end}")
        row["file"] = rel
        counts["std" if rel in std else "local"] += 1
    return dict(counts)


def validate_rows(report, keys, path, data, *, syntax):
    for key in keys:
        rows = report.get(key)
        if not isinstance(rows, list):
            raise TargetError(f"{path}: missing {key} array")
        for row in rows:
            if not isinstance(row, dict):
                raise TargetError(f"{path}: expected object in {key}")
            start, end = row.get("start"), row.get("end")
            if (type(start) is not int or type(end) is not int
                    or not 0 <= start <= end <= len(data) or (not syntax and start == end)
                    or any(i < len(data) and data[i] & 0xc0 == 0x80 for i in (start, end))):
                raise TargetError(f"{path}: invalid UTF-8 span in {key}")
            if not syntax:
                if row.get("file") != path:
                    raise TargetError(f"{path}: unexpected source in {key}")
                if key == "expressions" and row.get("phase") not in ("typed", "checked"):
                    raise TargetError(f"{path}: invalid compiler phase")


def validate_report(report, path, data, *, new_value_body=False):
    if (not isinstance(report, dict) or type(report.get("version")) is not int
            or report["version"] != 1 or type(report.get("schema")) is not int or report["schema"] != 2
            or report.get("compiler_sha") != BLOOD):
        raise TargetError(f"{path}: expected pinned compiler facts schema 2")
    if report.get("source_file") != path or report.get("source_sha256") != digest(data):
        raise TargetError(f"{path}: stale or mismatched compiler report")
    validate_rows(report, ("calls", "expressions"), path, data, syntax=False)
    from checked_facts import condition_records, value_body_provenance, is_value_body_patch, FactsError
    try:
        condition_records(report, path, data)
        value_body_provenance(report,path,data,required=new_value_body or
                              is_value_body_patch(report.get("adapter_patch_sha256")))
    except FactsError as exc:
        raise TargetError(str(exc)) from exc
    for key in ("references", "bodies"):
        if not isinstance(report.get(key), list) or not all(isinstance(r, dict) for r in report[key]):
            raise TargetError(f"{path}: expected compiler {key}")


def validate_surface(surface, path, data):
    if (not isinstance(surface, dict) or type(surface.get("version")) is not int
            or surface["version"] != 1 or type(surface.get("source_bytes")) is not int
            or surface.get("file") != path or surface.get("source_sha256") != digest(data)
            or surface.get("source_bytes") != len(data)):
        raise TargetError(f"{path}: stale or mismatched syntax report")
    validate_rows(surface, ("declarations", "expressions", "patterns", "types"), path, data, syntax=True)


def read_export(previous, files, receipt):
    """Reuse only trusted local, intact export-only results for this exact target.

    File locations are derived from the fresh selection, never from JSON.
    The manifest and receipt must independently match the raw bytes. These
    digests detect stale inputs, not tampering with the entire trusted cache.
    """
    from checked_facts import workspace_digest

    def read(path):
        if path.resolve() != path or not path.is_file():
            raise TargetError(f"invalid or linked export path: {path}")
        return path.read_bytes()

    prior = wire(read(previous / "receipt.json"))
    manifest_bytes = read(previous / "native" / "manifest.json")
    manifest = wire(manifest_bytes)
    if not isinstance(prior, dict) or prior.get("status") != "exported" or prior.get("checked") is not True:
        raise TargetError("reuse requires a completed --export-only run")
    for name in ("revision", "spec_sha256", "compiler_sha", "compiler_sha256",
                 "workspace_sha256", "exporter_sha256", "adapter_patch_sha256"):
        if not receipt.get(name) or prior.get(name) != receipt[name]:
            raise TargetError(f"reused export differs in {name}")
    root = previous / "pinned"
    if root.resolve() != root or workspace_digest(root) != receipt["workspace_sha256"]:
        raise TargetError("reused workspace changed")
    if (not isinstance(manifest, dict) or manifest.get("version") != 1
            or manifest.get("workspace_root") != str(root)
            or manifest.get("workspace_sha256") != receipt["workspace_sha256"]
            or manifest.get("exporter_sha256") != receipt["exporter_sha256"]
            or not isinstance(manifest.get("files"), list)
            or len(manifest["files"]) != len(files)):
        raise TargetError("reused native manifest does not match")
    source_stats = prior.get("facts")
    if not isinstance(source_stats, dict) or set(source_stats) != set(files):
        raise TargetError("reused report file set differs")
    result = {}
    for path, row in zip(sorted(files), manifest["files"], strict=True):
        if (not isinstance(row, dict) or row.get("relative") != path
                or row.get("source") != str(root / path)
                or not isinstance(source_stats[path], dict)):
            raise TargetError(f"{path}: invalid reused manifest entry")
        for kind in ("syntax", "facts"):
            candidate = previous / "native" / path / (kind + ".json")
            raw = read(candidate)
            sha = digest(raw)
            field = kind + "_sha256"
            if (row.get(kind) != str(candidate) or row.get(field) != sha
                    or source_stats[path].get(field) != sha):
                raise TargetError(f"{path}: reused {kind} bytes or path differ")
            if kind == "syntax":
                validate_surface(wire(raw), path, files[path])
            else:
                result[path] = wire(raw)
                validate_report(result[path], path, files[path])
    receipt["reused_manifest_sha256"] = digest(manifest_bytes)
    return result


def read_checked_import(directory, files, receipt):
    """Read a trusted, detached compiler export from this exact workspace.

    This does not run the reader, authenticate arbitrary third-party JSON,
    or certify a successful source check. The caller must freshly check the
    staged original sources and validate the raw reports before writing a
    normal export-only receipt. The manifest binds the audited producer,
    patch, dependency bytes, and every report's unmodified raw bytes.
    """
    def read(path):
        if path.resolve() != path or not path.is_file():
            raise TargetError(f"invalid or linked imported report: {path}")
        return path.read_bytes()

    manifest_bytes = read(directory / "reports.json")
    manifest = wire(manifest_bytes)
    if (not isinstance(manifest, dict) or type(manifest.get("schema")) is not int
            or manifest["schema"] != 1 or not isinstance(manifest.get("files"), list)
            or len(manifest["files"]) != len(files)):
        raise TargetError("invalid imported report manifest or file set")
    identity = ("compiler_sha", "workspace_sha256", "adapter_patch_sha256", "exporter_sha256")
    for name in identity:
        if not receipt.get(name) or manifest.get(name) != receipt[name]:
            raise TargetError(f"imported report differs in {name}")
    result, locations = {}, {directory / "reports.json"}
    for path, row in zip(sorted(files), manifest["files"], strict=True):
        if (not isinstance(row, dict) or row.get("relative") != path
                or ("source_sha256" in row and row["source_sha256"] != digest(files[path]))):
            raise TargetError(f"{path}: invalid imported manifest entry")
        result[path] = {}
        for kind in ("facts", "syntax"):
            candidate = directory / relative(row.get(kind))
            if candidate in locations:
                raise TargetError(f"{path}: repeated imported report path")
            locations.add(candidate)
            raw = read(candidate)
            if row.get(kind + "_sha256") != digest(raw):
                raise TargetError(f"{path}: imported {kind} bytes differ")
            report = wire(raw)
            if kind == "facts":
                validate_report(report, path, files[path])
                for name in identity:
                    if report.get(name) != receipt[name]:
                        raise TargetError(f"{path}: imported report differs in {name}")
            else:
                validate_surface(report, path, files[path])
            result[path][kind] = raw
    receipt["imported_report_manifest_sha256"] = digest(manifest_bytes)
    return result


def batch_wrapper_for(patch_sha):
    from checked_facts import is_value_body_patch
    return HERE/"experimental/compiler-facts"/(
        "run-v2.3-value-batch.py" if is_value_body_patch(patch_sha) else "run-v2.2-batch.py")


def export(out, exporter, patch, files, std, receipt, *, native=False, reuse=None, imported=None, batch=False):
    """Export against exactly the source bytes which will be translated."""
    from checked_facts import workspace_digest, is_value_body_patch
    facts = out / "facts"
    if not native:
        facts.mkdir()
    root = out / "pinned"
    context = workspace_digest(root)
    receipt["workspace_sha256"] = context
    exe_hash = digest(exporter.read_bytes())
    if patch:
        receipt["adapter_patch_sha256"] = digest(patch.read_bytes())
    receipt["exporter_sha256"] = exe_hash
    new_value_body=is_value_body_patch(receipt.get("adapter_patch_sha256"))
    if new_value_body and not (batch or imported or reuse):
        raise TargetError("ValueBody reader uses a distinct new private query DB; use --batch-reader")
    cached = read_export(reuse, files, receipt) if reuse else None
    if batch:
        if imported or reuse or not patch or not files or receipt.get("checked") is not True:
            raise TargetError("batch requires a fresh checked stage and explicit reader and patch")
        directory=out/"batch-reader"
        wrapper=batch_wrapper_for(receipt.get("adapter_patch_sha256"))
        command=[sys.executable,"-E","-B",wrapper,"--checkout",root,"--reader",exporter,
                 "--patch",patch,"--out",directory]
        for path in sorted(files):command.extend(("--file",path))
        run(out,"batch-wrapper",command,root)
        raw_import=read_checked_import(directory,files,receipt)
        timing=wire((directory/"batch-timing.json").read_bytes())
        if (type(timing) is not dict or type(timing.get("reader_invocations")) is not int
                or timing["reader_invocations"]!=1 or timing.get("file_count")!=len(files)
                or type(timing.get("wall_seconds")) not in (float,int) or timing["wall_seconds"]<=0
                or (directory/"batch.exit").read_bytes()!=b"0\n"):
            raise TargetError("incomplete batch reader invocation evidence")
        receipt["batch_report_manifest_sha256"]=receipt.pop("imported_report_manifest_sha256")
        receipt["batch_raw_jsonl_sha256"]=digest((directory/"batch.stdout.jsonl").read_bytes())
        receipt["batch_timing"]=timing
        receipt["export_origin"]="fresh-batch-reader"
    elif imported:
        if not native or reuse or not patch or receipt.get("checked") is not True:
            raise TargetError("import requires freshly checked export-only stage with explicit reader and patch")
        raw_import = read_checked_import(imported, files, receipt)
        receipt["export_origin"] = "verified-imported-reports"
    else:
        raw_import = None
    stats = {}
    references = {}
    for path, data in sorted(files.items()):
        key = digest(path.encode())
        cmd = [exporter, root, out / "facts-db", path]
        env = dict(os.environ, BLOOD_STD_STORE="0", BLOOD_CACHE_DIR=str(out / "facts-cache"))
        report = (cached[path] if cached is not None else
                  wire(raw_import[path]["facts"]) if raw_import is not None else
                  wire(run(out, f"export-{key}", cmd, root, env)))
        validate_report(report, path, data,new_value_body=new_value_body)
        for field in ("workspace_sha256", "exporter_sha256", "adapter_patch_sha256"):
            if field in receipt:
                if field in report and report[field] != receipt[field]:
                    raise TargetError(f"{path}: mismatched {field} in compiler report")
                report[field] = receipt[field]
        if (root / path).read_bytes() != data:
            raise TargetError(f"{path}: compiler input changed")
        rows = report["references"]
        anchors = check_references(reuse / "pinned" if reuse else root, files, std, rows)
        references[path] = rows
        stats[path] = {k: len(report[k]) if k in report else None
                       for k in ("calls", "expressions", "references", "bodies")}
        stats[path]["anchors"] = anchors
        if report.get("schema_revision") == 1:
            stats[path]["conditions"] = len(report["conditions"])
        if "value_checked_bodies" in report:
            stats[path]["value_checked_bodies"]=list(report["value_checked_bodies"])
            stats[path]["access_body_observations"]=len(report["access_body_kinds"])
        if native:
            surface = (wire(raw_import[path]["syntax"]) if raw_import is not None else
                       wire(run(out, f"syntax-{key}", [*cmd, "--syntax"], root, env)))
            validate_surface(surface, path, data)
            # The Blood driver consumes the compiler's original wire format.
            # Validation, path canonicalization and digest enrichment are
            # recorded separately instead of modifying either report.
            directory = out / "native" / path
            directory.mkdir(parents=True)
            for name, prefix in (("syntax", "syntax"), ("facts", "export")):
                raw = (raw_import[path][name] if raw_import is not None else
                       (out / f"{prefix}-{key}.stdout").read_bytes())
                (directory / f"{name}.json").write_bytes(raw)
                stats[path][name + "_sha256"] = digest(raw)
        else:
            saved=facts / f"{key}.json"
            save(saved, report)
            stats[path]["facts_file"]=saved.name
            stats[path]["facts_sha256"]=digest(saved.read_bytes())
    if workspace_digest(root) != context:
        raise TargetError("workspace changed while exporting checked facts")
    if (digest(exporter.read_bytes()) != exe_hash or
            (patch and digest(patch.read_bytes()) != receipt["adapter_patch_sha256"])):
        raise TargetError("reader or adapter patch changed while exporting")
    edges = dependency_graph(references)
    save(out / "dependencies.json", edges)
    receipt["typed_edges"] = len(edges)
    receipt["typed_edges_with_anchors"] = sum(e["definition"] is not None for e in edges)
    receipt["facts"] = stats
    if native:
        entries = []
        for path in sorted(files):
            directory = out / "native" / path
            entries.append({"source": str(root / path), "syntax": str(directory / "syntax.json"),
                            "facts": str(directory / "facts.json"), "relative": path,
                            "syntax_sha256": stats[path]["syntax_sha256"],
                            "facts_sha256": stats[path]["facts_sha256"]})
        save(out / "native" / "manifest.json", {
            "version": 1, "files": entries, "workspace_root": str(root),
            "workspace_sha256": context, "exporter_sha256": exe_hash})
    save(out / "receipt.json", receipt)
    if native:
        return
    os.environ.update(B2R_CHECKED_FACTS=str(facts), B2R_CHECKED_EXPORTER=str(exporter),
                      B2R_CHECKED_PATCH=str(patch))
    if os.environ.get("B2R_VERIFY_CANONICAL_BINDINGS")=="1":
        catalog=out/"canonical-report-catalog.json"
        save(catalog,{"schema":1,"compiler_sha":BLOOD,
                      "workspace_sha256":context,"adapter_patch_sha256":receipt["adapter_patch_sha256"],
                      "exporter_sha256":exe_hash,"files":[dict(relative=path,
                          facts_file=stats[path]["facts_file"],facts_sha256=stats[path]["facts_sha256"])
                          for path in sorted(stats)]})
        receipt["canonical_report_catalog_sha256"]=digest(catalog.read_bytes())
        os.environ["B2R_CANONICAL_CATALOG"]=str(catalog)
        save(out/"receipt.json",receipt)


def generate(out, target, closure, receipt):
    import b2r
    import gen
    if target.name in gen.TOOLS:
        raise TargetError(f"target name already used by gen.py: {target.name}")
    gen.TOOLS[target.name] = b2r.Conf(target.name, target.package, target.namespace, zeroed=False)
    crate = out / "crate"
    src = crate / "src"
    outputs = output_paths(target, closure.sources(), gen.out_name)
    budget_contracts=None
    if os.environ.get("B2R_VERIFY_ALLOC_BUDGETS")=="1":
        from budget_policy import source_contracts
        budget_contracts=source_contracts(closure.sources())
    sys.argv = ["gen.py", target.name, str(src)]
    gen.main()
    for path, data in closure.sources().items():
        if not (src / outputs[path]).is_file():
            raise TargetError(f"missing generated file: {outputs[path]}")
        if (out / "pinned" / path).read_bytes() != data:
            raise TargetError(f"source changed during translation: {path}")
    receipt["runtime_uses"] = (src / "used.txt").read_text().splitlines()
    for fn in ("messages.txt", "omitted.txt"):
        if (src / fn).read_text().strip():
            raise TargetError(f"translation not clean; see {src / fn}")
    # Package scaffolding only: leave every generated file byte-for-byte intact.
    template = (HERE / "root.rs.in").read_text().split("\n", 1)[1]
    (src / "lib.rs").write_text(f'//! Generated from {target.name}.\n#![forbid(unsafe_code)]\n' + template)
    runtime = json.dumps(str(REPO / "crates/heme-rt"))
    (crate / "Cargo.toml").write_text(
        f'[workspace]\n[package]\nname = "{target.name}"\nversion = "0.0.0"\n'
        f'edition = "2024"\npublish = false\n[dependencies]\nheme-rt = {{ path = {runtime} }}\n')
    alias_audit=src/"namespace-rewrites.json"
    if alias_audit.is_file():
        raw=alias_audit.read_bytes();audit=wire(raw)
        if (not isinstance(audit,dict) or audit.get("schema")!=1 or
                not isinstance(audit.get("aliases"),list) or not audit["aliases"] or
                not isinstance(audit.get("events"),list) or
                any(not isinstance(row,dict) or row.get("declaration_count")!=1 or
                    row.get("rust_file") not in outputs.values() or
                    digest((src / row["rust_file"]).read_bytes())!=row.get("rust_file_sha256")
                    for row in audit["aliases"])):
            raise TargetError("incomplete canonical namespace declaration audit")
        receipt["namespace_rewrites"]={"sha256":digest(raw),"aliases":len(audit["aliases"]),
                                       "events":len(audit["events"])}
    if budget_contracts is not None:
        from budget_policy import validate_emission
        proof_file=src/"rewrite-proofs.json"
        proofs=wire(proof_file.read_bytes()) if proof_file.is_file() else []
        if type(proofs) is not list:raise TargetError("invalid budget proof ledger")
        budget_audit=validate_emission(budget_contracts,proofs,outputs,target.package,
                                      {name:(src/name).read_bytes() for name in outputs.values()})
        save(out/"allocation-budgets.json",budget_audit)
        receipt["allocation_budget_guards"]=budget_audit["emitted_budget_guards"]
        receipt["allocation_budget_audit_sha256"]=digest((out/"allocation-budgets.json").read_bytes())
    if os.environ.get("B2R_VERIFY_CANONICAL_BINDINGS")=="1":
        proof=src/"canonical-bindings.json";facts_audit=wire((src/"checked-facts.json").read_bytes())
        canonical=wire(proof.read_bytes())
        if (canonical.get("workspace_sha256")!=receipt.get("workspace_sha256")
                or canonical.get("used_canonical_routes")!=
                   facts_audit["used_resolved_call_sites"]-facts_audit["used_intrinsic_sites"]
                or type(canonical.get("used")) is not list
                or len(canonical["used"])!=canonical["used_canonical_routes"]):
            raise TargetError("canonical call route consumption differs from checked Rust emission")
        receipt["canonical_routes"]={"sha256":digest(proof.read_bytes()),
              "available":canonical["available_exact_call_bindings"],"used":canonical["used_canonical_routes"]}
    receipt["translated_files"] = len(outputs)
    receipt["source_outputs"] = outputs
    for case in receipt["tests"]:
        module = re.sub(r"\W+", "_", outputs[case["source"]][:-3])
        case["rust"] = b2r.rn(module) + "::" + case["rust_fn"]
    receipt["rust"] = {p.relative_to(src).as_posix(): digest(p.read_bytes())
                       for p in sorted(src.rglob("*.rs"))}


def verify_native(tests, native, *, release=False):
    """Reject passes of a different, cached, partial or non-native test suite."""
    # Blood 0.0.28 labels all three engine fields "release" for --engine native --release.
    engine = "release" if release else "native"
    expected = {(t["source"], t["blood"]) for t in tests}
    n = len(tests)
    counts = dict(picked=n, executed=n, passed=n, failed=0, skipped=0, refused=0)
    if (not n or len(expected) != n or type(native) is not dict or native.get("ok") is not True
            or native.get("release") is not release
            or native.get("requested_engine") != engine or native.get("listing") is not False
            or any(type(native.get(k)) is not int or native[k] != v
                   for k, v in dict(counts, cached=0, omitted=0, exit_code=0).items())
            or type(native.get("choices")) is not list or len(native["choices"]) != n):
        raise TargetError(f"expected all {n} native tests to execute; see blood-test.stdout")
    for row in native["choices"]:
        if not isinstance(row, dict):
            raise TargetError("invalid native test result")
        test = (row.get("path"), row.get("name"))
        obs, cases = row.get("observation"), row.get("cases")
        if (not all(isinstance(x, str) for x in test) or test not in expected
                or row.get("engine") != engine or row.get("cached") is not False
                or row.get("refusal") != "" or type(cases) is not int or cases <= 0
                or not isinstance(obs, dict) or obs.get("engine") != engine
                or obs.get("stop") != "Complete" or type(obs.get("ran")) is not int
                or obs["ran"] != cases):
            raise TargetError(f"unexpected or incomplete native test: {test}")
        expected.remove(test)
    return counts


def verify_rust(tests, rust):
    """Require a unique Rust test for each selected Blood test declaration."""
    n = len(tests)
    expected = Counter(t["rust"] for t in tests)
    seen = Counter(re.findall(r"^test ([^\s]+) \.\.\. ok$", rust, re.M))
    if (not n or len(expected) != n or expected != seen or not re.search(
            rf"^test result: ok\. {n} passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;", rust, re.M)):
        raise TargetError(f"Rust did not run exactly the expected {n} tests; see cargo-test.stdout")


def verify(out, compiler, receipt, *, release=False):
    profile = ["--release"] if release else []
    receipt["verify_profile"] = "release" if release else "dev"
    save(out / "receipt.json", receipt)
    crate = out / "crate"
    run(out, "cargo-check", ["cargo", "check", "--offline", "--all-targets", *profile], crate)
    receipt["cargo_check"] = True
    save(out / "receipt.json", receipt)
    n = receipt["test_count"]
    if not n:
        raise TargetError("no tests; include at least one test root to verify")
    # A separate native workspace keeps the exported facts' context immutable.
    oracle = out / "oracle"
    subprocess.run(["git", "init", "-q", str(oracle)], check=True)
    root = out / "pinned"
    package = receipt["package"]
    (oracle / "workspace.blood").write_text(
        f'Workspace {{ toolchain: "{VERSION}", members: ["{package}"] }}\n')
    for path in [*receipt["files"], f"{package}/package.blood"]:
        src = (root / path).read_bytes()
        expected = (receipt["files"][path]["staged_sha256"] if path in receipt["files"]
                    else receipt["package_manifest"]["sha256"])
        if digest(src) != expected:
            raise TargetError(f"changed native oracle input: {path}")
        dest = oracle / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(src)
    native = run(out, "blood-test", [compiler, "test", "--offline", "--engine", "native",
                                      *profile, "--json", "--no-color", "--db", out / "test-db"], oracle,
                 dict(os.environ, BLOOD_NO_VERDICT_CACHE="1"))
    receipt["native_counts"] = verify_native(receipt["tests"], wire(native), release=release)
    save(out / "receipt.json", receipt)
    rust = run(out, "cargo-test", ["cargo", "test", "--offline", "--locked", "--lib", *profile, "--",
                                    "--format", "pretty", "--color", "never"], crate)
    verify_rust(receipt["tests"], rust)
    receipt["verified_tests"] = n
    receipt["verified_test_identities"] = True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for opt in ("source", "target", "blood", "compiler", "out"):
        parser.add_argument("--" + opt, required=True, type=lambda p: Path(p).resolve())
    parser.add_argument("--exporter", type=lambda p: Path(p).resolve())
    parser.add_argument("--reuse-export", type=lambda p: Path(p).resolve(),
                        help="trusted prior --export-only run, with the same exporter and patch")
    parser.add_argument("--batch-reader",action="store_true",
                        help="invoke the pinned v2.2 reader once for all freshly selected source files")
    parser.add_argument("--native-stage-exe",type=lambda p:Path(p).resolve(),
                        help="opt in to fresh Blood-native dependency selection and official checks")
    parser.add_argument("--stage-indexer",type=lambda p:Path(p).resolve(),
                        help="reviewed actual compiler Surface catalog reader for --native-stage-exe")
    parser.add_argument("--import-checked", type=lambda p: Path(p).resolve(),
                        help="trusted detached reports.json bundle; fresh check with --export-only, "
                             "explicit reader and patch; never executes the reader")
    parser.add_argument("--export-only", action="store_true",
                        help="write original syntax and semantic reports; skip Python generation")
    parser.add_argument("--adapter-patch", type=lambda p: Path(p).resolve())
    parser.add_argument("--native-cache", type=lambda p: Path(p).resolve(),
                        help="trusted BLOOD_PKG_CACHE/native; also require offline frozen fetch")
    parser.add_argument("--cache", type=lambda p: Path(p).resolve(),
                        help="trusted blood2rs parser cache, shared across runs (pickle files)")
    parser.add_argument("--verify", action="store_true", help="run the trusted target's tests offline")
    parser.add_argument("--release", action="store_true",
                        help="with --verify, check and test both languages in release mode")
    parser.add_argument("--verify-budgets",action="store_true",
                        help="experimentally require exact max_heap_allocs guards on all original functions in Rust tests")
    parser.add_argument("--canonical-bindings",action="store_true",
                        help="require exact original declaration anchors for reviewed checked user-call routes")
    workspace = parser.add_mutually_exclusive_group()
    workspace.add_argument("--workspace-inventory", action="store_true",
                           help="inspect original manifests and external dependencies only")
    workspace.add_argument("--workspace-check", action="store_true",
                        help="inventory and typecheck the original full workspace; no translation")
    parser.add_argument("--stage-only", action="store_true", help="stop after the dependency checks")
    args = parser.parse_args()
    out = args.out
    if (args.workspace_check or args.workspace_inventory) and (args.stage_only or args.verify or args.exporter):
        parser.error("workspace modes cannot be combined with slice options")
    if args.release and not args.verify:
        parser.error("--release requires --verify")
    if args.verify_budgets and not args.verify:
        parser.error("--verify-budgets requires --verify")
    if args.canonical_bindings and (not args.exporter or not args.adapter_patch or args.export_only
                                     or os.environ.get("B2R_FACTS_STRICT")!="1"):
        parser.error("--canonical-bindings requires strict generation with exact reader and patch")
    if args.native_cache and not args.workspace_check:
        parser.error("--native-cache requires --workspace-check")
    if args.reuse_export and (args.export_only or not args.exporter or not args.adapter_patch):
        parser.error("--reuse-export is for generation with --exporter and --adapter-patch")
    if args.batch_reader and (args.import_checked or args.reuse_export or not args.exporter or not args.adapter_patch):
        parser.error("--batch-reader requires explicit reader and patch, and cannot import or reuse")
    if bool(args.native_stage_exe)!=bool(args.stage_indexer):
        parser.error("--native-stage-exe and --stage-indexer must be specified together")
    if args.native_stage_exe and (not args.export_only or not args.batch_reader or args.cache
                                  or args.import_checked or args.reuse_export):
        parser.error("native staging requires fresh --export-only --batch-reader, no Python parser cache or report import/reuse")
    if args.import_checked and (not args.export_only or args.reuse_export
                                or not args.exporter or not args.adapter_patch):
        parser.error("--import-checked requires --export-only, --exporter and --adapter-patch")
    if args.export_only and args.verify:
        parser.error("--verify requires Python generation")
    if args.export_only and not args.exporter:
        parser.error("--export-only requires --exporter")
    if args.adapter_patch and not args.exporter:
        parser.error("--adapter-patch requires --exporter")
    if args.cache and any(args.cache.is_relative_to(p) for p in (args.source, args.blood, REPO)):
        parser.error("choose a cache outside the repositories")
    if args.stage_only and (args.verify or args.exporter):
        parser.error("--stage-only cannot generate or verify")
    if out.exists() or any(out.is_relative_to(p) for p in (args.source, args.blood, REPO)):
        parser.error("choose a fresh output directory outside the repositories")
    out.mkdir(parents=True)
    receipt = {"status": "incomplete", "checked": False, "cargo_check": False}
    try:
        target = Target.parse(wire(args.target.read_bytes()))
        receipt.update(target=target.name, package=target.package, revision=target.revision,
                       spec_sha256=digest(args.target.read_bytes()), compiler_sha=BLOOD,
                       compiler_sha256=digest(args.compiler.read_bytes()))
        if args.compiler.name != "blood" or not re.fullmatch(
                rf"blood {re.escape(VERSION)}(?:\s+.*)?",
                run(out, "version", [args.compiler, "--version"], out).strip()):
            raise TargetError(f"expected official blood {VERSION}")
        for key in list(os.environ):
            if key.startswith("B2R_") and key not in ("B2R_FACTS_STRICT", "B2R_JOBS"):
                del os.environ[key]
        os.environ.update(BLOOD_DIR=str(out), BLOOD_CACHE_DIR=str(out / "cache"),
                          BLOOD_TOOLCHAIN="local", BLOOD_TOOLCHAIN_AUTO="0",
                          BLOOD_STD_STORE=str(args.compiler.parent / "std-store"),
                          BLOOD_JOBS="1", BLOOD_THREADS="1", BLOOD_QUERY_CACHE_MB="128",
                          B2R_WORK=str(out / "work"), B2R_CACHE=str(args.cache or out / "b2r-cache"),
                          B2R_MADE=str(out), B2R_STRICT_SOURCE="1")
        if args.verify_budgets:
            os.environ["B2R_VERIFY_ALLOC_BUDGETS"]="1"
        if args.canonical_bindings:
            os.environ["B2R_VERIFY_CANONICAL_BINDINGS"]="1"
        if args.workspace_check or args.workspace_inventory:
            from target_workspace import check_workspace
            check_workspace(args, target, BLOOD, VERSION, receipt)
            print(target.name, receipt["status"], "no Rust generated; receipt:", out / "receipt.json")
            return
        if args.native_stage_exe:
            # This route has no Python source parser or Closure selection.
            # Only the validated bytes from a fresh trusted Blood stage and
            # official compiler checks are admitted to the existing exporter.
            from native_stage_import import prepare_native_stage
            selected = prepare_native_stage(out,args.target,args.source,args.compiler,
                                            args.native_stage_exe,args.stage_indexer,receipt)
            receipt["stage_engine"]="blood-native"
            save(out/"receipt.json",receipt)
        else:
            closure = Closure(target, snapshot(args.source, target.revision, target.package))
            checked_stage(out, args.compiler, closure, receipt)
            selected = closure.sources()
        for path, detail in receipt.get("test_selection", {}).items():
            print(f"{path}: explicit test slice, not the full file:"
                  f" {len(detail['selected'])} selected, {len(detail['unselected'])} unselected")
        if not args.stage_only:
            root = out / "pinned"
            std = snapshot(args.blood, BLOOD, "std")
            for path, data in std.items():
                dest = root / path
                dest.parent.mkdir(exist_ok=True, parents=True)
                dest.write_bytes(data)
            (root / "pkg/html").mkdir(parents=True)  # gen.TOOLS registers html eagerly
            (out / "toolchain").symlink_to(args.compiler.parent, target_is_directory=True)
            (root / "workspace.blood").write_text(
                f'Workspace {{ toolchain: "{VERSION}", members: ["std", "{target.package}"] }}\n')
            if args.export_only:
                export(out, args.exporter, args.adapter_patch, selected, std, receipt,
                       native=True, imported=args.import_checked,batch=args.batch_reader)
                receipt["status"] = "exported"
                print(target.name, "exported native inputs; receipt:", out / "receipt.json")
                return
            receipt["std_paths"], receipt["tests"] = inspect_sources(closure)
            receipt["test_count"] = len(receipt["tests"])
            if args.exporter:
                patch = args.adapter_patch or HERE / "experimental/compiler-facts/compiler-v2.patch"
                export(out, args.exporter, patch, closure.sources(), std, receipt,
                       reuse=args.reuse_export,batch=args.batch_reader)
            save(out / "receipt.json", receipt)
            generate(out, target, closure, receipt)
            save(out / "receipt.json", receipt)
            if args.verify:
                verify(out, args.compiler, receipt, release=args.release)
        receipt["status"] = "checked" if args.stage_only else "tested" if args.verify else "translated"
        print(target.name, receipt["status"], "receipt:", out / "receipt.json")
    except KeyboardInterrupt:
        receipt["status"] = "interrupted"
        raise SystemExit(130) from None
    except (TargetError, BudgetError, bparse.SyntaxErr, OSError, subprocess.CalledProcessError, ValueError) as exc:
        receipt["error"] = str(exc)
        raise SystemExit(str(exc)) from exc
    finally:
        save(out / "receipt.json", receipt)


if __name__ == "__main__":
    main()
