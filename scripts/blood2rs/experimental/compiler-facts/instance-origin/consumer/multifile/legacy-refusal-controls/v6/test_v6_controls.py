"""Offline exact historical mutation reconstruction; never runs the native emitter."""
import copy
import json
import os
import tempfile
import unittest
from pathlib import Path

import generate_v6_controls as v6


class HistoricalLocalLoanControls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.observed = v6.observation()
        cls.fixture_dir = Path(os.environ.get("BLOOD2RS_LEGACY_FIXTURE_DIR", v6.DEFAULT_FIXTURES))
        cls.original, cls.surface, cls.base = v6.base_fixture(cls.fixture_dir, cls.observed)

    def test_all_ten_full_historical_mutation_bytes(self):
        self.assertEqual([c["name"] for c in self.observed["mutations"]], list(v6.CASES))
        for case in self.observed["mutations"]:
            with self.subTest(case=case["name"]):
                actual = v6.verified_mutation(self.base, case)
                self.assertEqual(v6.sha(actual), case["mutated_facts_sha256"])
                self.assertEqual(len(actual), case["mutated_facts_bytes"])
        self.assertEqual(json.loads(self.original), self.base)
        self.assertEqual(v6.sha(self.original), self.observed["base_facts_sha256"])

    def test_real_historical_positive_control_not_a_missing_dependency(self):
        positive = self.observed["original_actual_audit"]
        self.assertEqual(positive["actual_exit_code"], 1)
        self.assertEqual(positive["expected_audit"]["source_files"], 15)
        self.assertEqual(positive["expected_audit"]["requested_roots"], [v6.ROOT])
        self.assertTrue(all(x["start"] > 14345 for x in positive["expected_audit"]["diagnostics"]))
        for case in self.observed["mutations"]:
            self.assertEqual(case["actual_exit_code"], 1)
            self.assertIsNone(case["actual_guard"])
            self.assertIsNone(case["actual_exit_signal"])
            (diag,) = case["expected_audit"]["diagnostics"]
            self.assertEqual((diag["file"], diag["item"], diag["start"], diag["end"]),
                             (v6.SOURCE, v6.ROOT, 14338, 14345))
            self.assertNotIn(v6.ROOT, case["expected_audit"]["emitted"])

    def test_wrong_original_authority_and_wrong_mutation_pin_refuse(self):
        wrong = copy.deepcopy(self.base)
        row = next(r for r in wrong["access_body_kinds"] if r["caller"] == v6.ROOT)
        row["facts_complete"] = False
        with self.assertRaises(v6.Refusal):
            v6.mutation(wrong, "wrong-access-identity")
        unexpected = dict(self.observed["mutations"][0], mutated_facts_sha256="0" * 64)
        with self.assertRaises(v6.Refusal):
            v6.verified_mutation(self.base, unexpected)
        with self.assertRaises(v6.Refusal):
            v6.mutation(self.base, "not-a-real-historical-case")

    def test_empty_context_refuses_before_replay(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            p = root / "manifest.json"
            p.write_bytes(v6.serialized({**self.observed["exact_manifest_header"],
                                         "workspace_root": str(root), "files": []}))
            with self.assertRaisesRegex(v6.Refusal, "fifteen-file"):
                v6.validate_context(p, self.observed, self.original, self.surface)
            p.write_text('{"version":1,"version":1}')
            with self.assertRaisesRegex(v6.Refusal, "duplicate manifest JSON key"):
                v6.validate_context(p, self.observed, self.original, self.surface)
            # A selected context or an empty workspace must not be native-admitted.
            with self.assertRaises((ValueError, OSError)):
                v6.verify_full_replay_workspace({"workspace_root": str(root)}, self.observed)

    def test_actual_cli_prepare_data_entry_point(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "prepared"
            self.assertEqual(v6.main(["prepare", "--fixture-dir", str(self.fixture_dir),
                                      "--out", str(out)]), 0)
            self.assertEqual({p.name for p in out.iterdir()}, set(v6.CASES))
            for case in self.observed["mutations"]:
                p = out / case["name"] / "mutated-facts.json"
                self.assertEqual(v6.sha_file(p), case["mutated_facts_sha256"])
                self.assertFalse((p.parent / "manifest.json").exists())


if __name__ == "__main__":
    unittest.main()
