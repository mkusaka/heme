"""Compiler-bound constructor closure; no guessing from the method name."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from target_closure import Closure, Target

TARGET = Target.parse(dict(name="demo", revision="a" * 40, package="src",
                           namespace="demo", roots=["main.blood"]))
FILE = "src/main.blood"
SOURCE = 'namespace demo\nfn f() { let x = "é"; '
MORE = b"namespace demo\nstruct Table {}\nfn Table.fresh() -> Table { Table {} }\n"


def build(expr="Table.fresh()", owner="demo.Table", member="fresh", offset=0, defs=MORE):
    data = (SOURCE + expr + " }\n").encode()
    c = Closure(TARGET, {FILE: data, "src/lib.blood": defs})
    column = len(SOURCE.split("\n")[1].encode()) + 1 + offset
    diag = (f"[check] rejected trait_impl: no trait impl providing `{member}` for `{owner}` "
            f"(demo.f) at {FILE}:2:{column} (expr 4)")
    return c, diag


class AssociatedRoots(unittest.TestCase):
    def test_direct_source_and_compiler_must_agree(self):
        for callee in ("Table.fresh", "demo.Table.fresh"):
            c, d = build(callee + "()")
            self.assertTrue(c.include_requested([d]))
            self.assertEqual([(s.kind, s.name) for s in c.selected], [("fn", "Table.fresh")])
            row = c.history[-1]["added"][0]
            self.assertEqual(row["symbol"], "demo.Table.fresh")
            self.assertEqual(row["uses"][0]["associated_call"], callee)
            self.assertFalse(c.include_requested([d]))

    def test_no_trait_guess_or_owner_fallback(self):
        for options in ({"expr": "value.fresh()"}, {"expr": "Table.fresh"},
                        {"expr": '"Table.fresh()"'}, {"owner": "other.Table"},
                        {"member": "stale"}, {"offset": -1}, {"offset": 1},
                        {"defs": b"namespace demo\nstruct Table {}"},
                        {"defs": MORE + b"fn Table.fresh() -> Table { Table {} }"}):
            with self.subTest(options=options):
                c, d = build(**options)
                self.assertFalse(c.include_requested([d]))
                self.assertFalse(c.selected)

    def test_wrong_diagnostic_shape_is_not_a_hint(self):
        c, d = build()
        self.assertFalse(c.include_requested([d + " trailing", d.replace(FILE, "bad.blood"),
                                             d.replace("trait_impl", "unknown")]))
        self.assertEqual(len(c.history[-1]["other"]), 3)


if __name__ == "__main__":
    unittest.main()
