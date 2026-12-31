#!/usr/bin/env python3
"""Actual native original-workspace check on local synthetic Git fixtures.
No application entry, tests, host code or foreign library is executed.
"""
import argparse
import gzip
import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys
import tarfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from native_stage_import import BLOOD, git_env
from native_workspace_import import (prepare_native_workspace, validate_workspace_result, audit_native_archive,
                                     bounded_regular, catalog_archive_inputs)
from target_closure import TargetError


def sha(data):
    return hashlib.sha256(data).hexdigest()


def j(value):
    return (json.dumps(value, sort_keys=True, separators=(",", ":")) + "\n").encode()


def baseline():
    return {
        "workspace.blood": b'Workspace {toolchain:"0.0.28",members:["libs/*","app"]}\n',
        "libs/base/package.blood": b'Package {name:"base",caps:[]}\n',
        "libs/base/lib.blood": b"namespace base;\npub fn num() -> u64 {3}\n",
        "app/package.blood": b'Package {name:"app",caps:[],deps:[Dep {name:"base"}],entry:"app.main"}\n',
        "app/lib.blood": b"namespace app;\npub fn main() -> u8 { base.num().to_u8() }\n",
        "libs/unused/package.blood": b'Package {name:"unused",caps:[.Fs]}\n',
        "libs/unused/lib.blood": b"namespace unused;\npub fn x() -> u64 {7}\n",
        "original-doc.bin": b"ordinary non-source bytes \x00\xff",
        "README.md": b"committed document\n",
    }


