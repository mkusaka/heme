"""Pure graph test identity, profile and refusal behavior without running a host."""
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(HERE))

import graph_verify as v
import package_graph as g
from checked_facts import workspace_digest
from target_closure import TargetError, digest


class GraphVerificationTests(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.out = Path(work.name)
        self.a = SimpleNamespace(out=self.out, release=True, compiler="blood", cargo_target_dir=None)
        self.root = self.out / "pinned"
        self.paths = {}
        self.summary = dict(plan={}, packages={})
        self.native = []
        for name in ("dep", "host"):
            pkg = dict(path=f"lib/{name}", crate=f"gen_{name}")
            self.summary["plan"][name] = pkg
            source = f"lib/{name}/main_tests.blood"
            title = "two + two is four"
            self.paths[source] = f'namespace {name}\ntest "{title}" {{ assert 2 + 2 == 4 }}'.encode()
            path = self.root / source
            path.parent.mkdir(parents=True)
            path.write_bytes(self.paths[source])
            crate = self.out / "crates" / pkg["crate"]
            (crate / "src").mkdir(parents=True)
            (crate / "src/main_tests.rs").write_bytes(b"// generated")
            outputs = {"source-outputs.json": {source: "main_tests.rs"}, "Cargo.lock": {}, "Cargo.toml": {}}
            hashes = {}
            for k, file in zip(("outputs", "lock", "manifest"), outputs):
                (crate / file).write_text(json.dumps(outputs[file]))
                hashes[k + "_sha256"] = digest((crate / file).read_bytes())
            self.summary["packages"][name] = dict(hashes, status="checked-rust",
                                                   rust_sha256={"main_tests.rs": digest(b"// generated")})
            self.native.append(dict(path=source, name=name + "." + title, cases=1, refusal="",
                                    engine="release", cached=False,
                                    observation=dict(engine="release", stop="Complete", ran=1)))
        self.summary["staged_workspace_sha256"] = workspace_digest(self.root)
        self.commands = []

    def run_suite(self, *, fail_at=None):
        def execute(where, name, cmd, cwd, env):
            self.assertIn("--release", cmd)
            self.assertIn("--offline", cmd)
            if name == "blood-test":
                self.commands.append("blood")
                self.assertEqual(env["BLOOD_NO_VERDICT_CACHE"], "1")
                return json.dumps(dict(requested_engine="release", listing=False, release=True,
                                       cached=0, picked=2, executed=2, passed=2, skipped=0, failed=0,
                                       refused=0, omitted=0, exit_code=0, ok=True, choices=self.native))
            self.commands.append(cwd.name)
            self.assertIn("--locked", cmd)
            if fail_at == cwd.name:
                raise TargetError("failed")
            return ("test main_tests::two_two_is_four ... ok\n"
                    "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;\n")
        def fake_git(cmd, **kw):
            self.assertEqual(cmd[:3], ["git", "init", "-q"])
            Path(cmd[-1]).mkdir()
        with patch.object(v, "run", side_effect=execute), patch.object(v.subprocess, "run", side_effect=fake_git):
            v.verify_graph(self.a, self.paths, b"Workspace {}", {}, self.summary, g.save)

    def test_exact_identity_is_per_crate_and_source(self):
        self.run_suite()
        self.assertEqual(self.commands, ["blood", "gen_dep", "gen_host"])
        self.assertEqual(self.summary["verified_tests"], 2)
        self.assertEqual(self.summary["status"], "tested-rust-graph")

    def test_swapped_identity_refuses_before_cargo(self):
        self.native[0]["path"] = self.native[1]["path"]
        with self.assertRaises(TargetError):
            self.run_suite()
        self.assertEqual(self.commands, ["blood"])

    def test_dependency_failure_stops_rust_verification(self):
        with self.assertRaises(TargetError):
            self.run_suite(fail_at="gen_dep")
        self.assertEqual(self.commands, ["blood", "gen_dep"])
        self.assertNotIn("verified_tests", self.summary)

    def test_mutated_input_refuses_before_code_execution(self):
        (self.out / "crates/gen_dep/Cargo.lock").write_bytes(b"changed")
        with self.assertRaises(TargetError):
            self.run_suite()
        self.assertFalse(self.commands)

    def test_empty_or_missing_test_files(self):
        pkg = self.summary["plan"]["host"]
        with self.assertRaises(TargetError):
            v.expected_tests(pkg, self.paths, {})
        path = "lib/host/main_tests.blood"
        with self.assertRaises(TargetError):
            v.expected_tests(pkg, {path: b"namespace host\nfn f() {}"}, {path: "main_tests.rs"})


if __name__ == "__main__":
    unittest.main()
