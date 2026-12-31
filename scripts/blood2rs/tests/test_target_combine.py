import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from target_combine import combine, index_tests, verify_receipt
from target_closure import TargetError


def spec(name, *roots, **changes):
    data = dict(name=name, namespace="demo", package="src", revision="a" * 40,
                roots=list(roots))
    return json.dumps({**data, **changes}).encode()


class CombinedTargets(unittest.TestCase):
    def test_canonical_merged_roots(self):
        blobs = [spec("a", "alpha.blood", "common.blood"),
                 spec("b", "beta.blood", "common.blood")]
        result, members = combine(blobs)
        self.assertEqual((result, members), combine(reversed(blobs)))
        self.assertEqual(result["roots"], ["alpha.blood", "beta.blood", "common.blood"])
        shared = b'namespace demo\ntest "shared" { assert true }\n'
        files = {"src/" + p: shared for p in result["roots"]}
        cases = index_tests(result, members, files)
        self.assertEqual(len(cases), 3)
        self.assertEqual(cases[-1]["members"], ["a", "b"])

    def test_pins_and_namespace(self):
        a = spec("a", "x.blood")
        for b in [spec("b", "y.blood", revision="b" * 40), spec("b", "y.blood", package="lib"),
                  spec("b", "y.blood", namespace="other"), spec("b", "@package"), a]:
            with self.subTest(blob=b), self.assertRaises(TargetError):
                combine([a, b])
        with self.assertRaises(TargetError):
            combine([a])

    def test_broadening_named_selections_is_refused_before_execution(self):
        a = spec("a", "x.blood::test:selected")
        for b in [spec("b", "x.blood"), spec("b", "x.blood::test:host"),
                  spec("b", "x.blood::test:selected", "x.blood::test:host")]:
            with self.subTest(blob=b), self.assertRaises(TargetError):
                combine([a, b])
        with self.assertRaises(TargetError):
            combine([spec("a", "x.blood"), spec("b", "x.blood::fn")])

    def test_cli_refuses_wider_file_before_invoking_target(self):
        with TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "a.json").write_bytes(spec("a", "x.blood::test:selected"))
            (root / "b.json").write_bytes(spec("b", "x.blood"))
            cmd = [sys.executable, "-B", str(Path(__file__).resolve().parents[1] / "target_combine.py"),
                   "--target", "a.json", "--target", "b.json", "--out", "out", "--verify",
                   "--source", "unavailable", "--compiler", "unavailable", "--blood", "unavailable"]
            result = subprocess.run(cmd, cwd=root, capture_output=True, text=True)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("overlapping root", result.stderr)
            summary = json.loads((root / "out/combination.json").read_text())
            self.assertEqual(summary["status"], "incomplete")
            self.assertFalse((root / "out/run").exists())

    def test_only_named_tests_are_indexed_and_offsets_are_original(self):
        name = "tests.blood::test:selected"
        result, members = combine([spec("a", name), spec("b", name)])
        raw = ('namespace demo\n// α\ntest "host" { assert false }\n'
               'test "selected" { assert true }\n').encode()
        cases = index_tests(result, members, {"src/tests.blood": raw})
        self.assertEqual([c["blood"] for c in cases], ["demo.selected"])
        self.assertEqual(cases[0]["members"], ["a", "b"])
        self.assertEqual(cases[0]["start"], raw.index(b'test "selected"'))
        self.assertEqual(cases[0]["end"], len(raw.rstrip()))

    def test_ambiguous_name_or_absent_file(self):
        result, members = combine([spec("a", "x.blood"), spec("b", "x.blood")])
        for files in [{}, {"src/x.blood": b'namespace demo\ntest "a" {}\ntest "a" {}\n'}]:
            with self.assertRaises(TargetError):
                index_tests(result, members, files)

    def test_translated_union_must_match_originals(self):
        identity = dict(target="combined", revision="a" * 40, spec_sha256="b" * 64, package="src")
        case = dict(source="src/a.blood", start=1, end=4, blood="demo.a", original_sha256="c" * 64)
        summary = dict(**identity, tests=[case])
        args = SimpleNamespace(verify=False, stage_only=False)
        with TemporaryDirectory() as temp:
            root = Path(temp)
            report = dict(**identity, status="translated", checked=True, tests=[case],
                          files={case["source"]: dict(original_sha256=case["original_sha256"])})
            (root / "receipt.json").write_text(json.dumps(report))
            verify_receipt(root, summary, args)
            for change in [dict(tests=[]), dict(tests=[case, case]), dict(tests=[dict(case, start=2)]),
                           dict(tests=[dict(case, blood="demo.host")]), dict(checked=False),
                           dict(spec_sha256="x"), dict(status="incomplete")]:
                (root / "receipt.json").write_text(json.dumps({**report, **change}))
                with self.subTest(change=change), self.assertRaises(TargetError):
                    verify_receipt(root, summary, args)


if __name__ == "__main__":
    unittest.main()
