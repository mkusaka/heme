"""Package-qualified declaration selectors and diagnostics."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from target_closure import Closure, Target, TargetError


FILES = {
    "src/root.blood": b"namespace ui\nfn f() {}",
    "src/theme.blood": b"namespace ui\nstruct Ink {}\nfn Ink.row() {}",
    "src/slab.blood": b"namespace ui.slab\nstruct Ink {}\nfn Ink.row() {}",
    "src/external.blood": b"namespace ui2\nstruct Ink {}",
    "src/full.blood": b"pub struct ui.demo.Ink {}",
}


def select(*roots):
    return Closure(Target.parse(dict(name="demo", revision="a" * 40, package="src",
                                     namespace="ui", roots=list(roots))), FILES)


class QualifiedRootTests(unittest.TestCase):
    def test_qualified_roots_and_relative_methods(self):
        c = select("theme.blood::ui.Ink", "slab.blood::ui.slab.Ink",
                   "full.blood::ui.demo.Ink", "theme.blood::Ink.row")
        self.assertEqual(len(c.entries), 4)
        self.assertIn(b"namespace ui.slab", c.sources()["src/slab.blood"])
        self.assertNotIn(b"Ink.row", c.sources()["src/slab.blood"])

    def test_do_not_guess_a_namespace_or_cross_a_package_boundary(self):
        for root in ("slab.blood::Ink", "slab.blood::slab.Ink", "slab.blood::ui.Ink",
                     "external.blood::ui2.Ink", "external.blood::Ink", "full.blood::Ink"):
            with self.subTest(root=root), self.assertRaises(TargetError):
                select(root)

    def test_canonical_alias_must_not_double_count_a_root(self):
        with self.assertRaises(TargetError):
            select("theme.blood::Ink", "theme.blood::ui.Ink")

    def test_canonical_lookups_and_diagnostics(self):
        c = select("root.blood")
        for q, file in (("Ink", "theme"), ("ui.Ink", "theme"), ("ui.slab.Ink", "slab"),
                        ("ui.slab.Ink.row", "slab"), ("ui.demo.Ink", "full")):
            self.assertEqual([d.path for d in c.candidates(q)[0]], ["src/" + file + ".blood"])
        self.assertFalse(c.candidates("ui2.Ink")[0])
        self.assertTrue(c.include_requested([
            "[load] rejected unbound_name: ui.slab.Ink (src/root.blood) at src/root.blood:2:10"]))
        self.assertEqual({d.namespace for d in c.selected}, {"ui.slab"})


if __name__ == "__main__":
    unittest.main()
