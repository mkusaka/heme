"""Offline exact fixture/mutation tests; these are not native execution tests."""
import json
import unittest
from pathlib import Path
import generate_v5_controls as g


class V5LegacyControls(unittest.TestCase):
    def test_all_exact_historical_mutation_bytes(self):
        raw, syntax, original, history = g.verify_controls()
        self.assertEqual(len(history["historical_corrected_v5_r2_controls"]), 16)
        self.assertEqual(g.digest(raw), g.ORIGINAL_FACTS)
        self.assertEqual(g.digest(syntax), g.ORIGINAL_SURFACE)
        self.assertEqual(g.digest(g.mutate(original, "wrong_access_complete")),
                         history["historical_original_v5_bad_control"]["mutated_facts_sha256"])

    def test_single_false_complete_is_exact_and_nonmutating(self):
        raw, _, facts = g.original_inputs()
        changed = json.loads(g.mutate(facts, "wrong_access_complete"))
        original = json.loads(raw)
        owner = next(x for x in changed["access_body_kinds"] if x["caller"] == g.OWNER)
        self.assertIs(owner["facts_complete"], False)
        owner["facts_complete"] = True
        self.assertEqual(changed, original)
        self.assertEqual(facts, original)

    def test_source_recipe_pins(self):
        pins = g.load(g.PINS)
        old, new = pins["historical_v5_source_postimages"], pins["historical_v5_r2_source_postimages"]
        self.assertEqual(len(old), 7)
        self.assertEqual(set(old), set(new))
        self.assertEqual({k for k in old if old[k] != new[k]}, {"semantics.blood"})
        self.assertEqual(g.file_sha(g.HERE / "historical-v5-from-common-preimage.patch"),
                         pins["historical_v5_cumulative_patch_sha256"])
        self.assertEqual(g.file_sha(g.HERE / "historical-v5-from-v5-r2.patch"),
                         pins["historical_v5_from_v5_r2_patch_sha256"])


if __name__ == "__main__":
    unittest.main()
