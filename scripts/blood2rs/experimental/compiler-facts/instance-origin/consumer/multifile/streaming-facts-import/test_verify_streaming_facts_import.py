"""Source-only regression controls; these tests do not launch Blood or Rust."""
import copy
import json
from pathlib import Path
import tempfile
import unittest

import verify_streaming_facts_import as v


class ControlsTest(unittest.TestCase):
    def setUp(self):
        self.value = {
            "version": 1, "schema": 2, "source_file": "src/a.blood",
            "source_sha256": "1" * 64, "compiler_sha": v.COMPILER,
            "expressions": [{"caller": "α", "start": 1, "args": [],
                             "literal_text": '😀"quoted"'}],
            "calls": [{"caller": "α", "args": []}],
            "metadata": {"a": "α", "z": [False, None]},
        }
        # Exercise leading/trailing whitespace, non-ASCII byte offsets,
        # and noncanonical spacing/order without rewriting original bytes.
        self.raw = (" \n" + json.dumps(self.value, ensure_ascii=False, indent=2) + "\n").encode()

    def test_controls_and_inverse(self):
        cases, omissions, header = v.build_controls(self.raw)
        self.assertEqual(len(cases), 15)
        self.assertEqual(omissions, [])
        self.assertEqual(header["source_file"], self.value["source_file"])
        for case in cases:
            with self.subTest(case=case["name"]):
                changed, inverse = v.mutate(self.raw, case["edit"])
                self.assertNotEqual(changed, self.raw)
                if "offset" in case["edit"]:
                    self.assertTrue(inverse)
                    offset = case["edit"]["offset"]
                    size = len(bytes.fromhex(case["edit"]["insert_hex"]))
                    self.assertEqual(changed[:offset] + changed[offset + size:], self.raw)
                else:
                    self.assertFalse(inverse)
                if case["expected"] == "unchanged":
                    self.assertEqual(json.loads(changed), self.value)
                elif case["expected"] == "json":
                    with self.assertRaises(ValueError):
                        json.loads(changed)
                elif case["expected"] == "identity":
                    self.assertNotEqual(json.loads(changed), self.value)
        self.assertEqual(json.loads(self.raw), self.value)

    def test_escaped_last_member_and_nested_byte_offsets(self):
        cases, _, _ = v.build_controls(self.raw)
        cases = {c["name"]: c for c in cases}
        for name, key in (("escaped-final-expressions-wrong-kind", "expressions"),
                          ("escaped-final-calls-wrong-kind", "calls")):
            changed, _ = v.mutate(self.raw, cases[name]["edit"])
            self.assertIs(json.loads(changed)[key], False)
        changed, _ = v.mutate(self.raw, cases["nested-row-final-args-wrongkind"]["edit"])
        self.assertIs(json.loads(changed)["expressions"][0]["args"], False)
        changed, _ = v.mutate(self.raw, cases["nested-row-shadow-args-wrongkind"]["edit"])
        self.assertEqual(json.loads(changed), self.value)

    def test_no_args_reports_specific_omissions(self):
        value = copy.deepcopy(self.value)
        del value["expressions"][0]["args"]
        cases, omissions, _ = v.build_controls(json.dumps(value).encode())
        self.assertEqual(len(cases), 13)
        self.assertEqual(len(omissions), 2)
        self.assertTrue(all("no original expression row" in q["reason"] for q in omissions))

    def test_refuse_ambiguous_or_malformed_original(self):
        bad = [
            b'{"expressions":[],"expressions":[],"calls":[]}',
            b'{"expressions":[{"args":[],"args":null}],"calls":[]}',
            b'{"expressions":[],"calls":[]} {}',
            b'{"expressions":false,"calls":[]}',
            b'{"expressions":[],"calls":[NaN]}',
        ]
        for raw in bad:
            with self.subTest(raw=raw):
                with self.assertRaises(ValueError):
                    v.build_controls(raw)

    def test_invalid_mutation_offset(self):
        for offset in (-1, len(self.raw) + 1):
            with self.assertRaises(ValueError):
                v.mutate(self.raw, {"offset": offset, "insert_hex": "7b"})

    def test_expectation_parity_refuses_nonordinary(self):
        good = {"exit_code": 1, "actual_status": "audit", "output_sha256": "a",
                "stdout_sha256": "b", "stderr_sha256": "c"}
        self.assertEqual(v.compare_pair(good, good), good)
        for field, value in (("exit_code", 101), ("actual_status", "nonordinary"),
                             ("stdout_sha256", "different"), ("output_sha256", None)):
            bad = dict(good, **{field: value})
            with self.assertRaises(ValueError):
                v.compare_pair(good, bad)


