"""Inventory and typecheck an immutable Blood workspace, offline.

This is deliberately distinct from compiling a slice. Metadata here is a
plan, never counted as translated code. Blood is the authority for loading
the workspace, checking package.lock and resolving actual dependencies.
"""
from collections import Counter
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess

import bparse
from target_closure import TargetError, digest, relative, snapshot, wire


# Anonymous local cache key, not a package digest. Blood derives this key
# in compiler/drive/pkg_git/{lock,core}.blood as
# std.enc.hex_32(std.hash.blake3_derive_key("blood.pkg.git-mirror.v1", URL)).
# Blood itself still verifies the *entire* locked package data.
URL = "https://github.com/anomalyco/blood.git"
MIRROR_KEY = "a948e0a4bcb56f2d5d34c30dcbf9486f04fd9b066d1fc6bfe72ab50f6a1551a6"
NATIVE = {".c", ".cc", ".cpp", ".m", ".mm", ".s", ".S", ".h", ".hpp"}


def literal(token):
    if token.k != "str" or len(token.v) != 1 or token.v[0][0] != "s":
        raise TargetError("expected literal package metadata")
    return token.v[0][1]


def fields(tokens, kind):
    """Token views over fields of a manifest record; ignore nested fields."""
    pos = next((i for i, t in enumerate(tokens) if t.k == "id" and t.v == kind), None)
    if pos is None or tokens[pos + 1].v != "{":
        raise TargetError(f"expected {kind} record")
    result = {}
    depth = 0
    for i in range(pos + 1, len(tokens)):
        t = tokens[i]
        if t.k == "p" and t.v in ("{", "[", "("):
            depth += 1
        if t.k == "p" and t.v in ("}", "]", ")"):
            depth -= 1
            if depth == 0:
                return result
        if depth == 1 and t.k == "id" and tokens[i + 1].v == ":":
            if t.v in result:
                raise TargetError(f"duplicate field: {t.v}")
            result[t.v] = tokens[i+2:]
    raise TargetError(f"unterminated {kind} record")


def array(record, field):
    if field not in record:
        return []
    tokens = record[field]
    if tokens[0].v != "[":
        raise TargetError(f"expected array for {field}")
    depth = 0
    for i, token in enumerate(tokens):
        if token.k == "p" and token.v == "[":
            depth += 1
        if token.k == "p" and token.v == "]":
            depth -= 1
            if depth == 0:
                return tokens[1:i]
    raise TargetError(f"unterminated array for {field}")


def strings(record, key):
    return [literal(t) for t in array(record, key) if t.k == "str"]


def records(record, key, kind):
    tokens = array(record, key)
    return [fields(tokens[i:], kind) for i, t in enumerate(tokens) if t.k == "id" and t.v == kind]


def string(record, key):
    if key not in record:
        raise TargetError(f"missing manifest field: {key}")
    return literal(record[key][0])


def inventory(files, entry):
    """Describe the declared workspace graph, including unreachable packages."""
    manifest = fields(bparse.lex(files["workspace.blood"].decode()), "Workspace")
    patterns = strings(manifest, "members")
    if not patterns:
        raise TargetError("empty or unknown workspace member syntax")
    packages = {}
    for path, raw in sorted(files.items()):
        if not path.endswith("/package.blood"):
            continue
        folder = path.removesuffix("/package.blood")
        if not any(PurePosixPath(folder).match(p) and len(folder.split("/")) == len(p.split("/"))
                   for p in patterns):
            continue
        package = fields(bparse.lex(raw.decode()), "Package")
        name = string(package, "name")
        if name in packages:
            raise TargetError(f"duplicate package {name}")
        deps = records(package, "deps", "Dep")
        prefix = folder + "/"
        inside = [p for p in files if p.startswith(prefix) and p != path]
        native = Counter(PurePosixPath(f).suffix for f in inside if PurePosixPath(f).suffix in NATIVE)
        packages[name] = {
            "path": folder, "manifest_sha256": digest(raw),
            "deps": [string(dep, "name") for dep in deps],
            "allows_ffi": [string(dep, "name") for dep in deps
                           if "allow_ffi" in dep and dep["allow_ffi"][0].v == "true"],
            "declares_ffi": "ffi" in package,
            "blood_files": sum(f.endswith(".blood") for f in inside),
            "test_files": sum(f.endswith("_tests.blood") for f in inside),
            "native_files": dict(native),
        }
    locked = {}
    if "package.lock" in files:
        lock = fields(bparse.lex(files["package.lock"].decode()), "Lock")
        for dep in records(lock, "deps", "LockedDep"):
            name = string(dep, "name")
            if name in packages or name in locked:
                raise TargetError(f"duplicate locked dependency {name}")
            locked[name] = {k: string(dep, k) for k in ("url", "commit", "path", "hash")}
            locked[name]["deps"] = strings(dep, "deps")
    if entry not in packages:
        raise TargetError(f"entry package not in workspace: {entry}")
    graph = {**packages, **locked}
    order = []
    active = set()
    missing = set()

    def visit(name):
        if name in order:
            return
        if name in active:
            raise TargetError(f"dependency cycle through {name}")
        if name not in graph:
            missing.add(name)
            return
        active.add(name)
        for dep in graph[name]["deps"]:
            visit(dep)
        active.remove(name)
        order.append(name)

    visit(entry)
    return {
        "entry": entry, "members": packages, "locked": locked,
        "declared_dependency_order": order, "unresolved": sorted(missing),
        "outside_entry": sorted(set(packages) - set(order)),
        "workspace_manifest_sha256": digest(files["workspace.blood"]),
        "lock_sha256": digest(files["package.lock"]) if "package.lock" in files else None,
        "toolchain": string(manifest, "toolchain"),
    }


