from pathlib import Path
import json
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from scope_report import summarize
from target_closure import TargetError


class ScopeReportTests(unittest.TestCase):
    def setUp(self):
        d = TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.parent = Path(d.name)
        self.n = 0

    def make(self, *, graph=False, mixed=False, release=False, mutate=None):
        self.n += 1
        root = self.parent / str(self.n)
        root.mkdir()
        case = dict(source="pkg/file.blood", start=10, end=20, blood="p.a", rust="file::a")
        engine = "release" if release else "native"
        counts = dict(picked=1, passed=1, executed=1, skipped=0, refused=0, failed=0)
        receipt = dict(revision="c" * 40, compiler_sha="d" * 40, compiler_sha256="e" * 64, checked=True,
                       verify_profile="release" if release else "dev", verified_test_identities=True,
                       test_count=1, verified_tests=1, native_counts=counts)
        src = case["source"]
        h = "a" * 64
        if graph:
            receipt.update(status="tested-rust-graph", graph_compiled=True,
                           plan={"p": dict(crate="pkg", path="pkg")},
                           original_file_sha256={src: h, "pkg/package.blood": "d" * 64},
                           packages={"p": dict(status="checked-rust", tests=[case],
                                               test_count=1, verified_tests=1)})
            rust = root / "crates/pkg"
            rust.mkdir(parents=True)
        else:
            receipt.update(status="tested", cargo_check=True, tests=[case],
                           selected_files=1, translated_files=1, source_outputs={src: "file.rs"},
                           roots=[src], files={src: dict(original_sha256=h, staged_sha256=h)})
            rust = root
        if mixed:
            a = dict(path=src, namespace="p", name="a", kind="test", start=10, end=20)
            b = dict(a, name="b", start=30, end=40)
            receipt["roots"] = [src + "::test:a"]
            receipt["files"][src]["staged_sha256"] = "b" * 64
            receipt["test_selection"] = {src: dict(whole_file=False, original_sha256=h,
                                                   selected=[a], unselected=[b])}
        if mutate:
            mutate(receipt)
        (root / "receipt.json").write_text(json.dumps(receipt))
        native = dict(counts, ok=True, listing=False, release=release, requested_engine=engine,
                      cached=0, omitted=0, exit_code=0, choices=[
                          dict(path=src, name="p.a", engine=engine, cases=1, cached=False, refusal="",
                               observation=dict(engine=engine, stop="Complete", ran=1))])
        (root / "blood-test.stdout").write_text(json.dumps(native))
        (rust / "cargo-test.stdout").write_text(
            "test file::a ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;\n")
        cargo = "release" if release else "test"
        (rust / "cargo-test.stderr").write_text(f"   Finished `{cargo}` profile [optimized]\n")
        return root

    def test_distinct_across_packages_profiles_and_partial_inputs(self):
        mixed = self.make(mixed=True)
        graph = self.make(graph=True, release=True)
        direct = self.make()
        self.assertEqual(summarize([mixed])["partial_only_files"], 1)
        result = summarize([mixed, graph, direct])
        self.assertEqual((result["distinct_original_tests"], result["paired_executions"]), (1, 3))
        self.assertEqual(result["profiles"]["dev"]["paired_executions"], 2)
        self.assertEqual(result["profiles"]["release"]["distinct_original_tests"], 1)
        self.assertEqual(result["explicitly_unselected_not_run_elsewhere"], 1)
        self.assertEqual(result["whole_files"], 1)
        self.assertEqual(result["partial_only_files"], 0)

    def test_duplicate_receipt_stale_source_or_mismatched_revision(self):
        direct = self.make()
        for other in [direct, self.make(mutate=lambda r: r.update(revision="a" * 40)),
                      self.make(mutate=lambda r: r.update(compiler_sha256="9" * 64)),
                      self.make(mutate=lambda r: r["files"]["pkg/file.blood"].update(original_sha256="f" * 64)),
                      self.make(mutate=lambda r: r["tests"][0].update(end=19))]:
            with self.assertRaises(TargetError):
                summarize([direct, other])

    def test_provenance_and_named_selectors_are_bound_to_roots(self):
        for run in [self.make(mixed=True, mutate=lambda r: r.update(roots=["pkg/file.blood::test:b"])),
                    self.make(mixed=True, mutate=lambda r: r["roots"].extend(r["roots"][:])),
                    self.make(mixed=True, mutate=lambda r: r["files"]["pkg/file.blood"].update(staged_sha256="a" * 64)),
                    self.make(mixed=True, mutate=lambda r:
                              r["test_selection"]["pkg/file.blood"]["unselected"][0].update(start=10, end=20)),
                    self.make(mutate=lambda r: r["source_outputs"].update({"pkg/file.blood": "file.blood"}))]:
            with self.assertRaises(TargetError):
                summarize([run])

    def test_wrong_rust_native_or_profile_evidence(self):
        for rel, old, new in (("cargo-test.stdout", "file::a", "file::b"),
                              ("cargo-test.stderr", "`test`", "`release`"),
                              ("blood-test.stdout", "p.a", "p.b"),
                              ("blood-test.stdout", '"release": false', '"release": true')):
            d = self.make()
            p = d / rel
            p.write_text(p.read_text().replace(old, new))
            with self.assertRaises(TargetError):
                summarize([d])

    def test_incomplete_graph_or_unselected_case_executed(self):
        for run in [self.make(graph=True, mutate=lambda r: r.update(graph_compiled=False)),
                    self.make(mixed=True, mutate=lambda r: r.update(test_selection={})),
                    self.make(mixed=True, mutate=lambda r:
                              r["test_selection"]["pkg/file.blood"]["selected"][0].update(name="other")),
                    self.make(mutate=lambda r: r.update(status="incomplete")),
                    self.make(mutate=lambda r: r.update(test_count=True))]:
            with self.assertRaises(TargetError):
                summarize([run])


if __name__ == "__main__":
    unittest.main()