class WorkspaceTest(unittest.TestCase):
    def test_safe_relative(self):
        self.assertTrue(v.safe_relative("src/foo.blood"))
        for path in ("", "/abs", "src//x", "../x", "x/.", "x/..", 'x/"', "x/é", "a\\b"):
            self.assertFalse(v.safe_relative(path), path)

    def test_workspace_digest_skip_and_symlink(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td).resolve()
            (root / "src").mkdir()
            (root / "src/a.blood").write_bytes(b"namespace test")
            (root / "package.lock").write_bytes(b"lock")
            (root / "irrelevant.txt").write_bytes(b"not hashed")
            for name in v.SKIP:
                (root / name).mkdir()
                (root / name / "ignored.blood").write_bytes(b"ignored")
            rows = v.workspace_manifest(root)
            self.assertEqual(rows, {"src/a.blood": v.digest_bytes(b"namespace test"),
                                    "package.lock": v.digest_bytes(b"lock")})
            canonical = json.dumps(rows, sort_keys=True, separators=(",", ":")).encode()
            self.assertEqual(v.workspace_digest(rows), v.digest_bytes(canonical))
            (root / "bad").symlink_to(root / "src", target_is_directory=True)
            with self.assertRaises(ValueError):
                v.workspace_manifest(root)

    def test_manifest_exact_single_descriptor_replacement(self):
        with tempfile.TemporaryDirectory() as td:
            base = Path(td).resolve()
            root = base / "source"
            reports = base / "reports"
            root.mkdir()
            reports.mkdir()
            descs = []
            for name in ("a", "b"):
                src = root / (name + ".blood")
                fact = reports / (name + "-facts.json")
                syn = reports / (name + "-syntax.json")
                src.write_text("namespace " + name)
                fact.write_text("{}")
                syn.write_text("{}")
                descs.append({"relative": src.name, "source": str(src), "facts": str(fact),
                              "syntax": str(syn), "facts_sha256": v.digest_file(fact),
                              "syntax_sha256": v.digest_file(syn)})
            manifest = {"version": 1, "workspace_root": str(root), "workspace_sha256": v.workspace_digest(v.workspace_manifest(root)),
                        "exporter_sha256": "a" * 64, "semantic_exporter_sha256": "a" * 64,
                        "syntax_exporter_sha256": "b" * 64, "files": descs}
            mp = base / "manifest.json"
            v.write_json(mp, manifest)
            h = v.digest_file(mp)
            with self.assertRaises(ValueError):
                v.Inputs(mp, h, None)
            inputs = v.Inputs(mp, h, "b.blood")
            changed = inputs.synthetic_manifest(base / "synthetic.json", "c" * 64)
            self.assertEqual(changed["files"][0], descs[0])
            expected = copy.deepcopy(manifest)
            expected["files"][1]["facts"] = str(base / "synthetic.json")
            expected["files"][1]["facts_sha256"] = "c" * 64
            self.assertEqual(changed, expected)
            self.assertEqual(v.load_original(mp), manifest)
            inputs.verify()
            (root / "a.blood").write_text("changed")
            with self.assertRaises(ValueError):
                inputs.verify()
            with self.assertRaises(ValueError):
                v.Inputs(mp, "0" * 64, "b.blood")


if __name__ == "__main__":
    unittest.main()