def target_inventory(files, target):
    """The package manifest, not the first namespace component, owns the entry."""
    path = target.package + "/package.blood"
    if path not in files:
        raise TargetError(f"missing target package manifest: {path}")
    name = string(fields(bparse.lex(files[path].decode()), "Package"), "name")
    if target.namespace != name and not target.namespace.startswith(name + "."):
        raise TargetError(f"{path}: namespace {target.namespace} is not under {name}")
    graph = inventory(files, name)
    if graph["members"][name]["path"] != target.package:
        raise TargetError(f"entry path is outside workspace: {path}")
    return graph


def stage_native_cache(source, dest, lock, blood, pin):
    """Copy only the pinned provider's selected native archive slots.

    The cache must come from a trusted "blood pkg fetch". A marker describes
    a completed install, not an independent signature of the unpacked files.
    Never follow incoming directory links or copy special files.
    """
    if not source.is_dir():
        raise TargetError(f"native cache missing: {source}")
    expected = set()
    for dep in lock.values():
        manifest = subprocess.check_output(["git", "--no-replace-objects", "-C", str(blood),
            "cat-file", "blob", f"{pin}:{dep['path']}/package.blood"])
        package = fields(bparse.lex(manifest.decode()), "Package")
        if "ffi" not in package:
            continue
        ffi = fields(package["ffi"], "Ffi")
        for archive in records(ffi, "archives", "Archive"):
            sha = string(archive, "sha256")
            if not re.fullmatch(r"[0-9a-f]{64}", sha):
                raise TargetError("invalid native archive digest")
            expected.add(sha)
    copied = {}
    for sha in sorted(expected):
        slot = source / sha
        if not slot.exists():
            continue
        if not slot.is_dir() or slot.is_symlink():
            raise TargetError(f"invalid archive slot for {sha}")
        hashes = {}
        for directory, subdirs, names in os.walk(slot, followlinks=False):
            here = Path(directory)
            if any((here / d).is_symlink() for d in subdirs):
                raise TargetError("link in native archive")
            for name in sorted(names):
                path = here / name
                if path.is_symlink() or not path.is_file():
                    raise TargetError("not a regular native archive file")
                data = path.read_bytes()
                rel = path.relative_to(slot)
                target = dest / sha / rel
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(data)
                hashes[rel.as_posix()] = digest(data)
        if (hashes.get(".archive-sha256") != digest((sha + "\n").encode())
                or len(hashes) < 2):
            raise TargetError(f"incomplete archive receipt for {sha}")
        copied[sha] = {"files": len(hashes), "file_hashes_sha256": digest(
            json.dumps(hashes, sort_keys=True, separators=(",", ":")).encode())}
    return copied


def frozen_packages(compiler, root, env, out, locked):
    """Check both the local mirror and native archives without changing the lock."""
    for frozen in (False, True):
        command = [compiler, "pkg", "fetch", "--json", "--offline"]
        if frozen:
            command.append("--frozen")
        result = subprocess.run(command, cwd=root, env=env, capture_output=True)
        name = "fetch-frozen" if frozen else "fetch"
        (out / f"{name}.json").write_bytes(result.stdout)
        (out / f"{name}.stderr").write_bytes(result.stderr)
        if result.returncode:
            raise TargetError(f"offline package resolution failed; see {out}/{name}.*")
        report = wire(result.stdout)
        if (not isinstance(report, dict) or report.get("command") != "fetch"
                or report.get("ok") is not True or report.get("frozen") is not frozen
                or type(report.get("count")) is not int or report["count"] != len(locked)
                or not isinstance(report.get("deps"), list)
                or any(not isinstance(dep, dict) or not all(
                    isinstance(dep.get(k), str) for k in ("name", "rev", "hash", "path"))
                    for dep in report["deps"])):
            raise TargetError("unexpected package resolution status")
        actual = {item["name"]: (item["rev"], item["hash"], item["path"])
                  for item in report["deps"]}
        expected = {name: (item["commit"], item["hash"], item["path"])
                    for name, item in locked.items()}
        if actual != expected or len(report["deps"]) != len(locked):
            raise TargetError("package resolution differs from package.lock")
    return True


