"""Selecting original tests must not widen the scope to other cases."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from target import inspect_sources, progress
from target_closure import Closure, Target, TargetError, digest


F = "src/mixed_tests.blood"
TITLE = "🌱: 2 + 2, exact!"
MIXED = (
    "namespace demo\r\n"
    "priv fn helper() -> u64 { 42 }\r\n"
    'test "not selected" { assert false }\r\n'
    f'test "{TITLE}" {{ assert helper() == 42 }}\r\n'
    'test "helper" { assert false }\r\n'
).encode()


def select(*names, source=MIXED, roots=()):
    return Closure(Target.parse(dict(name="cases", revision="a" * 40, package="src",
                                     namespace="demo", roots=[*roots, *(
                                         "mixed_tests.blood::test:" + n for n in names)])), {F: source})


class MixedTests(unittest.TestCase):
    def test_selected_case_uses_dependency_but_not_other_tests(self):
        c = select(TITLE)
        data = c.sources()[F]
        self.assertNotIn(b"assert false", data)
        self.assertNotIn(b"priv fn helper", data)
        self.assertEqual(len(data), len(MIXED))
        self.assertEqual(data.index(TITLE.encode()), MIXED.index(TITLE.encode()))
        self.assertTrue(c.include_requested([f"[load] rejected unbound_name: helper ({F}) at {F}:4:29"]))
        self.assertIn(b"priv fn helper", c.sources()[F])
        c.verify_test_selection()
        result = {}
        progress(result, c)
        detail = result["test_selection"][F]
        self.assertEqual(detail["original_sha256"], digest(MIXED))
        self.assertFalse(detail["whole_file"])
        self.assertEqual([s["name"] for s in detail["unselected"]], ["not selected", "helper"])
        self.assertEqual([s["name"] for s in detail["selected"]], [TITLE])
        for s in detail["unselected"]:
            self.assertIn(s["name"].encode(), MIXED[s["start"]:s["end"]])
            self.assertFalse(c.sources()[F][s["start"]:s["end"]].strip())
        self.assertEqual(result["root_declarations"], 1)
        self.assertEqual(result["added_declarations"], 1)
        _, tests = inspect_sources(c)
        self.assertEqual([t["blood"] for t in tests], ["demo." + TITLE])
        self.assertEqual(tests[0]["start"], detail["selected"][0]["start"])

    def test_names_never_match_globs_normalized_titles_or_ordinary_declarations(self):
        for name in ("", " ", "🌱*", TITLE.upper(), TITLE + " ", "helper\n", "f"):
            with self.subTest(name=name), self.assertRaises(TargetError):
                select(name, source=MIXED + b"fn f() {}\n")
        with self.assertRaises(TargetError):
            select("helper", source=MIXED + b'test "helper" { assert true }\n')
        with self.assertRaises(TargetError):
            select(TITLE, roots=("mixed_tests.blood",))
        with self.assertRaises(TargetError):
            select(TITLE, TITLE)

    def test_multiple_cases_and_ordinary_roots(self):
        c = select("helper", TITLE, roots=("mixed_tests.blood::helper",))
        c.verify_test_selection()
        self.assertEqual(len(c.entries), 3)
        self.assertEqual([d["name"] for d in c.test_selection()[F]["unselected"]], ["not selected"])
        self.assertEqual(len(c.lookup("helper")[0]), 1)
        self.assertEqual(c.lookup("helper")[0][0].kind, "fn")

    def test_only_tests_no_other_items(self):
        c = select("alone", source=b'namespace demo\ntest "alone" { assert true }\n')
        c.verify_test_selection()
        self.assertIn(b"namespace demo", c.sources()[F])

    def test_tampering_changes_name_or_scope(self):
        c = select(TITLE)
        for data in (MIXED, c.sources()[F].replace(b"exact", b"other"), b" " + c.sources()[F]):
            with patch.object(c, "sources", return_value={F: data}), self.assertRaises(TargetError):
                c.verify_test_selection()


if __name__ == "__main__":
    unittest.main()
