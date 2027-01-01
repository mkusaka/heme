#!/usr/bin/env python3
"""Reconstruct an explicitly hash-pinned reduced Blood compiler candidate in a fresh isolated root.

No build, network access, git fetch/push, or source checkout mutation. The output
must be a fresh directory outside every Git checkout. --verify-existing checks
an already prepared exact base against the same archive/patch without copying.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import stat
import subprocess
import tarfile

PIN = "c3b7430d145ebedb7248e0b92a86780d14c8c211"
WORKSPACE = b'Workspace { members: ["std", "compiler", "pkg/**"] }\n'
ARCHIVE = ("compiler", "std", "pkg/core", "pkg/binfmt", "pkg/diff", "pkg/verify", "package.blood")
GIT_ENV = dict({k:v for k,v in os.environ.items() if not k.startswith("GIT_")},
               LC_ALL="C", GIT_OPTIONAL_LOCKS="0", GIT_NO_LAZY_FETCH="1",
               GIT_ALLOW_PROTOCOL="file", GIT_CONFIG_GLOBAL=os.devnull,
               GIT_CONFIG_NOSYSTEM="1", GIT_TERMINAL_PROMPT="0")

def require(ok, why):
    if not ok:
        raise ValueError(why)

def sha(data):
    return hashlib.sha256(data).hexdigest()

def file_sha(p):
    h = hashlib.sha256()
    with p.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()

def git(checkout, *args):
    return subprocess.check_output(["git", "-C", str(checkout), *args], env=GIT_ENV)

def safe_path(name):
    p = PurePosixPath(name)
    require(not p.is_absolute() and ".." not in p.parts and "." not in p.parts and "\\" not in name, "unsafe archive path")
    require(name.rstrip("/") == p.as_posix(), "noncanonical archive path")
    return p

def allowed(p):
    name = p.as_posix()
    return any(name == root or name.startswith(root + "/") for root in ARCHIVE)

def exact_stock(checkout):
    require(git(checkout, "rev-parse", "--verify", "HEAD").decode().strip() == PIN, "wrong upstream commit")
    require(git(checkout, "status", "--porcelain=v1", "--untracked-files=all") == b"", "upstream checkout must be clean")
    require(Path(git(checkout, "rev-parse", "--show-toplevel").decode().strip()).resolve() == checkout, "checkout root required")

def read_manifest(path, patch, manifest_sha, patch_sha):
    require(all(re.fullmatch("[0-9a-f]{64}", h) for h in (manifest_sha,patch_sha)), "explicit SHA256 pins required")
    require(file_sha(path) == manifest_sha and file_sha(patch) == patch_sha, "wrong exact manifest or patch")
    root = json.loads(path.read_bytes())
    expected = root["files"]
    require(root["compiler_sha"] == PIN and root["patch_sha256"] == patch_sha and 3214 <= len(expected) <= 3300, "manifest identity mismatch")
    require(expected["workspace.blood"] == sha(WORKSPACE), "synthetic workspace mismatch")
    require(all((name == "workspace.blood" or allowed(safe_path(name))) and re.fullmatch("[0-9a-f]{64}", value) for name,value in expected.items()), "unexpected manifest path or digest")
    text = patch.read_text()
    changed = set()
    for a,b in re.findall(r"^diff --git a/(\S+) b/(\S+)$", text, re.M):
        require(a == b and allowed(safe_path(a)) and a not in changed, "unexpected patch path")
        changed.add(a)
    require(changed and changed <= expected.keys(), "patch scope is outside accepted manifest")
    return expected, changed

def archive(checkout, destination, expected, changed):
    # git archive reads the pinned commit, not the worktree; regular source files only.
    cmd = ["git", "-C", str(checkout), "archive", "--format=tar", PIN, *ARCHIVE]
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, env=GIT_ENV)
    seen = {}
    try:
        with tarfile.open(fileobj=proc.stdout, mode="r|") as fs:
            for member in fs:
                p = safe_path(member.name)
                name = p.as_posix()
                if member.isdir():
                    require(name == "pkg" or allowed(p), "unexpected directory")
                    continue
                require(member.isfile() and allowed(p) and name not in seen and name in expected, "unexpected archive member")
                stream = fs.extractfile(member)
                require(stream is not None, "missing archive bytes")
                # Source file sizes in the pinned tree are small; stream and hash before writing.
                data = stream.read()
                require(len(data) == member.size, "short archive member")
                seen[name] = sha(data)
                if name not in changed:
                    require(seen[name] == expected[name], "unchanged stock bytes differ: " + name)
                if destination is not None:
                    out = destination.joinpath(*p.parts)
                    out.parent.mkdir(parents=True, exist_ok=True)
                    with out.open("xb") as dest:
                        dest.write(data)
        require(proc.wait() == 0, "git archive failed")
    finally:
        if proc.poll() is None:
            proc.terminate()
            proc.wait()
    # Every file not in the upstream archive must be an actual pinned patch addition (or the
    # explicitly reviewed synthetic Workspace). Every modified file is covered by exact final SHA.
    require(set(seen) | changed | {"workspace.blood"} == set(expected), "source member set differs")
    return len(seen)

def verify_source(out, expected):
    actual = {}
    for p in out.rglob("*"):
        require(not p.is_symlink(), "source symlink")
        mode = p.lstat().st_mode
        require(stat.S_ISREG(mode) or stat.S_ISDIR(mode), "nonregular source entry: " + str(p))
        if stat.S_ISREG(mode):
            rel = p.relative_to(out).as_posix()
            require(rel in expected, "unexpected prepared file: " + rel)
            actual[rel] = file_sha(p)
    require(actual == expected, "prepared source hash/file set differs")

def outside_git(parent):
    # Protect both the upstream repository and any unrelated worktree.
    p = subprocess.run(["git", "-C", str(parent), "rev-parse", "--show-toplevel"], capture_output=True, env=GIT_ENV)
    require(p.returncode != 0 and b"not a git repository" in p.stderr,
            "output must be outside every Git worktree (or Git inspection failed)")

def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--blood-checkout", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--patch", type=Path, required=True)
    ap.add_argument("--manifest", type=Path, required=True)
    ap.add_argument("--manifest-sha", required=True)
    ap.add_argument("--patch-sha", required=True)
    ap.add_argument("--verify-existing", action="store_true", help="read-only verification of exact prepared source; no duplicate directory")
    a = ap.parse_args()
    checkout = a.blood_checkout.resolve(strict=True)
    require(a.blood_checkout == checkout, "canonical absolute upstream checkout required")
    require(a.out.is_absolute() and not a.out.is_symlink(), "absolute nonsymlink output required")
    out = a.out.resolve()
    require(a.out == out, "canonical absolute output required")
    require(out != checkout and not out.is_relative_to(checkout) and not checkout.is_relative_to(out), "independent source root required")
    require(out.parent.is_dir(), "output parent must exist")
    outside_git(out.parent)
    exact_stock(checkout)
    patch, manifest = a.patch.resolve(strict=True), a.manifest.resolve(strict=True)
    require(a.patch == patch and a.manifest == manifest and
            stat.S_ISREG(patch.lstat().st_mode) and stat.S_ISREG(manifest.lstat().st_mode),
            "canonical regular patch and manifest required")
    expected, changed = read_manifest(manifest, patch, a.manifest_sha, a.patch_sha)
    if a.verify_existing:
        require(out.is_dir(), "existing exact source required")
        verify_source(out, expected)
        archived = archive(checkout, None, expected, changed)
        subprocess.run(["git", "apply", "--reverse", "--check", str(patch)], cwd=out, env=GIT_ENV, check=True)
    else:
        require(not out.exists(), "fresh output required; existing sources are never overwritten")
        out.mkdir(mode=0o700)
        archived = archive(checkout, out, expected, changed)
        (out / "workspace.blood").write_bytes(WORKSPACE)
        subprocess.run(["git", "apply", "--check", str(patch)], cwd=out, env=GIT_ENV, check=True)
        subprocess.run(["git", "apply", str(patch)], cwd=out, env=GIT_ENV, check=True)
        verify_source(out, expected)
        subprocess.run(["git", "apply", "--reverse", "--check", str(patch)], cwd=out, env=GIT_ENV, check=True)
    exact_stock(checkout)
    print(json.dumps({
        "compiler_sha": PIN, "patch_sha256": a.patch_sha, "source_manifest_sha256": a.manifest_sha,
        "workspace_sha256": sha(WORKSPACE), "upstream_archive_files": archived,
        "verified_source_files": len(expected), "patch_paths": len(changed),
        "mode": "verify-existing" if a.verify_existing else "fresh-prepare",
        "build_started": False, "source_checkout_unchanged": True,
    }, sort_keys=True))

if __name__ == "__main__":
    main()
