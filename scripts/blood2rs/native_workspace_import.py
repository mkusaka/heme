"""Verify a freshly executed Blood-native *check-only* complete workspace.

This does not choose or stage dependencies using Python. It independently
checks reported original blob/mode/manifest identities, all package and
frozen-lock receipts, native-cache contents, and the official compiler
binding/definition result before copying the exact committed sources for
the established workspace-check layout. No arbitrary receipt-import API
and no app/FFI/link/runtime/translation are performed.
"""
from collections import Counter
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import stat
import tarfile

from checked_facts import workspace_digest
from native_graph_import import Literal, NAME, member_matches, workspace_members
from native_stage_import import BLOOD, VERSION, git_env, hexdigest, required
from target_closure import TargetError, digest, relative, wire

ORIGIN = "live-original-workspace-check"
PROVIDER_URL = "https://github.com/anomalyco/blood.git"
MIRROR_KEY = "a948e0a4bcb56f2d5d34c30dcbf9486f04fd9b066d1fc6bfe72ab50f6a1551a6"
NATIVE_SUFFIX = {".c", ".cc", ".cpp", ".m", ".mm", ".s", ".S", ".h", ".hpp"}


def canonical_hash(hashes):
    return digest(json.dumps(hashes, sort_keys=True, separators=(",", ":")).encode())


def directory(path):
    path = Path(path)
    required(path.is_absolute() and path.resolve() == path and path.is_dir(),
             f"nonregular or linked native-workspace directory {path}")
    return path


def bounded_regular(path, bound=16777216):
    """Bounded regular nofollow descriptor read, with identity recheck."""
    try:
        path = Path(path)
        required(path.is_absolute() and path.resolve() == path, f"linked or nonabsolute native-workspace input {path}")
        flags = os.O_RDONLY | getattr(os, "O_NOFOLLOW", 0) | getattr(os, "O_NONBLOCK", 0)
        def identity(st):
            return (st.st_dev, st.st_ino, st.st_size, st.st_mtime_ns, st.st_ctime_ns)
        before = path.lstat()
        required(stat.S_ISREG(before.st_mode) and 0 <= before.st_size <= bound,
                 f"missing or excessive native-workspace regular input {path}")
        with os.fdopen(os.open(path, flags), "rb") as f:
            opened = os.fstat(f.fileno())
            required(stat.S_ISREG(opened.st_mode) and identity(opened) == identity(before),
                     f"native-workspace input identity changed {path}")
            data = f.read(opened.st_size + 1)
            after = os.fstat(f.fileno())
        post = path.lstat()
        required(stat.S_ISREG(post.st_mode) and path.resolve() == path and
                 identity(after) == identity(post) == identity(before) and len(data) == before.st_size,
                 f"native-workspace input changed while reading {path}")
        return data
    except (OSError, RuntimeError) as exc:
        raise TargetError(f"cannot read bounded native-workspace input {path}: {exc}") from exc

def checked_component(path):
    p = relative(path)
    required(not any(x in (".git", ".blood", "__pycache__") for x in p.split("/")),
             "reserved native-workspace path")
    return p


def all_files(root, *, source_stage=False):
    root = directory(root)
    files = {}
    total = 0
    for directory_name, dirs, names in os.walk(root, followlinks=False):
        here = Path(directory_name)
        for d in dirs:
            directory(here / d)
        if source_stage and here == root:
            dirs[:] = [d for d in dirs if d not in (".git", ".blood")]
        for name in sorted(names):
            p = here / name
            rel = checked_component(p.relative_to(root).as_posix())
            required(rel not in files, "duplicate native-workspace file")
            data = bounded_regular(p)
            total += len(data)
            required(total <= 134217728 and len(files) < 100000, "native-workspace file set exceeds bounds")
            files[rel] = data
    return files


def git_read(git, repo, args, env):
    return subprocess.check_output([str(git), "--no-replace-objects", "--no-pager", "-C", str(repo), *args],
                                   env=env)


def assert_head(git, repo, revision, env):
    required(git_read(git, repo, ["rev-parse", "--verify", "HEAD"], env).decode().strip() == revision,
             "native-workspace input revision differs")