class WorkspaceTests(unittest.TestCase):
    seq = 0

    def fixture(self, overrides=None, *, links=()):
        WorkspaceTests.seq += 1
        d = self.work / ("full-%03d" % WorkspaceTests.seq)
        d.mkdir()
        repo = d / "repo"
        repo.mkdir()
        files = baseline()
        files.update(overrides or {})
        for p, b in files.items():
            path = repo / p
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_bytes(b)
        for path, target in links:
            (repo / path).symlink_to(target)
        git = [str(self.git), "-C", str(repo)]
        subprocess.run([*git, "init", "--quiet", "--template="], check=True)
        subprocess.run([*git, "add", "."], check=True)
        subprocess.run([*git, "-c", "user.name=fixture", "-c", "user.email=fixture@localhost", "commit",
                        "-qm", "local full checker fixture"], check=True)
        rev = subprocess.check_output([*git, "rev-parse", "HEAD"], text=True).strip()
        index = d / "archive-index.json"
        index.write_bytes(j({"version": 1, "archives": []}))
        return d, repo, rev, index

    def command(self, repo, rev, ix, out, *, compiler=None, compiler_sha=None):
        return [str(self.exe), "--workspace-check", str(repo), rev, "app", str(self.provider), BLOOD,
                str(ix), sha(ix.read_bytes()), str(self.git), self.git_sha, str(compiler or self.blood),
                compiler_sha or self.blood_sha, str(out)]

    def execute(self, repo, rev, ix, out, *, ok=False, reason=None):
        run = subprocess.run(self.command(repo, rev, ix, out), capture_output=True)
        if not ok:
            self.assertNotEqual(run.returncode, 0, run.stderr.decode(errors="replace"))
            self.assertFalse((out / "receipt.json").exists())
            if reason:
                self.assertIn(reason, run.stderr.decode(errors="replace"))
            return run
        self.assertEqual(run.returncode, 0, run.stderr.decode(errors="replace"))
        result = json.loads((out / "receipt.json").read_bytes())
        self.assertTrue(result["checked_live"])
        self.assertFalse(result["rust_ready"])
        self.assertFalse(result["cargo_check"])
        return result

    def test_actual_complete_original_workspace_and_dirty_worktree(self):
        d, repo, rev, ix = self.fixture()
        files = baseline()
        (repo / "app/lib.blood").write_bytes(b"dirty source deliberately invalid")
        (repo / "untracked.blood").write_bytes(b"not committed")
        out = d / "out"
        r = self.execute(repo, rev, ix, out, ok=True)
        inp = json.loads((out / "inputs.json").read_bytes())
        self.assertEqual(set(r["checked_packages"]), {"app", "base", "unused"})
        self.assertEqual(r["workspace"]["declared_dependency_order"], ["base", "app"])
        self.assertEqual(r["workspace"]["outside_entry"], ["unused"])
        self.assertEqual(r["tracked_files"], len(files))
        self.assertEqual(inp["original_file_sha256"], {p: sha(b) for p, b in files.items()})
        self.assertEqual(inp["original_file_modes"], {p: "100644" for p in files})
        self.assertEqual((out / "pinned/app/lib.blood").read_bytes(), files["app/lib.blood"])
        self.assertFalse((out / "pinned/untracked.blood").exists())
        self.assertEqual(r["fetch_checks"], [])
        self.assertIsNone(r["workspace"]["lock_sha256"])
        hashes = dict(compiler=self.blood_sha, git=self.git_sha)
        args = (out, repo, rev, "app", self.provider, ix.read_bytes(), hashes, self.git, git_env(d))
        self.assertEqual(validate_workspace_result(*args)[0]["bindings"], r["bindings"])
        for key, value in (("bindings", "1"*64), ("checked_packages", ["app", "base"]), ("tracked_files", 1),
                           ("inputs_sha256", "2"*64), ("definitions", 99), ("rust_ready", True), ("cargo_check", True)):
            with self.subTest(key=key):
                p = out / "receipt.json"
                original = p.read_bytes()
                changed = json.loads(original)
                changed[key] = value
                p.write_bytes(j(changed))
                with self.assertRaises(TargetError):
                    validate_workspace_result(*args)
                p.write_bytes(original)
        # Contradictory entry closure with internally consistent input and
        # receipt hashes must be caught by committed reachability audit.
        rp, ip = out/"receipt.json", out/"inputs.json"
        rb, ib = rp.read_bytes(), ip.read_bytes()
        changed, changed_input = json.loads(rb), json.loads(ib)
        changed["workspace"]["declared_dependency_order"] = ["base", "unused", "app"]
        changed["workspace"]["outside_entry"] = []
        changed_input["graph"] = changed["workspace"]
        changed_ib = j(changed_input)
        changed["inputs_sha256"] = sha(changed_ib)
        ip.write_bytes(changed_ib)
        rp.write_bytes(j(changed))
        with self.assertRaisesRegex(TargetError, "committed reachability"):
            validate_workspace_result(*args)
        rp.write_bytes(rb)
        ip.write_bytes(ib)
        p = out / "pinned/README.md"
        original = p.read_bytes()
        p.write_bytes(b"changed")
        with self.assertRaises(TargetError):
            validate_workspace_result(*args)
        p.write_bytes(original)

    def test_fresh_adapter(self):
        d, repo, rev, ix = self.fixture()
        out = d / "import"
        out.mkdir()
        receipt = {}
        prepared = prepare_native_workspace(out, repo, rev, "app", self.provider, self.blood,
                                            self.exe, ix, receipt, git=self.git)
        self.assertEqual(prepared, out / "native-workspace")
        self.assertEqual(receipt["status"], "workspace-checked")
        self.assertEqual(receipt["native_workspace"]["actual_workspace_checks"], 1)
        self.assertEqual((out / "pinned/README.md").read_bytes(), b"committed document\n")
        self.assertEqual((out / "workspace-check.json").read_bytes(), (prepared / "workspace-check.json").read_bytes())

    def test_input_roots_refused_without_output(self):
        d, repo, rev, ix = self.fixture()
        out = repo / "must-not-appear"
        self.execute(repo, rev, ix, out, reason="output is within immutable input")
        self.assertFalse(out.exists())
        fake = d / "toolchain"
        fake.mkdir()
        tool = fake / "blood"
        tool.write_bytes(b"must not execute")
        result = subprocess.run(self.command(repo, rev, ix, fake / "created", compiler=tool,
                                             compiler_sha=sha(tool.read_bytes())), capture_output=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(b"output is within immutable input", result.stderr)
        self.assertFalse((fake / "created").exists())

    def test_adapter_input_lexical_and_nofollow(self):
        d, repo, rev, ix = self.fixture()
        sha_value = "a"*64
        for archive, slot in (("relative.tar.gz", str(d/sha_value)),
                              (str(d/"artifact.tar.gz"), "relative/"+sha_value),
                              (str(d)+"/../artifact.tar.gz", str(d/sha_value)),
                              ("//ambiguous/archive.tar.gz", str(d/sha_value))):
            with self.subTest(archive=archive,slot=slot):
                raw=j({"version":1,"archives":[{"sha256":sha_value,"archive":archive,"slot":slot}]})
                with self.assertRaises(TargetError):
                    catalog_archive_inputs(raw)
        link=d/"linked-read"
        link.symlink_to(ix)
        with self.assertRaises(TargetError):
            bounded_regular(link)
        with self.assertRaises(TargetError):
            bounded_regular(d/"absent")

    def test_index_duplicate_json(self):
        d, repo, rev, ix = self.fixture()
        ix.write_bytes(b'{"version":1,"version":1,"archives":[]}')
        self.execute(repo, rev, ix, d / "out", reason="duplicate local archive index JSON")
        self.assertFalse((d / "out").exists())

    def test_nonregular_original_git_blob(self):
        d, repo, rev, ix = self.fixture(links=(("linked-original", "README.md"),))
        self.execute(repo, rev, ix, d / "out", reason="nonregular or linked committed graph entry")

    def test_unknown_dependency_refuses(self):
        d, repo, rev, ix = self.fixture({"app/package.blood": b'Package {name:"app",caps:[],deps:[Dep{name:"not_present"}]}\n'})
        self.execute(repo, rev, ix, d / "out", reason="unresolved or nonlocal unpinned original dependency")

    def test_unverified_external_lock_refuses(self):
        lock = f'Lock {{deps:[LockedDep {{name:"other",url:"https://example.invalid/unused.git",version:"1",ref:"r",commit:"{BLOOD}",hash:"blake3:{"1"*64}",path:"pkg/other"}}]}}\n'
        d, repo, rev, ix = self.fixture({"package.lock": lock.encode()})
        self.execute(repo, rev, ix, d / "out", reason="unsupported or invalid offline locked dependency")

    def test_official_frozen_local_provider_mirror(self):
        # Official pinned crypto package; no FFI, native library, host
        # application or fixture entry execution is involved.
        lock = f"""Lock {{
  deps: [
    LockedDep {{
      name: "crypto"
      url: "https://github.com/anomalyco/blood.git"
      version: "0.1.0"
      ref: "refs/tags/v0.0.28"
      commit: "{BLOOD}"
      hash: "blake3:af00622aba5fb0bfcf51ee42ca4ca2c5e69a596cde2d53a7b727f53084a3a581"
      path: "pkg/crypto"
    }}
  ]
}}
""".encode()
        manifest = b'Package {name:"app",caps:[],deps:[Dep{name:"base"},Dep{name:"crypto",source:.Blood}],entry:"app.main"}\n'
        d, repo, rev, ix = self.fixture({"app/package.blood": manifest, "package.lock": lock})
        out = d / "out"
        r = self.execute(repo, rev, ix, out, ok=True)
        self.assertEqual(set(r["checked_packages"]), {"app", "base", "unused", "crypto"})
        self.assertEqual(r["mirror_key"], "a948e0a4bcb56f2d5d34c30dcbf9486f04fd9b066d1fc6bfe72ab50f6a1551a6")
        self.assertTrue(r["frozen_packages"])
        self.assertEqual([row["name"] for row in r["fetch_checks"]], ["fetch","fetch-frozen","fetch-frozen-after-check"])
        self.assertEqual((out / "pinned/package.lock").read_bytes(), lock)
        for name in ("fetch", "fetch-frozen", "fetch-frozen-after-check"):
            x = json.loads((out / (name+".json")).read_bytes())
            self.assertTrue(x["ok"])
            self.assertEqual(x["count"], 1)
            self.assertEqual(x["deps"][0]["name"], "crypto")
            self.assertEqual(x["deps"][0]["rev"], BLOOD)
        args = (out, repo, rev, "app", self.provider, ix.read_bytes(),
                dict(compiler=self.blood_sha,git=self.git_sha),self.git,git_env(d))
        self.assertEqual(validate_workspace_result(*args)[0]["bindings"], r["bindings"])

    def tar_fixture(self, style="normal", damage_slot=False, extra_slot=False, missing=False):
        data = b"local test header\n"
        raw = io.BytesIO()
        with tarfile.open(fileobj=raw, mode="w", format=tarfile.PAX_FORMAT) as tar:
            info = tarfile.TarInfo("wrap/include/header.h")
            info.size = len(data)
            info.mtime = 1700000000.25
            if style == "pax":
                info.pax_headers = {"path": "wrap/include/other.h"}
            if style == "symlink":
                info.type = tarfile.SYMTYPE
                info.linkname = "header.h"
                info.size = 0
                tar.addfile(info)
            else:
                tar.addfile(info, io.BytesIO(data))
            if style == "duplicate":
                tar.addfile(info, io.BytesIO(data))
        artifact = gzip.compress(raw.getvalue(), mtime=0)
        if style == "truncated":
            artifact = artifact[:len(artifact) // 2]
        identity = sha(artifact)
        manifest = ('Package {name:"app",caps:[],deps:[Dep{name:"base"}],ffi:Ffi {symbols:[],'
                    'archives:[Archive {target:"linux-x64",url:"https://example.invalid/fixture.tar.gz",sha256:"'
                    + identity + '"}]}}\n').encode()
        d, repo, rev, ix = self.fixture({"app/package.blood": manifest})
        archive = d / "artifact.tar.gz"
        archive.write_bytes(artifact)
        slot = d / identity
        (slot / "include").mkdir(parents=True)
        if not missing:
            (slot / "include/header.h").write_bytes(b"changed payload" if damage_slot else data)
        (slot / ".archive-sha256").write_text(identity + "\n")
        if extra_slot:
            (slot / "include/unexpected").write_bytes(b"extra")
        ix.write_bytes(j({"version":1,"archives":[{"sha256":identity,"archive":str(archive),"slot":str(slot)}]}))
        return d, repo, rev, ix, archive, slot

    def test_raw_archive_audit_and_slot_tamper(self):
        d, repo, rev, ix, archive, slot = self.tar_fixture(damage_slot=True)
        expected = audit_native_archive(archive.read_bytes(), sha(archive.read_bytes()))
        self.assertEqual(set(expected), {".archive-sha256", "include/header.h"})
        self.execute(repo, rev, ix, d / "out", reason="file identity differs")
        self.assertFalse((d / "out/workspace-check.json").exists())

    def test_extra_or_missing_unpacked_bytes(self):
        for k in ("extra", "missing"):
            with self.subTest(case=k):
                d, repo, rev, ix, _, _ = self.tar_fixture(extra_slot=k=="extra", missing=k=="missing")
                self.execute(repo, rev, ix, d / "out", reason="native archive slot file set differs" if k=="missing" else "unrecorded native slot")

    def test_nonregular_or_ambiguous_archive_refusal(self):
        for style, reason in (("symlink", "linked native archive entry"),
                              ("duplicate", "duplicate native archive entry"),
                              ("pax", "unsupported PAX metadata"),
                              ("truncated", "invalid or excessive native gzip")):
            with self.subTest(case=style):
                d, repo, rev, ix, _, _ = self.tar_fixture(style)
                self.execute(repo, rev, ix, d / "out", reason=reason)
                self.assertFalse((d / "out/workspace-check.json").exists())

    def test_native_archive_pin(self):
        d, repo, rev, ix, archive, _ = self.tar_fixture()
        archive.write_bytes(archive.read_bytes() + b"changed")
        self.execute(repo, rev, ix, d / "out", reason="file identity differs")

    def test_actual_pinned_native_archive_payload_check_only(self):
        if self.actual_archive_index is None:
            self.skipTest("explicit already obtained official native archive/index required")
        data = self.actual_archive_index.read_bytes()
        rows = json.loads(data)["archives"]
        self.assertEqual(len(rows), 1)
        identity = rows[0]["sha256"]
        self.assertEqual(identity, "eca8d3abe9fdde789e2a13c6585b7289cbd0a63378c9756216a3efc41cf80597")
        manifest = ('Package {name:"app",caps:[],deps:[Dep{name:"base"}],ffi:Ffi {symbols:[],'
                    'archives:[Archive {target:"linux-x64",url:"https://anoma.ly/release/awslc/files/'
                    + identity + '/awslc-5.19.0-1-linux-x64.tar.gz",sha256:"' + identity + '"}]}}\n').encode()
        d, repo, rev, ix = self.fixture({"app/package.blood": manifest})
        ix.write_bytes(data)
        out = d / "out"
        r = self.execute(repo, rev, ix, out, ok=True)
        slot = r["native_slots"][identity]
        self.assertEqual(slot["files"], 103)
        self.assertEqual(slot["file_hashes_sha256"], "3e30f5c0116f39a0e45e9646509e2b4fb88aff4c64e106ace54610489d7fe7fb")
        self.assertEqual(set(r["checked_packages"]), {"app", "base", "unused"})
        hashes = dict(compiler=self.blood_sha, git=self.git_sha)
        self.assertEqual(validate_workspace_result(out, repo, rev, "app", self.provider, ix.read_bytes(),
                         hashes, self.git, git_env(d))[0]["bindings"],r["bindings"])
        rp, sp = out/"receipt.json", out/"native-slots.json"
        rb, sb = rp.read_bytes(), sp.read_bytes()
        changed = json.loads(rb)
        changed["native_slots"][identity]["url"] = "https://example.invalid/not-committed.tar.gz"
        rp.write_bytes(j(changed))
        sp.write_bytes(j(changed["native_slots"]))
        with self.assertRaisesRegex(TargetError,"native archive bytes differ"):
            validate_workspace_result(out,repo,rev,"app",self.provider,ix.read_bytes(),hashes,self.git,git_env(d))
        rp.write_bytes(rb)
        sp.write_bytes(sb)

    def test_native_archive_inputs_missing(self):
        d, repo, rev, ix, _, _ = self.tar_fixture()
        ix.write_bytes(j({"version": 1, "archives": []}))
        self.execute(repo, rev, ix, d / "out", reason="do not cover exactly")

    def test_original_check_failure_retains_raw(self):
        d, repo, rev, ix = self.fixture({"app/lib.blood": b"namespace app;\npub fn main()->u8 { no_such_name() }\n"})
        self.execute(repo, rev, ix, d / "out", reason="official full workspace check incomplete")
        raw = json.loads((d / "out/workspace-check.json").read_bytes())
        self.assertFalse(raw["ok"])
        self.assertIn("no_such_name", str(raw["diagnostics"]))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("exe", "git", "blood", "provider", "work"):
        p.add_argument("--" + name, type=Path, required=True)
    p.add_argument("--case", action="append", help="optional exact WorkspaceTests method")
    p.add_argument("--actual-archive-index",type=Path,help="optional explicit already obtained official archive index")
    args = p.parse_args()
    args.work.mkdir(parents=True, exist_ok=False)
    for name in ("exe", "git", "blood", "provider", "work"):
        setattr(WorkspaceTests, name, getattr(args, name).resolve())
    WorkspaceTests.actual_archive_index = args.actual_archive_index.resolve() if args.actual_archive_index else None
    WorkspaceTests.git_sha = sha(WorkspaceTests.git.read_bytes())
    WorkspaceTests.blood_sha = sha(WorkspaceTests.blood.read_bytes())
    suite = unittest.TestSuite(WorkspaceTests(name) for name in args.case) if args.case else unittest.defaultTestLoader.loadTestsFromTestCase(WorkspaceTests)
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    raise SystemExit(0 if result.wasSuccessful() else 1)


if __name__ == "__main__":
    main()
