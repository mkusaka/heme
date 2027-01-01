"""Immutable v7-r5b historical input pins (no compiler execution)."""
from pathlib import Path, PurePosixPath
import hashlib
import json
import os
import re
import stat

HERE = Path(__file__).resolve().parent
PINS_SHA256 = "68913c5f34e66df8c87937f92ac8230fc45056046ec32fd809bfe96d303aca64"
MANIFEST_FIELDS = {
    "version", "workspace_root", "workspace_sha256", "exporter_sha256",
    "semantic_exporter_sha256", "syntax_exporter_sha256", "files",
}
ROW_FIELDS = {
    "relative", "source", "facts", "facts_sha256", "syntax", "syntax_sha256",
}
SKIP = {".git", ".blood", "__pycache__"}


def need(ok, msg):
    if not ok:
        raise ValueError(msg)


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def regular(path):
    p = Path(path).absolute()
    need(p.resolve(strict=True) == p and stat.S_ISREG(p.lstat().st_mode),
         "canonical regular file required: " + p.name)
    return p


def directory(path):
    p = Path(path).absolute()
    need(p.resolve(strict=True) == p and stat.S_ISDIR(p.lstat().st_mode),
         "canonical existing directory required: " + p.name)
    return p


def read(path, expected=None):
    p = regular(path)
    a = p.stat()
    b = p.read_bytes()
    z = p.stat()
    need((a.st_dev, a.st_ino, a.st_size, a.st_mtime_ns) ==
         (z.st_dev, z.st_ino, z.st_size, z.st_mtime_ns) and len(b) == a.st_size,
         "file changed while reading: " + p.name)
    if expected is not None:
        need(re.fullmatch("[0-9a-f]{64}", expected) and sha(b) == expected,
             "SHA-256 mismatch: " + p.name)
    return b


def h(path):
    return sha(read(path))


def pin(path, expected):
    p = regular(path)
    read(p, expected)
    return p


def fresh(path, outside=()):
    p = Path(path).absolute()
    need(p.parent.resolve(strict=True) == p.parent and not p.exists()
         and not p.is_symlink() and all(not p.is_relative_to(Path(q)) for q in outside),
         "fresh output outside inputs required")
    return p


def dump(path, data):
    with Path(path).open("x", encoding="utf-8", newline="\n") as f:
        json.dump(data, f, sort_keys=True, ensure_ascii=False, indent=2)
        f.write("\n")


def canonical(data):
    return json.dumps(data, sort_keys=True, ensure_ascii=True,
                      separators=(",", ":")).encode("utf-8")


def pins(scope):
    data = json.loads(read(HERE / "historical-pins.json", PINS_SHA256))
    need(data["schema"] == "blood2rs-v7-r5b-legacy-refusal-historical-pins-v1",
         "historical pin schema")
    return data["scopes"][scope]


def safe_fragment(name):
    return name not in ("", ".", "..") and all(
        32 <= ord(c) < 127 and c not in '"\\/' for c in name)


def workspace_digest(root):
    """Same v1 sorted path -> SHA digest contract as workspace_input.blood."""
    root = directory(root)
    rows = {}
    for current, dirs, files in os.walk(root, followlinks=False):
        dirs[:] = [x for x in dirs if x not in SKIP]
        for name in dirs + [x for x in files if x not in SKIP]:
            need(safe_fragment(name), "noncanonical workspace member")
            p = Path(current) / name
            need(not p.is_symlink(), "symlink in workspace: " + name)
            if p.is_dir():
                continue
            if name.endswith(".blood") or name == "package.lock":
                rel = p.relative_to(root).as_posix()
                need(len(PurePosixPath(rel).parts) <= 97, "workspace depth")
                rows[rel] = h(p)
    need(rows, "empty workspace")
    return sha(canonical(rows))


def verify_manifest(scope, path, full_workspace=False):
    """Validate a relocated native InputManifest against historical data bytes.

    A data-only run needs the complete selected co-input set, not a projected
    workspace tree. A native run MUST additionally verify the whole tree hash.
    Historical absolute-path manifest hashes are NOT relocation constraints.
    """
    expected = pins(scope)
    p = regular(path)
    raw = read(p)
    m = json.loads(raw)
    need(set(m) == MANIFEST_FIELDS and type(m["version"]) is int
         and m["version"] == 1, "native InputManifest version/fields")
    for key in ("workspace_sha256", "exporter_sha256", "semantic_exporter_sha256",
                "syntax_exporter_sha256"):
        need(m[key] == expected[key], "historical identity mismatch: " + key)
    w = directory(m["workspace_root"])
    need(str(w) == m["workspace_root"], "absolute canonical workspace root")
    need(len(m["files"]) == len(expected["files"]), "exact selected co-input count")
    for actual, want in zip(m["files"], expected["files"]):
        rel = want["relative"]
        need(set(actual) == ROW_FIELDS and actual["relative"] == rel and
             actual["source"] == str(w / rel), "exact ordered source identity: " + rel)
        source = read(actual["source"], want["source_sha256"])
        for k in ("facts", "syntax"):
            need(actual[k + "_sha256"] == want[k + "_sha256"] and
                 str(regular(actual[k])) == actual[k], "exact " + k + " path/hash pin")
            b = read(actual[k], want[k + "_sha256"])
            need(len(b) == want[k + "_bytes"], "historical " + k + " size")
            if rel == expected["target_relative"]:
                d = json.loads(b)
                field = "source_file" if k == "facts" else "file"
                need(d[field] == rel and d["source_sha256"] == sha(source),
                     "same actual source identity")
                if k == "facts":
                    need(d["workspace_sha256"] == expected["workspace_sha256"] and
                         d["exporter_sha256"] == expected["exporter_sha256"],
                         "same actual fact provenance")
    if full_workspace:
        need(workspace_digest(w) == expected["workspace_sha256"],
             "complete projected workspace differs from historical source tree")
    need(h(p) == sha(raw), "manifest changed")
    return m