def original_blobs(git, repo, revision, env):
    """Independent Git blob audit, no working-tree reads or dependency choices."""
    assert_head(git, repo, revision, env)
    tree = git_read(git, repo, ["ls-tree", "-rz", revision], env)
    required(tree.endswith(b"\0") and len(tree) <= 67108864, "invalid committed tree receipt")
    files, modes = {}, {}
    total = 0
    with subprocess.Popen([str(git), "--no-replace-objects", "--no-pager", "-C", str(repo),
                           "cat-file", "--batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env) as reader:
        for row in tree[:-1].split(b"\0"):
            metadata, raw_path = row.split(b"\t", 1)
            mode, kind, oid = metadata.split()
            path = checked_component(raw_path.decode())
            required(path not in files and kind == b"blob" and mode in (b"100644", b"100755"),
                     "nonregular or duplicated original tracked file")
            reader.stdin.write(oid + b"\n")
            reader.stdin.flush()
            key, blob, size = reader.stdout.readline().split()
            size = int(size)
            required(key == oid and blob == b"blob" and 0 <= size <= 16777216, "invalid committed blob identity")
            data = reader.stdout.read(size)
            required(len(data) == size and reader.stdout.read(1) == b"\n", "partial committed blob")
            total += len(data)
            required(total <= 134217728 and len(files) < 100000, "workspace audit exceeds bounds")
            files[path] = data
            modes[path] = mode.decode()
        reader.stdin.close()
        required(reader.wait() == 0, "committed blob audit failed")
    assert_head(git, repo, revision, env)
    return files, modes


def topo_audit(order, edges, *, whole):
    required(type(order) is list and len(set(order)) == len(order) and all(n in edges for n in order),
             "invalid reported declared workspace order")
    if whole:
        required(set(order) == set(edges), "reported complete topology omits packages")
    visited = set()
    for name in order:
        deps = edges[name]
        required(type(deps) is list and len(deps) == len(set(deps)) and all(d in visited for d in deps),
                 "reported declared dependency order is inconsistent")
        visited.add(name)


def lock_audit(raw):
    p = Literal(raw)
    def deps():
        result = {}
        p.punctuation("[")
        while p.peek() != ("symbol", "]"):
            def string():
                return p.take("str")
            def boolean():
                word = p.take("word")
                required(word in ("true", "false"), "invalid lock boolean")
                return word == "true"
            row = p.record("LockedDep", {**{k: string for k in ("name", "url", "version", "ref", "commit", "hash", "path")},
                                         "deps": lambda: p.list("str"), "allow_ffi": boolean})
            row.setdefault("deps", [])
            row.setdefault("allow_ffi", False)
            required(set(row) == {"name", "url", "version", "ref", "commit", "hash", "path", "deps", "allow_ffi"}
                     and NAME.fullmatch(row["name"]) is not None and row["name"] not in result
                     and row["url"] == PROVIDER_URL and row["commit"] == BLOOD
                     and row["hash"].startswith("blake3:") and hexdigest(row["hash"][7:])
                     and relative(row["path"]) == row["path"] and len(set(row["deps"])) == len(row["deps"]),
                     "invalid reported committed locked dependency")
            result[row["name"]] = row
            p.comma()
        p.punctuation("]")
        return result
    parsed = p.record("Lock", {"deps": deps})
    p.finish()
    return parsed["deps"]


def member_audit(raw, *, details=False):
    """Project only identity/deps/FFI fields; no Python selection."""
    p = Literal(raw)
    seen = set()
    def skip_group():
        opening = p.take("symbol")
        required(opening in ("{", "["), "invalid literal metadata nesting")
        close = "}" if opening == "{" else "]"
        while p.peek() != ("symbol", close):
            tok = p.peek()
            required(tok is not None and tok not in (("symbol", "}"), ("symbol", "]")), "unbalanced manifest metadata")
            if tok in (("symbol", "{"), ("symbol", "[")):
                skip_group()
            else:
                p.i += 1
        p.punctuation(close)
    def skip_value():
        tok = p.peek()
        required(tok is not None, "missing literal metadata")
        if tok in (("symbol", "{"), ("symbol", "[")):
            skip_group()
            return
        required(tok[0] in ("word", "str"), "invalid literal metadata value")
        p.i += 1
        if tok[0] == "word" and p.peek() in (("symbol", "{"), ("symbol", "[")):
            skip_group()
    archives = []
    def ffi_metadata():
        if p.peek() == ("word", ".None"):
            p.take("word",".None")
            return False
        wrapped = p.peek() == ("word",".Some")
        if wrapped:
            p.take("word",".Some")
            p.punctuation("{")
            p.take("word","value")
            p.punctuation(":")
        p.take("word","Ffi")
        p.punctuation("{")
        fields = set()
        while p.peek() != ("symbol","}"):
            key = p.take("word")
            required(key not in fields,"duplicate committed FFI metadata")
            fields.add(key)
            p.punctuation(":")
            if key == "archives":
                p.punctuation("[")
                while p.peek() != ("symbol","]"):
                    row = p.record("Archive",{k:lambda: p.take("str") for k in ("target","url","sha256")})
                    required(set(row)=={"target","url","sha256"} and row["target"] and
                             row["url"].startswith("https://") and hexdigest(row["sha256"]) and
                             all(x["target"] != row["target"] for x in archives),
                             "invalid or ambiguous committed native archive pin")
                    archives.append(row)
                    p.comma()
                p.punctuation("]")
            else:
                skip_value()
            p.comma()
        p.punctuation("}")
        if wrapped:
            p.comma()
            p.punctuation("}")
        return True
    p.take("word", "Package")
    p.punctuation("{")
    name, deps, allows, ffi, external = None, [], [], False, []
    while p.peek() != ("symbol", "}"):
        k = p.take("word")
        required(k not in seen, "duplicate committed package field")
        seen.add(k)
        p.punctuation(":")
        if k == "name":
            name = p.take("str")
        elif k == "deps":
            p.punctuation("[")
            while p.peek() != ("symbol", "]"):
                d = p.record("Dep", {"name": lambda: p.take("str"), "source": lambda: p.take("word"),
                                     "allow_ffi": lambda: p.take("word"), "caps": lambda: p.list("word")})
                required(NAME.fullmatch(d["name"]) is not None and d["name"] not in deps
                         and d.get("allow_ffi", "false") in ("true", "false"), "invalid committed package dependency")
                deps.append(d["name"])
                required(d.get("source") in (None,".Blood"),"unsupported committed dependency source")
                if d.get("source") == ".Blood":
                    external.append(d["name"])
                if d.get("allow_ffi") == "true":
                    allows.append(d["name"])
                p.comma()
            p.punctuation("]")
        elif k == "ffi":
            ffi = ffi_metadata()
        else:
            skip_value()
        p.comma()
    p.punctuation("}")
    p.finish()
    required(type(name) is str and NAME.fullmatch(name) is not None, "invalid committed package name")
    basic = (name,deps,allows,ffi)
    return (*basic,archives,external) if details else basic


def audit_native_archive(data, archive_sha256):
    """Read archive bytes only. Never extract or execute archive members."""
    required(len(data) <= 67108864 and digest(data) == archive_sha256, "native archive digest mismatch")
    rows = {}
    files = set()
    total = 0
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tf:
        for m in tf:
            name = checked_component(m.name.rstrip("/"))
            required(name not in rows and (m.isfile() or m.isdir()) and
                     set(m.pax_headers) <= {"mtime", "atime", "ctime"} and 0 <= m.size <= 16777216,
                     "unsupported native archive entry")
            if m.isdir():
                required(m.size == 0, "nonempty native archive directory")
                rows[name] = None
                continue
            total += m.size
            required(total <= 67108864 and len(rows) < 10000, "native archive exceeds audit bounds")
            content = tf.extractfile(m).read()
            required(len(content) == m.size, "partial native archive member")
            rows[name] = digest(content)
            files.add(name)
    roots = {p.split("/")[0] for p in rows}
    direct = "include" in roots or "lib" in roots
    required(direct or len(roots) == 1, "ambiguous native archive wrapper")
    hashes = {}
    for path, h in rows.items():
        parts = path.split("/")
        required(all("/".join(parts[:i]) not in files for i in range(1, len(parts))), "native archive file/dir collision")
        if not direct and len(parts) == 1:
            required(h is None, "native archive wrapper must be directory")
            continue
        rel = path if direct else path.split("/", 1)[1]
        required(rel != ".archive-sha256" and rel not in hashes, "native archive marker collision")
        if h is not None:
            hashes[rel] = h
    required(any(p.startswith(("lib/", "include/")) for p in hashes), "native archive payload missing")
    hashes[".archive-sha256"] = digest((archive_sha256 + "\n").encode())
    return hashes


def absolute_lexical(value):
    return (type(value) is str and value != "/" and not value.startswith("//") and
            Path(value).is_absolute() and str(Path(value)) == value and
            all(p not in (".","..") for p in Path(value).parts) and
            all(ord(c) >= 32 and ord(c) != 127 for c in value))


def catalog_archive_inputs(raw):
    ix = wire(raw)
    required(type(ix) is dict and set(ix)=={"version","archives"} and type(ix.get("version")) is int and
             ix["version"] == 1 and type(ix.get("archives")) is list and len(ix["archives"]) <= 64,
             "invalid pinned local archive index")
    rows = {}
    for row in ix["archives"]:
        required(type(row) is dict and set(row)=={"sha256","archive","slot"},"invalid local archive index row")
        sha = row["sha256"]
        required(hexdigest(sha) and sha not in rows and absolute_lexical(row["archive"]) and
                 absolute_lexical(row["slot"]) and Path(row["slot"]).name == sha,
                 "invalid/duplicate archive index input")
        rows[sha] = row
    return rows


def audit_archive_pins(rows, expected):
    """Validate native reported pins against literal committed metadata only."""
    if not rows:
        return
    selected = [x for x in rows if x["target"] == "linux-x64"]
    required(len(selected)==1,"committed native archive host pin missing or ambiguous")
    row = selected[0]
    sha = row["sha256"]
    required(sha not in expected or expected[sha] == row,"contradictory committed native archive pin")
    expected[sha] = row


def audit_fetch(prepared, row, locked):
    name, frozen = row["name"], row["frozen"]
    raw = bounded_regular(prepared / (name + ".json"))
    err = bounded_regular(prepared / (name + ".stderr"))
    require_hashes = (digest(raw), digest(err)) == (row["stdout_sha256"], row["stderr_sha256"])
    required(require_hashes and type(row["exit_code"]) is int and row["exit_code"] == 0,
             "offline package receipt bytes/status differ")
    r = wire(raw)
    required(r["ok"] is True and r["command"] == "fetch" and r["frozen"] is frozen
             and type(r["count"]) is int and r["count"] == len(locked) and len(r["deps"]) == len(locked),
             "offline package receipt is incomplete")
    seen = set()
    for dep in r["deps"]:
        name = dep["name"]
        required(name not in seen and name in locked, "unexpected or duplicate frozen package")
        seen.add(name)
        expected = locked[name]
        required((dep["version"], dep["rev"], dep["hash"], dep["path"], dep["allow_ffi"]) ==
                 (expected["version"], expected["commit"], expected["hash"], expected["path"], expected["allow_ffi"]),
                 "frozen package identity differs")
    required(seen == set(locked), "partial frozen package receipt")


def _validate_workspace(prepared, source, revision, entry, provider, archive_raw, hashes, git, env):
    raw = bounded_regular(prepared / "receipt.json")
    receipt = wire(raw)
    inputs_raw = bounded_regular(prepared / "inputs.json")
    inputs = wire(inputs_raw)
    graph = receipt["workspace"]
    required(receipt["version"] == inputs["version"] == 1 and receipt["origin"] == inputs["origin"] == ORIGIN
             and receipt["status"] == "workspace-checked" and receipt["checked_live"] is True
             and receipt["checked"] is True and inputs["checked"] is False
             and receipt["rust_ready"] is False and receipt["cargo_check"] is False
             and receipt["revision"] == inputs["revision"] == revision
             and receipt["compiler_sha"] == inputs["compiler_sha"] == BLOOD
             and receipt["compiler_sha256"] == inputs["compiler_sha256"] == hashes["compiler"]
             and receipt["git_sha256"] == inputs["git_sha256"] == hashes["git"]
             and receipt["archive_index_sha256"] == inputs["archive_index_sha256"] == digest(archive_raw)
             and receipt["inputs_sha256"] == digest(inputs_raw) and inputs["graph"] == graph
             and receipt["exit_code"] == 0 and graph["entry"] == entry and graph["toolchain"] == VERSION,
             "not a fresh complete original-workspace check receipt")
    files, modes = original_blobs(git, source, revision, env)
    originals = {p: digest(data) for p, data in files.items()}
    root = prepared / "pinned"
    tree = all_files(root, source_stage=True)
    require_ws = workspace_digest(root)
    require_tree = canonical_hash(originals)
    required(tree == files and inputs["original_file_sha256"] == originals and inputs["original_file_modes"] == modes
             and receipt["tracked_files"] == inputs["original_file_count"] == len(files)
             and receipt["blood_files"] == sum(p.endswith(".blood") for p in files)
             and receipt["workspace_sha256"] == inputs["workspace_sha256"] == require_ws
             and receipt["staged_tree_sha256"] == inputs["staged_tree_sha256"] == require_tree,
             "native original workspace committed byte/mode identities differ")
    patterns = workspace_members(files["workspace.blood"])
    required(graph["workspace_manifest_sha256"] == originals["workspace.blood"] and graph["unresolved"] == [],
             "native original workspace manifest or unresolved edge differs")
    paths = {p.removesuffix("/package.blood") for p in files if p.endswith("/package.blood")
             and any(member_matches(p.removesuffix("/package.blood"), pattern) for pattern in patterns)}
    members, locked = graph["members"], graph["locked"]
    required({m["path"] for m in members.values()} == paths and len(paths) == len(members) and entry in members,
             "reported native local package paths differ from committed workspace membership")
    expected_pins = {}
    for name, member in members.items():
        path = member["path"]
        manifest = path + "/package.blood"
        audited = member_audit(files[manifest],details=True)
        audit_archive_pins(audited[4],expected_pins)
        required(all((d in locked) if d in audited[5] else (d in members) for d in audited[1]),
                 "committed package dependency source disagrees with complete local/locked set")
        inside = [p for p in files if p.startswith(path + "/") and p != manifest]
        counters = dict(Counter(Path(p).suffix for p in inside if Path(p).suffix in NATIVE_SUFFIX))
        required(audited[:4] == (name, member["deps"], member["allows_ffi"], member["declares_ffi"])
                 and member["manifest_sha256"] == originals[manifest] and member["native_files"] == counters
                 and member["blood_files"] == sum(p.endswith(".blood") for p in inside)
                 and member["test_files"] == sum(p.endswith("_tests.blood") for p in inside),
                 "reported original member metadata differs")
    lock = files.get("package.lock")
    required(graph["lock_sha256"] == (digest(lock) if lock is not None else None)
             and locked == (lock_audit(lock) if lock is not None else {}) and not set(locked) & set(members),
             "native lock bytes or declared dependency identity differs")
    edges = {n: p["deps"] for n, p in {**members, **locked}.items()}
    order = graph["declared_dependency_order"]
    topo_audit(order, edges, whole=False)
    topo_audit(graph["all_package_order"], edges, whole=True)
    # Independent audit of the *reported,* committed-edge-validated
    # reachability. This cannot select, stage, or invoke any package.
    reachable, pending = set(), [entry]
    while pending:
        name = pending.pop()
        if name in reachable:
            continue
        reachable.add(name)
        pending.extend(edges[name])
    required(order and order[-1] == entry and set(order)==reachable and
             sorted(set(members) - reachable) == graph["outside_entry"],
             "reported entry/package ordering differs from committed reachability")
    assert_head(git, provider, BLOOD, env)
    require_mirror = MIRROR_KEY if locked else None
    required(receipt["mirror_key"] == require_mirror and set(graph["provider_manifest_sha256"]) == set(locked),
             "native mirror/locked provider provenance differs")
    if locked:
        mirror = directory(prepared / "pkgs" / "git" / (MIRROR_KEY + ".git"))
        assert_head(git, mirror, BLOOD, env)
        for name, dep in locked.items():
            blob = f"{BLOOD}:{dep['path']}/package.blood"
            original = git_read(git, provider, ["cat-file", "blob", blob], env)
            required(digest(original) == graph["provider_manifest_sha256"][name] and
                     git_read(git, mirror, ["cat-file", "blob", blob], env) == original,
                     "locked provider manifest differs from committed mirror identity")
            audit = member_audit(original,details=True)
            required(audit[0]==name and set(audit[1])==set(dep["deps"]) and
                     all(d in locked for d in audit[1]) and (not audit[3] or dep["allow_ffi"]),
                     "locked provider metadata disagrees with committed lock")
            audit_archive_pins(audit[4],expected_pins)
    expected_archives = catalog_archive_inputs(archive_raw)
    slots = receipt["native_slots"]
    required(set(slots) == set(expected_archives) == set(expected_pins) and
             wire(bounded_regular(prepared / "native-slots.json")) == slots,
             "native archive receipt differs from actual committed manifest pins")
    for sha, row in slots.items():
        index = expected_archives[sha]
        tar = bounded_regular(Path(index["archive"]), 67108864)
        expected = audit_native_archive(tar, sha)
        trusted = {p: digest(b) for p, b in all_files(Path(index["slot"])).items()}
        staged = {p: digest(b) for p, b in all_files(prepared / "pkgs" / "native" / sha).items()}
        pin = expected_pins[sha]
        required(row["target"] == pin["target"] and row["url"] == pin["url"] and row["archive_sha256"] == sha and
                 expected == trusted == staged == row["file_sha256"] and row["files"] == len(expected)
                 and row["file_hashes_sha256"] == canonical_hash(expected),
                 "trusted/copy native archive bytes differ from original artifact")
    fetches = receipt["fetch_checks"]
    expected_fetches = [("fetch", False), ("fetch-frozen", True), ("fetch-frozen-after-check", True)] if lock is not None else []
    required([(x["name"], x["frozen"]) for x in fetches] == expected_fetches
             and receipt["frozen_packages"] is bool(expected_fetches), "incomplete frozen lock proof")
    for row in fetches:
        audit_fetch(prepared, row, locked)
    check = bounded_regular(prepared / "workspace-check.json")
    err = bounded_regular(prepared / "workspace-check.stderr")
    status = wire(check)
    packages = receipt["checked_packages"]
    required(receipt["checker_sha256"] == digest(check) and receipt["checker_stderr_sha256"] == digest(err)
             and status["ok"] is True and status["stage"] == "check" and status["diagnostics"] == []
             and status["packages"] == packages and len(set(packages)) == len(packages)
             and set(packages) == set(edges) and hexdigest(receipt["bindings"]) and status["bindings"] == receipt["bindings"]
             and type(receipt["definitions"]) is int and status["defs"] == receipt["definitions"],
             "official complete workspace check identity differs")
    return receipt, graph, files, raw


def validate_workspace_result(prepared, source, revision, entry, provider, archive_raw, hashes, git, env):
    try:
        return _validate_workspace(prepared, source, revision, entry, provider, archive_raw, hashes, git, env)
    except TargetError:
        raise
    except (KeyError, TypeError, AttributeError, OSError, ValueError, IndexError, UnicodeError,
            tarfile.TarError, subprocess.CalledProcessError) as exc:
        raise TargetError(f"malformed or inconsistent native workspace evidence: {exc}") from exc


def prepare_native_workspace(out, source, revision, entry, provider, compiler, stage_exe, archive_index, receipt, *, git=None):
    """Fresh native full check + independent receipt audit and exact source copy.

    The private verified cache/raw receipts remain under native-workspace/.
    This is not an arbitrary external receipt import endpoint.
    """
    out, source, provider = map(directory, (out, source, provider))
    compiler, stage_exe, archive_index = map(Path, (compiler, stage_exe, archive_index))
    git = Path(git or shutil.which("git") or "").resolve()
    tools = {"compiler": compiler, "stage": stage_exe, "git": git}
    hashes = {k: digest(bounded_regular(v, 268435456)) for k, v in tools.items()}
    archive_raw = bounded_regular(archive_index)
    ix = catalog_archive_inputs(archive_raw)
    protected = [source, provider, compiler.parent, archive_index, git, stage_exe,
                 *[Path(row[k]) for row in ix.values() for k in ("archive", "slot")]]
    required(all(out != p and p not in out.parents for p in protected), "output is within immutable input")
    env = git_env(out)
    assert_head(git, source, revision, env)
    assert_head(git, provider, BLOOD, env)
    prepared = out / "native-workspace"
    cmd = [str(stage_exe), "--workspace-check", str(source), revision, entry, str(provider), BLOOD,
           str(archive_index), digest(archive_raw), str(git), hashes["git"], str(compiler), hashes["compiler"], str(prepared)]
    with (out / "native-workspace.stdout").open("xb") as stdout, (out / "native-workspace.stderr").open("xb") as stderr:
        result = subprocess.run(cmd, cwd=out, stdout=stdout, stderr=stderr, env=os.environ.copy())
    required(result.returncode == 0, f"native original workspace refused (exit {result.returncode}); see native-workspace.stderr")
    required(all(digest(bounded_regular(v, 268435456)) == hashes[k] for k, v in tools.items())
             and bounded_regular(archive_index) == archive_raw, "native workspace inputs/executable changed")
    r, graph, files, raw = validate_workspace_result(prepared, source, revision, entry, provider, archive_raw, hashes, git, env)
    # Retain the existing source/check evidence layout without duplicating the
    # package cache or weakening the native proof by relocating its raw inputs.
    dest = out / "pinned"
    dest.mkdir()
    for path, data in files.items():
        p = dest / checked_component(path)
        p.parent.mkdir(exist_ok=True, parents=True)
        with p.open("xb") as f:
            f.write(data)
    subprocess.run([str(git), "init", "--quiet", "--template=", str(dest)], env=env, check=True)
    required(all_files(dest, source_stage=True) == files and workspace_digest(dest) == r["workspace_sha256"],
             "copied native original workspace differs")
    for name in ("workspace-check.json", "workspace-check.stderr", "version.stdout", "version.stderr",
                 *[x["name"] + suffix for x in r["fetch_checks"] for suffix in (".json", ".stderr")]):
        with (out / name).open("xb") as f:
            f.write(bounded_regular(prepared / name))
    proof = dict(origin="fresh-blood-native-original-workspace", executable_sha256=hashes["stage"],
                 git_sha256=hashes["git"], receipt_sha256=digest(raw), inputs_sha256=r["inputs_sha256"],
                 staged_tree_sha256=r["staged_tree_sha256"], checker_sha256=r["checker_sha256"],
                 package_cache="native-workspace/pkgs", definitions=r["definitions"], actual_workspace_checks=1,
                 archive_index_sha256=r["archive_index_sha256"], frozen_fetch_checks=len(r["fetch_checks"]))
    ws = dict(graph, checked_packages=r["checked_packages"], bindings=r["bindings"],
              frozen_packages=r["frozen_packages"], native_slots={k: {"files": v["files"],
              "file_hashes_sha256": v["file_hashes_sha256"]} for k, v in r["native_slots"].items()})
    receipt.update(status="workspace-checked", checked=True, rust_ready=False, cargo_check=False,
                   scope=r["scope"], revision=revision, compiler_sha=BLOOD, compiler_sha256=hashes["compiler"],
                   tracked_files=r["tracked_files"], workspace_sha256=r["workspace_sha256"], workspace=ws,
                   rust_blockers={"multiple_packages": list(graph["members"]), "external_packages": list(graph["locked"]),
                                  "ffi": [n for n, m in graph["members"].items() if m["declares_ffi"]]},
                   native_workspace=proof)
    return prepared
