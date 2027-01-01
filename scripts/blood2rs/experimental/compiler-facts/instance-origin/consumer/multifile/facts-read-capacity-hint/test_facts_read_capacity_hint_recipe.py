"""Offline facts read-capacity source recipe checks, not Blood execution."""
from pathlib import Path
import hashlib
import json
import re
import unittest

HERE = Path(__file__).resolve().parent


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


class ReadCapacityHintRecipeTests(unittest.TestCase):
    def test_exact_source_chain(self):
        m = json.loads((HERE / "source-manifest.json").read_bytes())
        prev = HERE.parent / "semantic-index-capacity/source-manifest.json"
        self.assertEqual(sha(prev), m["prior_capacity_source_manifest_sha256"])
        self.assertEqual(json.loads(prev.read_bytes())["postimage_sha256"],
                         m["preimage_sha256"])
        self.assertEqual(set(m["preimage_sha256"]), set(m["postimage_sha256"]))
        self.assertEqual(len(m["preimage_sha256"]), 7)
        self.assertEqual({k for k, h in m["preimage_sha256"].items()
                          if h != m["postimage_sha256"][k]}, {"main.blood"})
        p = HERE / "facts-read-capacity-hint.patch"
        self.assertEqual(sha(p), m["patch_sha256"])
        self.assertEqual(re.findall(r"^--- a/(.+)$", p.read_text(), re.M),
                         ["main.blood"])
        self.assertEqual(re.findall(r"^\+\+\+ b/(.+)$", p.read_text(), re.M),
                         ["main.blood"])

    def test_bounded_hint_reference_model(self):
        # Pure hint model only. Read/EOF/UTF8 parity needs actual executable.
        def hint(kind, size):
            lo, hi = 256 * 1024**2, 512 * 1024**2
            return size + 1 if kind == "regular" and lo < size <= hi else None
        lo, hi = 256 * 1024**2, 512 * 1024**2
        self.assertEqual([hint("regular", x)
                          for x in (lo-1, lo, lo+1, hi, hi+1)],
                         [None, None, lo+2, hi+1, None])
        self.assertIsNone(hint("symlink", lo+1))
        self.assertIsNone(hint("missing", lo+1))

    def test_package_checksums(self):
        pins = json.loads((HERE / "SHA256SUMS.json").read_bytes())
        self.assertEqual(set(pins), {p.name for p in HERE.iterdir()
                                   if p.is_file() and p.name != "SHA256SUMS.json"})
        for n, h in pins.items():
            q = HERE / n
            self.assertFalse(q.is_symlink())
            self.assertTrue(q.resolve().is_relative_to(HERE))
            self.assertEqual(sha(q), h)

    def test_actual_claim_boundary(self):
        m = json.loads((HERE / "source-manifest.json").read_bytes())
        j = json.loads((HERE / "actual-metrics.json").read_bytes())
        self.assertEqual(j["actual_candidate_source_postimages"], m["postimage_sha256"])
        self.assertTrue(j["actual_native_build"])
        self.assertFalse(j["host_or_app_executed"])
        self.assertFalse(j["whole_application_conversion_claim"])
        self.assertTrue(j["actual_large_hash_mismatch_control_passed"])
        self.assertTrue(j["actual_small_regression_all_pass"])
        self.assertTrue(j["actual_large_completed_reports_equal_v1"])
        g = j["actual_giant_full_audit_independent"]
        self.assertEqual(g["actual_as_mib_both"], 1536)
        self.assertEqual((g["actual_selected_original_total"],
                          g["actual_audit_positive_total"],
                          g["actual_distinct_own_refused_total"]), (271, 16, 255))
        self.assertTrue(g["actual_both_reference_arena_traps_and_candidate_complete_ordinary_reports"])
        self.assertTrue(j["no_failed_reference_speed_or_RSS_ratio"])
        self.assertEqual(j["actual_known_struct_independent"]["actual_distinct_generated_and_compiled_original_structs"], 2)
        self.assertFalse(j["actual_known_struct_independent"]["actual_new_unique_coverage_credit"])
        r = j["actual_small_and_large_regression_neutral"]
        self.assertEqual((r["synthetic_mutations_passed"], r["actual_audit_invocations"],
                          r["actual_generation_invocations"], r["actual_large_hash_refusal_native_invocations"]), (15, 32, 10, 2))
        self.assertTrue(r["actual_large_hash_refusal_baseline_candidate_both_exact_rc2"])
        self.assertEqual(r["native_guard_or_signal_invocations"], 0)


if __name__ == "__main__":
    unittest.main()
