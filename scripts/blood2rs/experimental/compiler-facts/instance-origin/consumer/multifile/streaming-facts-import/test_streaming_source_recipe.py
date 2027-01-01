"""Offline integrity checks for the opt-in native consumer source recipe.

These are source checks, not execution of the Blood compiler, the translator,
or generated Rust. The public regression driver performs the separate real
CLI comparisons when given authenticated inputs and built consumers.
"""
from pathlib import Path
import hashlib
import json
import re
import unittest

HERE = Path(__file__).resolve().parent


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


class StreamingSourceRecipeTests(unittest.TestCase):
    def test_exact_previous_source_and_patch_paths(self):
        manifest = json.loads((HERE / "source-manifest.json").read_bytes())
        previous = HERE.parent / "transient-fallible-view" / "source-manifest.json"
        self.assertEqual(manifest["schema"], 1)
        self.assertEqual(sha(previous), manifest["prior_v7_r5b_source_manifest_sha256"])
        self.assertEqual(json.loads(previous.read_bytes())["postimage_sha256"],
                         manifest["preimage_sha256"])
        self.assertEqual(set(manifest["preimage_sha256"]),
                         set(manifest["postimage_sha256"]))
        self.assertEqual(len(manifest["preimage_sha256"]), 7)
        changed = {name for name, digest in manifest["preimage_sha256"].items()
                   if manifest["postimage_sha256"][name] != digest}
        self.assertEqual(changed, set(manifest["changed_files"]))
        patch = HERE / "streaming-facts-import.patch"
        self.assertEqual(sha(patch), manifest["patch_sha256"])
        text = patch.read_text()
        old = re.findall(r"^--- a/([^\n]+)$", text, re.M)
        new = re.findall(r"^\+\+\+ b/([^\n]+)$", text, re.M)
        self.assertEqual(old, new)
        self.assertEqual(len(old), len(changed))
        self.assertEqual(set(old), changed)
        self.assertTrue(all("/" not in name and name.endswith(".blood")
                            for name in old))

    def test_portable_package_checksums(self):
        pins = json.loads((HERE / "SHA256SUMS.json").read_bytes())
        allowed = {p.relative_to(HERE).as_posix() for p in HERE.rglob("*")
                   if p.is_file() and "__pycache__" not in p.parts
                   and p.name != "SHA256SUMS.json"}
        self.assertEqual(set(pins), allowed)
        for name, digest in pins.items():
            path = HERE / name
            self.assertTrue(path.resolve().is_relative_to(HERE))
            self.assertFalse(path.is_symlink())
            self.assertEqual(sha(path), digest, name)

    def test_actual_measurement_scope_is_not_full_app_claim(self):
        result = json.loads((HERE / "actual-metrics.json").read_bytes())
        manifest = json.loads((HERE / "source-manifest.json").read_bytes())
        self.assertEqual(result["candidate_source_postimages"],
                         manifest["postimage_sha256"])
        self.assertTrue(result["baseline_build_actual"])
        self.assertTrue(result["candidate_build_actual"])
        self.assertFalse(result["host_or_app_executed"])
        self.assertFalse(result["whole_application_conversion_claim"])
        self.assertEqual(result["entry50_repeated_pairs"], 3)
        self.assertTrue(result["entry50_all_audit_and_generated_bytes_exact"])
        self.assertEqual(result["entry50_as_mib"], 1536)
        self.assertEqual(result["giant_samecap_actual_audit_roots_2048"], 271)
        # Audit-emitted roots must never be counted as compiled automatically.
        self.assertLessEqual(result["giant_actual_compiled_original_ids_count"],
                             result["giant_audit_emitted_original_ids_count"])
        self.assertEqual(result["giant_actual_compiled_original_ids_count"], 2)
        self.assertEqual(result["giant_audit_emitted_original_ids_count"], 16)
        self.assertEqual(result["giant_distinct_diagnostic_original_ids_count"], 255)
        self.assertEqual(len({x["source_identity"]["source_id"]
                              for x in result["giant_compiled_roots"]}), 2)
        self.assertTrue(all(x["actual_phase_exit_codes"] ==
                            {"audit": 0, "emit": 0, "rust": 0}
                            for x in result["giant_compiled_roots"]))
        self.assertEqual(result["actual_regression_control_count"], 15)
        self.assertEqual(result["actual_regression_native_invocations"], 42)
        self.assertTrue(result["actual_regression_all_pass"])
        self.assertEqual(len(result["actual_regression_controls"]), 16)
        self.assertEqual(sum(x["actual_audit_exit"] == 2
                             for x in result["actual_regression_controls"]), 9)
        self.assertEqual(sum(x["actual_generated_exit"] == 0
                             for x in result["actual_regression_controls"]), 5)


if __name__ == "__main__":
    unittest.main()
