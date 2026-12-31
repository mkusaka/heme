#!/usr/bin/env python3
"""Record generation and prove that the new Rust is from the checked-call path."""
from collections import Counter
import argparse
import difflib
import hashlib
import json
from pathlib import Path


def sha(data):
    return hashlib.sha256(data).hexdigest()


def lines(path):
    return path.read_text().splitlines()


def compare_dirs(before, after):
    names = {p.relative_to(before).as_posix() for p in before.rglob("*.rs")}
    names |= {p.relative_to(after).as_posix() for p in after.rglob("*.rs")}
    changed, missing = {}, []
    for name in sorted(names):
        old, new = before / name, after / name
        if not old.is_file() or not new.is_file():
            missing.append(name)
            continue
        a, b = old.read_bytes(), new.read_bytes()
        if a != b:
            patch = list(difflib.unified_diff(
                a.decode().splitlines(), b.decode().splitlines(), fromfile="old/"+name, tofile="new/"+name))
            changed[name] = {"before": sha(a), "after": sha(b),
                             "changed_lines": sum(line.startswith(("+", "-")) for line in patch[2:]),
                             "diff": "\n".join(patch)}
    return {"files": len(names), "changed": changed, "missing": missing}


def main():
    p = argparse.ArgumentParser()
    for pos in ("old_raw", "new_raw", "old_patched", "new_patched"):
        p.add_argument(pos, type=Path)
    p.add_argument("--checked-crate", type=Path, required=True)
    a = p.parse_args()
    old_msgs = lines(a.old_raw / "messages.txt")
    new_msgs = lines(a.new_raw / "messages.txt")
    meta = {}
    for name in ("omitted.txt", "used.txt", "used_program.txt"):
        old, new = (a.old_raw / name).read_bytes(), (a.new_raw / name).read_bytes()
        meta[name] = {"same": old == new, "old_sha256": sha(old), "new_sha256": sha(new)}
        if old != new:
            meta[name]["diff"] = "\n".join(difflib.unified_diff(
                old.decode().splitlines(), new.decode().splitlines(), fromfile="old", tofile="new"))
    exact = {}
    for q in sorted(a.new_patched.rglob("*.rs")):
        name = q.relative_to(a.new_patched).as_posix()
        if name == "mods.rs":
            continue
        pth = a.checked_crate / name
        exact[name] = pth.exists() and pth.read_bytes() == q.read_bytes()
    raw = compare_dirs(a.old_raw, a.new_raw)
    patched = compare_dirs(a.old_patched, a.new_patched)
    result = {"before_diagnostics": len(old_msgs), "after_diagnostics": len(new_msgs),
              "removed_diagnostics": list((Counter(old_msgs)-Counter(new_msgs)).elements()),
              "added_diagnostics": list((Counter(new_msgs)-Counter(old_msgs)).elements()),
              "raw": raw, "patched": patched, "metadata": meta,
              "generated_files_equal_checked_crate": sum(exact.values()),
              "generated_files": len(exact),
              "different_from_checked_crate": [k for k,v in exact.items() if not v]}
    print(json.dumps(result, indent=2, ensure_ascii=False))
    # No silent acceptance of unrelated changes or an abandoned generation.
    fail = bool(new_msgs) or not exact or not all(exact.values())
    fail |= bool(raw["missing"] or patched["missing"] or patched["changed"])
    fail |= not meta["omitted.txt"]["same"]
    return fail


if __name__ == "__main__":
    raise SystemExit(main())

