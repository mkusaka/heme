"""Offline capacity-recipe and model controls; not Blood CLI parity."""
from pathlib import Path
import hashlib
import json
import re
import unittest

HERE = Path(__file__).resolve().parent


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


class SemanticIndexCapacityRecipeTests(unittest.TestCase):
    def test_exact_source_chain(self):
        m = json.loads((HERE / "source-manifest.json").read_bytes())
        prev = HERE.parent / "streaming-facts-import" / "source-manifest.json"
        self.assertEqual(sha(prev), m["prior_streaming_source_manifest_sha256"])
        self.assertEqual(json.loads(prev.read_bytes())["postimage_sha256"],
                         m["preimage_sha256"])
        self.assertEqual(set(m["preimage_sha256"]), set(m["postimage_sha256"]))
        self.assertEqual(len(m["preimage_sha256"]), 7)
        self.assertEqual({k for k, v in m["preimage_sha256"].items()
                          if v != m["postimage_sha256"][k]}, {"semantics.blood"})
        p = HERE / "semantic-index-capacity.patch"
        self.assertEqual(sha(p), m["patch_sha256"])
        self.assertEqual(re.findall(r"^--- a/(.+)$", p.read_text(), re.M),
                         ["semantics.blood"])
        self.assertEqual(re.findall(r"^\+\+\+ b/(.+)$", p.read_text(), re.M),
                         ["semantics.blood"])

    def test_portable_package_checksums(self):
        pins = json.loads((HERE / "SHA256SUMS.json").read_bytes())
        members = {p.name for p in HERE.iterdir() if p.is_file()
                   and p.name != "SHA256SUMS.json"}
        self.assertEqual(set(pins), members)
        for n, digest in pins.items():
            q = HERE / n
            self.assertFalse(q.is_symlink())
            self.assertTrue(q.resolve().is_relative_to(HERE))
            self.assertEqual(sha(q), digest, n)

    def test_order_and_count_reference_model(self):
        # Capacity is not an acceptance limit. This simple reference model
        # stresses exact duplicate/order/count identities, not Blood ABI.
        rows = [(7, "first"), (1, "other"), (7, "same"),
                (7, "same"), (7, "beyond three"), (1, None)]
        old = {}
        new = {}
        for key, row in rows:
            old.setdefault(key, []).append(row)
            if key in new:
                new[key].append(row)
            else:
                new[key] = [row]
        self.assertEqual(list(old.items()), list(new.items()))
        self.assertEqual(len(new[7]), 4)
        args = (None, {}, [], [None], ["v", None, "v", "beyond"])
        def model(value):
            return (len(value), tuple(value)) if isinstance(value, list) else (None, ())
        self.assertEqual([model(x) for x in args],
                         [(None, ()), (None, ()), (0, ()), (1, (None,)),
                          (4, ("v", None, "v", "beyond"))])

    def test_actual_scope_separation(self):
        m = json.loads((HERE / "source-manifest.json").read_bytes())
        j = json.loads((HERE / "actual-metrics.json").read_bytes())
        self.assertEqual(j["candidate_source_postimages"], m["postimage_sha256"])
        self.assertTrue(j["actual_native_build"])
        self.assertFalse(j["host_or_app_executed"])
        self.assertFalse(j["whole_application_conversion_claim"])
        self.assertTrue(j["actual_entry50_audit_and_rust_bytes_equal"])
        self.assertTrue(j["actual_regression_all_pass"])
        self.assertEqual(j["actual_regression_control_count"], 15)
        self.assertTrue(j["actual_giant_two_reports_equal_v1"])
        self.assertTrue(j["actual_giant_1536_both_still_resource_trapped"])
        self.assertTrue(j["actual_ci_both_success"])
        self.assertEqual(len(j["actual_giant_samecap_2048_comparisons"]), 2)
        self.assertTrue(all(x["all_raw_and_structural_equal_prior_actual_v1"]
                            for x in j["actual_giant_samecap_2048_comparisons"]))
        self.assertGreater(min(x["sampled_peak_reduction_fraction"]
                               for x in j["actual_giant_samecap_2048_comparisons"]), 0)


if __name__ == "__main__":
    unittest.main()