def verify_workspace_report(graph, report):
    """A successful single-package check is not a workspace success."""
    if (not isinstance(report, dict) or report.get("stage") != "check"
            or report.get("ok") is not True or report.get("diagnostics") != []
            or graph["unresolved"]):
        raise TargetError("workspace check incomplete, failed, or has unresolved dependencies")
    packages = report.get("packages")
    expected = set(graph["members"]) | set(graph["locked"])
    if (not isinstance(packages, list) or any(not isinstance(p, str) for p in packages)
            or len(packages) != len(set(packages)) or graph["entry"] not in packages
            or set(packages) != expected):
        raise TargetError("workspace check did not cover exactly all local and locked packages")
    bindings = report.get("bindings")
    if not isinstance(bindings, str) or not re.fullmatch(r"[0-9a-f]{64}", bindings):
        raise TargetError("workspace check missing bindings digest")
    graph["checked_packages"] = packages
    graph["bindings"] = bindings


def check_workspace(args, target, pin, version, receipt):
    """No builds, host linking, workspace scripts or application execution."""
    out = args.out
    root = out / "pinned"
    root.mkdir()
    files = snapshot(args.source, target.revision, None)
    for path, data in files.items():
        dest = root / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
    graph = target_inventory(files, target)
    receipt["workspace"] = graph
    receipt["tracked_files"] = len(files)
    from checked_facts import workspace_digest
    receipt["workspace_sha256"] = workspace_digest(root)
    receipt["scope"] = "original workspace check only; no Rust generated or host executed"
    receipt["rust_ready"] = False
    receipt["rust_blockers"] = {
        "multiple_packages": list(graph["members"]),
        "external_packages": list(graph["locked"]),
        "ffi": [name for name, p in graph["members"].items() if p["declares_ffi"]],
    }
    if args.workspace_inventory:
        receipt["scope"] = "declared dependencies only; not typechecked or translated"
        receipt["status"] = "inventory"
        return
    if graph["toolchain"] != version:
        raise TargetError("different workspace and compiler versions")
    env = dict(os.environ, HOME=str(out / "home"), BLOOD_PKG_CACHE=str(out / "pkgs"),
               BLOOD_OFFLINE="1", GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull, GIT_ALLOW_PROTOCOL="file")
    (out / "home").mkdir()
    subprocess.run(["git", "init", "-q", str(root)], env=env, check=True)
    if graph["locked"]:
        for dep in graph["locked"].values():
            if dep["url"] != URL or dep["commit"] != pin:
                raise TargetError("only the pinned Blood checkout can supply offline dependencies")
            relative(dep["path"])
        rev = subprocess.check_output(["git", "-C", str(args.blood), "rev-parse", "HEAD"],
                                      text=True, env=env).strip()
        if rev != pin:
            raise TargetError(f"expected local Blood checkout {pin}, found {rev}")
        mirror = out / "pkgs/git" / (MIRROR_KEY + ".git")
        mirror.parent.mkdir(parents=True)
        subprocess.run(["git", "clone", "--quiet", "--no-hardlinks", "--mirror",
                        str(args.blood), str(mirror)], env=env, check=True)
    try:
        # A source check need not have binary archives. When a native cache
        # was requested, require the complete frozen dependency graph too.
        if args.native_cache:
            graph["native_slots"] = stage_native_cache(args.native_cache, out / "pkgs/native",
                                                       graph["locked"], args.blood, pin)
            graph["frozen_packages"] = frozen_packages(args.compiler, root, env, out, graph["locked"])
            (out / "locked-dependencies.json").write_text(json.dumps(graph, indent=2, sort_keys=True) + "\n")
        # Preserve exact resolved inputs even if this long-running check is
        # killed externally. This checkpoint must never claim a successful check.
        checkpoint = out / "receipt.json.tmp"
        checkpoint.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")
        checkpoint.replace(out / "receipt.json")
        result = subprocess.run([str(args.compiler), "check", "--offline", "--json",
            "--all-errors", "--db", str(out / "db")], cwd=root, env=env, capture_output=True)
        (out / "workspace-check.json").write_bytes(result.stdout)
        (out / "workspace-check.stderr").write_bytes(result.stderr)
        if result.returncode:
            raise TargetError(f"workspace check failed; see {out}/workspace-check.*")
        verify_workspace_report(graph, wire(result.stdout))
    finally:
        modified = [p for p, data in files.items() if not (root / p).is_file()
                    or (root / p).read_bytes() != data]
        if modified:
            raise TargetError(f"workspace inputs changed during check: {modified[:5]}")
    if workspace_digest(root) != receipt["workspace_sha256"]:
        raise TargetError("workspace source set changed during check")
    receipt["checked"] = True
    receipt["status"] = "workspace-checked"
