"""Regression tests for target selection; no installed compiler/network required."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from audit_export import anchor_match, audit, declaration_index
from target import (BLOOD, checked_package, check_references, dependency_graph, export, leaf_manifest, output_paths, progress,
                    read_checked_import, read_export, validate_report, validate_surface, wire, verify_native, verify_rust)
from target_workspace import inventory, stage_native_cache, target_inventory, verify_workspace_report
from target_closure import Closure, Target, TargetError, declarations, digest, mask, snapshot


SPEC = dict(name="demo-slice", revision="a" * 40, package="src", namespace="demo",
            roots=["run.blood"])
ROOT = b'namespace demo\nfn sample() -> u64 { helper() }\n'
UNUSED = b'priv fn unrelated() -> str { "helper" }\n'
LIB = (b'// Unrelated UTF-8: \xc3\xa9\r\nnamespace demo;\r\n'
       b'priv const N: u64 = 42;\r\n'
       b'@inline\npriv fn helper() -> u64 { N }\r\n' + UNUSED)


def missing(name, path="src/run.blood"):
    return f"[load] rejected unbound_name: {name} ({path}) at {path}:2:22\n  --> {path}:2:22"


def fixture(**more):
    files = {"src/run.blood": ROOT, "src/lib.blood": LIB, **more}
    return Closure(Target.parse(SPEC), files)


class ClosureTests(unittest.TestCase):
    def test_text_patterns_keep_legacy_spelling_by_default(self):
        from types import SimpleNamespace as Node
        from b2r import R, STR, b2r_std
        base, suffix = R("haystack", STR), R("sfx", STR, "ref")
        emitter = Node(par=lambda x, _: x.c, borrow=lambda x, _: x.c,
                       strarg=lambda e: e, plain=lambda e: "plain_" + e.c)
        direct = Node(args=[Node(e=base), Node(e=suffix)])
        method = Node(f=Node(name="ends_with"), args=[Node(e=suffix)])
        fn, meth = b2r_std.STDFN["std.text.ends_with"], b2r_std.METHOD[("str", "ends_with")]
        with patch.dict(os.environ, B2R_STRICT_SOURCE="0"):
            self.assertEqual(fn(emitter, direct, None).c, "haystack.ends_with(sfx)")
            self.assertEqual(meth(emitter, base, method, None).c, "haystack.ends_with(plain_sfx)")
        with patch.dict(os.environ, B2R_STRICT_SOURCE="1"):
            out = "haystack.ends_with(::core::convert::AsRef::<str>::as_ref(sfx))"
            self.assertEqual(fn(emitter, direct, None).c, out)
            self.assertEqual(meth(emitter, base, method, None).c, out)
            suffix.lit = True
            self.assertEqual(fn(emitter, direct, None).c, "haystack.ends_with(sfx)")

    def test_diagnostic_fixed_point_and_preserved_byte_offsets(self):
        c = fixture()
        self.assertEqual(c.sources(), {"src/run.blood": ROOT})
        self.assertTrue(c.include_requested([missing("helper"), missing("helper")]))
        first = c.sources()["src/lib.blood"]
        self.assertNotIn(b"const N", first)
        self.assertTrue(c.include_requested([missing("N", "src/lib.blood")]))
        staged = c.sources()["src/lib.blood"]
        self.assertEqual(c.sources()["src/run.blood"], ROOT)
        self.assertIn(b"namespace demo;", staged)
        self.assertIn(b"@inline\npriv fn helper()", staged)
        self.assertIn(b"const N: u64 = 42;", staged)
        self.assertNotIn(b"unrelated", staged)
        self.assertEqual(staged.index(b"helper"), LIB.index(b"helper"))
        self.assertEqual(staged.count(b"\r\n"), LIB.count(b"\r\n"))
        self.assertEqual(len(staged), len(LIB))
        self.assertEqual(c.manifest()["src/lib.blood"]["staged_sha256"], digest(staged))
        self.assertEqual(c.manifest()["src/lib.blood"]["original_sha256"], digest(LIB))
        self.assertEqual(len(c.history[0]["added"][0]["uses"]), 2)
        self.assertFalse(c.include_requested([missing("N")]))  # no progress, never success

    def test_declaration_root_can_depend_on_another_item_in_same_file(self):
        spec = Target.parse(dict(SPEC, roots=["lib.blood::helper"]))
        c = Closure(spec, {"src/lib.blood": LIB})
        self.assertNotIn(b"const N", c.sources()["src/lib.blood"])
        self.assertTrue(c.include_requested([missing("N", "src/lib.blood")]))
        self.assertEqual([d.name for d in sorted(c.selected)], ["N", "helper"])
        self.assertNotIn(b"unrelated", c.sources()["src/lib.blood"])
        with self.assertRaises(TargetError):
            Closure(spec, {"src/lib.blood": ROOT})

    def test_enum_variant_and_suggestion_text(self):
        c = fixture(**{"src/enum.blood": b"namespace demo\nenum Category { Cat, Dog }"})
        msg = missing("Category.Cat").replace("Cat (", "Cat is not bound; did you mean Cat? (")
        self.assertTrue(c.include_requested([msg]))
        self.assertEqual(c.history[0]["added"][0]["definition"]["name"], "Category")

    def test_entire_capability_free_library_preserves_manifest_and_all_sources(self):
        target = Target.parse(dict(SPEC, roots=["@package"]))
        manifest = b'Package { name: "demo" caps: [] batches: [Batch { name: "test" }] }'
        files = {"src/run.blood": ROOT, "src/sub/lib.blood": LIB, "src/package.blood": manifest}
        c = Closure(target, files)
        self.assertEqual(c.sources(), {"src/run.blood": ROOT, "src/sub/lib.blood": LIB})
        self.assertEqual(leaf_manifest(target, c.package_manifest), manifest)
        for raw in (b'Package { name: "demo" }', b'Package { name: "else" caps: [] }',
                    b'Package { name: "demo" caps: [.Net] }', b'Package { name: "demo" caps: [] ffi: .None }',
                    b'Package { name: "demo" caps: [] deps: [Dep { name: "x" }] }',
                    b'Package { name: "demo" caps: [] entry: "demo.main" }'):
            with self.assertRaises(TargetError):
                leaf_manifest(target, raw)
        with self.assertRaises(TargetError):
            Target.parse(dict(SPEC, roots=["@package", "run.blood"]))
        with self.assertRaises(TargetError):
            Closure(target, {**files, "src/sub/package.blood": manifest})

    def test_no_heuristic_edges(self):
        c = fixture(**{"src/n.blood": b'namespace other\nfn helper() { }\n'})
        self.assertFalse(c.include_requested([
            missing("other"), missing("unrelated", "not-staged.blood"),
            "[load] rejected unbound_name: helper", missing("helper").replace("[load]", "[check]"),
            "source snippet\n" + missing("helper")]))
        self.assertFalse(c.selected)
        self.assertTrue(c.include_requested([missing("helper")]))
        self.assertEqual(c.history[-1]["added"][0]["definition"]["path"], "src/lib.blood")

    def test_ambiguous_decl_is_not_resolved_by_path_order(self):
        c = fixture(**{"src/elsewhere.blood": b"namespace demo\nfn helper() {}"})
        self.assertFalse(c.include_requested([missing("helper")]))
        self.assertEqual(len(c.history[-1]["unresolved"][0]["candidates"]), 2)
        self.assertFalse(c.selected)

    def test_empty_and_invalid_spans(self):
        self.assertEqual(mask(b"x\r\ny", []), b" \r\n ")
        for spans in ([(-1, 1)], [(4, 4)], [(2, 5)]):
            with self.assertRaises(TargetError):
                mask(b"abcd", spans)
        ns, decls = declarations("src/a.blood", b"namespace demo.a\nfn hello() {}")
        self.assertEqual(ns, [(0, 16)])
        self.assertEqual(decls[0].namespace, "demo.a")

    def test_invalid_roots(self):
        for roots in ([], [""], [None], ["../x.blood"], ["/x.blood"], [".git/z.blood"],
                      ["package.blood"], ["x.blood", "x.blood"], ["x.blood", "x.blood::n"],
                      ["x.blood::"], ["x.blood::../n"]):
            with self.subTest(roots=roots), self.assertRaises(TargetError):
                Target.parse(dict(SPEC, roots=roots))

    def test_git_snapshot_uses_exact_blobs_and_rejects_symlinks(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            def git(*args):
                return subprocess.check_output(["git", "-C", root, "-c", "user.name=Unit",
                    "-c", "user.email=u@localhost", "-c", "commit.gpgsign=false", *args],
                    text=True).strip()
            git("init", "-q")
            (root / "src").mkdir()
            (root / "src/package.blood").write_bytes(b'Package { name: "demo" }')
            (root / "src/a.blood").write_bytes(ROOT)
            git("add", "src")
            git("commit", "-qm", "fixture")
            rev = git("rev-parse", "HEAD")
            (root / "src/a.blood").write_bytes(UNUSED)
            self.assertEqual(snapshot(root, rev, "src")["src/a.blood"], ROOT)
            (root / "src/x.blood").symlink_to("a.blood")
            git("add", "src/x.blood")
            git("commit", "-qm", "link")
            with self.assertRaises(TargetError):
                snapshot(root, rev, "src")
            with self.assertRaises(TargetError):
                snapshot(root, git("rev-parse", "HEAD"), "src")

    def test_checked_anchors_are_definitions_not_caller_coordinates(self):
        root = Path("/workspace/isolated")
        src = {"src/x.blood": b"abc  "}
        std = {"std/n.blood": b"0123456789"}
        rows = [dict(status="item_anchor", file="src/x.blood", start=0, end=2),
                dict(status="item_anchor", file=str(root / "std/n.blood"), start=5, end=10),
                dict(status="location_unavailable")]
        self.assertEqual(check_references(root, src, std, rows),
                         {"local": 1, "std": 1, "location_unavailable": 1})
        self.assertEqual(rows[1]["file"], "std/n.blood")
        for invalid in (dict(file="../../elsewhere"), dict(file="src/missing.blood"),
                        dict(start=-1), dict(end=9), dict(start=3, end=5),
                        dict(status="location_unavailable")):
            with self.assertRaises(TargetError):
                check_references(root, src, std, [{**rows[0], **invalid}])


    def test_manifest_graph_and_native_inventory(self):
        files = {
            "workspace.blood": b'Workspace { toolchain: "0.0.28" members: ["libs/*", "src"] }',
            "src/package.blood": b'Package { name: "demo" deps: [Dep { name: "api" allow_ffi: true }, Dep { name: "lost" }] }',
            "src/a.blood": ROOT,
            "src/tests/a_tests.blood": ROOT,
            "libs/api/package.blood": b'Package { name: "api" ffi: .Some { value: Ffi { symbols: ["f"] } } deps: [Dep { name: "link" }] }',
            "libs/api/ffi/f.c": b'void f(void) {}',
            "libs/debug/package.blood": b'Package { name: "debug" }',
            "private/src/package.blood": b'Package { name: "nested" }',
            "package.lock": b'Lock { deps: [LockedDep { name: "link" commit: "123" hash: "x" path: "link" url: "file:///example" }] }',
        }
        graph = inventory(files, "demo")
        self.assertEqual(graph["declared_dependency_order"], ["link", "api", "demo"])
        self.assertEqual(graph["unresolved"], ["lost"])
        self.assertEqual(graph["outside_entry"], ["debug"])
        self.assertEqual(graph["members"]["demo"]["allows_ffi"], ["api"])
        self.assertEqual(graph["members"]["demo"]["test_files"], 1)
        self.assertEqual(graph["members"]["api"]["native_files"], {".c": 1})
        self.assertTrue(graph["members"]["api"]["declares_ffi"])
        self.assertEqual(graph["lock_sha256"], digest(files["package.lock"]))
        files["libs/api/package.blood"] = b'Package { name: "api" deps: [Dep { name: "demo" }] }'
        with self.assertRaisesRegex(TargetError, "cycle"):
            inventory(files, "demo")

    def test_load_failure_can_expand_but_only_expected_package_can_succeed(self):
        failed = dict(stage="load", ok=False, packages=[], diagnostics=["missing"])
        passed = dict(stage="check", ok=True, packages=["app"], diagnostics=[])
        self.assertFalse(checked_package(failed, 1, "app"))
        self.assertTrue(checked_package(passed, 0, "app"))
        for report, code in [(failed, 0), (passed, 1), (dict(passed, stage="load"), 0),
                             (dict(passed, diagnostics=None), 0), (dict(passed, packages=[]), 0),
                             (dict(failed, diagnostics=[None]), 1)]:
            with self.subTest(report=report), self.assertRaises(TargetError):
                checked_package(report, code, "app")

    def test_checked_workspace_requires_entry_and_all_local_and_locked_packages(self):
        graph = dict(entry="app", members={"app": {}, "tools": {}}, locked={"dependency": {}},
                     unresolved=[])
        report = dict(stage="check", ok=True, diagnostics=[], packages=["app", "tools", "dependency"],
                      bindings="a" * 64)
        for delta in (dict(stage="fetch"), dict(ok=1), dict(diagnostics=None),
                      dict(diagnostics=["unknown"]), dict(bindings="short"),
                      dict(packages=["app"]), dict(packages=["app", "dependency"]),
                      dict(packages=["app", "tools"]), dict(packages=["app", "tools", "tools"]),
                      dict(packages=["app", "dependency", "tools", "extra"])):
            with self.subTest(delta=delta), self.assertRaises(TargetError):
                verify_workspace_report(graph, {**report, **delta})
        with self.assertRaises(TargetError):
            verify_workspace_report(dict(graph, unresolved=["missing"]), report)
        self.assertNotIn("checked_packages", graph)
        verify_workspace_report(graph, report)
        self.assertEqual(graph["checked_packages"], report["packages"])
        self.assertEqual(graph["bindings"], report["bindings"])

    def test_workspace_entry_uses_dotted_package_name_and_validates_path(self):
        files = {
            "workspace.blood": b'Workspace { toolchain: "0.0.28" members: ["libs/*"] }',
            "libs/core/package.blood": b'Package { name: "plugin" }',
            "libs/host/package.blood": b'Package { name: "plugin.host" deps: [Dep { name: "plugin" }] }',
            "other/package.blood": b'Package { name: "plugin.host" }',
        }
        def graph(path, namespace):
            spec = Target("driver", "a" * 40, path, namespace, (), ())
            return target_inventory(files, spec)
        for namespace in ["plugin.host", "plugin.host.engine"]:
            g = graph("libs/host", namespace)
            self.assertEqual(g["entry"], "plugin.host")
            self.assertEqual(g["declared_dependency_order"], ["plugin", "plugin.host"])
        for path, ns in [("libs/host", "plugin"), ("libs/host", "plugin.hostile"),
                         ("missing", "plugin"), ("other", "plugin.host")]:
            with self.assertRaises(TargetError):
                graph(path, ns)

    def test_progress_distinguishes_candidate_files_from_selected_files(self):
        c = fixture(**{"src/other.blood": UNUSED})
        receipt = {}
        progress(receipt, c)
        self.assertEqual(len(c.files), 3)
        self.assertEqual(receipt["root_files"], 1)
        self.assertEqual(receipt["selected_files"], 1)
        self.assertEqual(receipt["added_declarations"], 0)
        c.include_requested([missing("helper"), missing("N")])
        progress(receipt, c)
        self.assertEqual(receipt["selected_files"], 2)
        self.assertEqual(receipt["added_declarations"], 2)
        spec = Target.parse(dict(SPEC, roots=["lib.blood::helper"]))
        c = Closure(spec, {"src/lib.blood": LIB})
        c.include_requested([missing("N", "src/lib.blood")])
        progress(receipt, c)
        self.assertEqual((receipt["root_files"], receipt["root_declarations"]), (1, 1))
        self.assertEqual(receipt["added_declarations"], 1)

    def test_output_collisions_are_rejected_before_translation(self):
        target = Target.parse(SPEC)
        path = lambda item: Path(item).stem + ".rs"
        self.assertEqual(output_paths(target, ["src/a.blood"], path), {"src/a.blood": "a.rs"})
        for files in (["src/a.blood", "src/pkg/a.blood"], ["src/lib.blood"], ["src/mods.blood"]):
            with self.assertRaisesRegex(TargetError, "output collision"):
                output_paths(target, files, path)

    def test_typed_references_keep_missing_locations_and_distinct_provenance(self):
        ref = dict(caller="test.run", name="test.f", kind="fn", provenance="typed_slot",
                   status="item_anchor", file="src/f.blood", start=0, end=6)
        absent = dict(caller="test.run", name="test.g", kind="const",
                      provenance="folded", status="location_unavailable")
        graph = dependency_graph({"src/test.blood": [ref, dict(ref, provenance="types_walk"), absent]})
        self.assertEqual(len(graph), 2)
        records = {row["name"]: row for row in graph}
        self.assertIsNone(records["test.g"]["definition"])
        self.assertEqual(records["test.f"]["definition"], dict(file="src/f.blood", start=0, end=6))
        self.assertEqual(records["test.f"]["provenance"], {"typed_slot": 1, "types_walk": 1})
        with self.assertRaisesRegex(TargetError, "incomplete typed reference"):
            dependency_graph({"x": [dict(ref, caller="")]})

    def test_syntax_and_semantics_must_match_the_same_source(self):
        p = "src/run.blood"
        common = dict(version=1, source_sha256=digest(ROOT))
        surface = dict(common, file=p, source_bytes=len(ROOT),
                       declarations=[], expressions=[], types=[], patterns=[])
        report = dict(common, schema=2, source_file=p, compiler_sha=BLOOD,
                      calls=[], bodies=[], references=[], expressions=[])
        validate_surface(surface, p, ROOT)
        validate_report(report, p, ROOT)
        for name, contents in (("src/not.blood", ROOT), (p, ROOT[::-1])):
            with self.assertRaises(TargetError):
                validate_surface(surface, name, contents)
            with self.assertRaises(TargetError):
                validate_report(report, name, contents)
        with self.assertRaises(TargetError):
            validate_surface(dict(surface, declarations=None), p, ROOT)
        with self.assertRaises(TargetError):
            validate_report(dict(report, compiler_sha="x"), p, ROOT)

    def test_verification_rejects_equal_count_with_different_or_cached_tests(self):
        tests = [{"source": "src/demo_tests.blood", "blood": "demo.works", "rust": "tests_demo::works"}]
        row = dict(name="demo.works", path="src/demo_tests.blood", cases=2, cached=False,
                   refusal="", engine="native", observation=dict(engine="native", stop="Complete", ran=2))
        summary = dict(picked=1, executed=1, passed=1, failed=0, skipped=0, refused=0)
        native = dict(summary, ok=True, requested_engine="native", listing=False, cached=0, release=False,
                      omitted=0, exit_code=0, choices=[row])
        self.assertEqual(verify_native(tests, native), summary)
        opt_row = dict(row, engine="release", observation=dict(row["observation"], engine="release"))
        opt = dict(native, requested_engine="release", release=True, choices=[opt_row])
        self.assertEqual(verify_native(tests, opt, release=True), summary)
        for delta in (dict(requested_engine="native"), dict(choices=[row]),
                      dict(choices=[dict(opt_row, observation=row["observation"])])):
            with self.subTest(delta=delta), self.assertRaises(TargetError):
                verify_native(tests, dict(opt, **delta), release=True)
        with self.assertRaises(TargetError):
            verify_native(tests, native, release=True)
        for profile in (True, None, 0):
            with self.subTest(profile=profile), self.assertRaises(TargetError):
                verify_native(tests, dict(native, release=profile))
        for delta in (dict(cached=True), dict(name="demo.bad"), dict(path="other.blood"),
                      dict(engine="vm"), dict(cases=3), dict(observation=None)):
            with self.subTest(delta=delta), self.assertRaises(TargetError):
                verify_native(tests, dict(native, choices=[dict(row, **delta)]))
        for delta in (dict(passed=True), dict(cached=1), dict(refused=1), dict(omitted=1)):
            with self.subTest(delta=delta), self.assertRaises(TargetError):
                verify_native(tests, dict(native, **delta))
        rust = ("test tests_demo::works ... ok\n"
                "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n")
        verify_rust(tests, rust)
        for bad in (rust.replace("works", "other"), rust.replace("0 ignored", "1 ignored"), rust + rust):
            with self.assertRaises(TargetError):
                verify_rust(tests, bad)

    def test_duplicate_json_fields_and_misaligned_utf8_spans_rejected(self):
        path = "src/run.blood"
        data = "aλb".encode()
        surface = dict(version=1, file=path, source_bytes=len(data), source_sha256=digest(data),
                       expressions=[], patterns=[], types=[], declarations=[])
        report = dict(version=1, schema=2, compiler_sha=BLOOD, source_file=path, source_sha256=digest(data),
                      calls=[], bodies=[], expressions=[], references=[])
        for bad in ['{"x":1,"x":2}', '{"x":NaN}', '[Infinity]']:
            with self.assertRaises(TargetError):
                wire(bad)
        for start, end in ((0, 2), (2, 3), (2, 2), (-1, 1), (0, 5), (True, 3)):
            with self.subTest(start=start, end=end):
                row = dict(file=path, start=start, end=end, phase="typed")
                with self.assertRaises(TargetError):
                    validate_surface(dict(surface, patterns=[row]), path, data)
                with self.assertRaises(TargetError):
                    validate_report(dict(report, expressions=[row]), path, data)
        # Compiler-generated syntax nodes can be empty, but use-site facts cannot.
        empty = dict(start=1, end=1, file=path, phase="typed")
        validate_surface(dict(surface, types=[empty]), path, data)
        with self.assertRaises(TargetError):
            validate_report(dict(report, expressions=[empty]), path, data)
        for row in [dict(empty, end=3, file="other.blood"), dict(empty, end=3, phase="unknown")]:
            with self.assertRaises(TargetError):
                validate_report(dict(report, expressions=[row]), path, data)

    def test_anchor_match_never_promotes_generated_or_ambiguous_items(self):
        path = "src/x.blood"
        src = {path: b"/// a doc\nstruct T {}\n"}
        decl = dict(kind="struct", name="T", ns="demo", start=10, end=21)
        index = declaration_index({path: dict(declarations=[decl])})
        edge = dict(name="demo.T", kind="struct", definition=dict(file=path, start=10, end=21))
        self.assertEqual(anchor_match(edge, index, src), "exact")
        edge["definition"]["start"] = 0
        self.assertEqual(anchor_match(edge, index, src), "leading_doc_comments")
        self.assertEqual(anchor_match(edge, index, {path: b"const x = \nstruct T {}"}), "span_difference")
        derived = dict(name="demo.Hash_for_T", kind="impl", definition=dict(file=path, start=0, end=8))
        self.assertEqual(anchor_match(derived, index, src), "no_named_syntax_decl")
        twice = declaration_index({path: dict(declarations=[decl, decl])})
        self.assertEqual(anchor_match(edge, twice, src), "ambiguous")
        self.assertEqual(anchor_match(dict(edge, definition=None), index, src), "location_unavailable")
        std = dict(edge, definition=dict(file="std/lib.blood", start=0, end=8))
        self.assertEqual(anchor_match(std, index, src), "stdlib_unindexed")

    def test_export_only_writes_raw_wire_records_and_sorted_absolute_manifest(self):
        with tempfile.TemporaryDirectory() as directory:
            out = Path(directory).resolve()
            root = out / "pinned"
            (root / "src").mkdir(parents=True)
            files = {"src/z.blood": ROOT, "src/a.blood": LIB}
            for p, data in files.items():
                (root / p).write_bytes(data)

            def fake_reader(folder, key, cmd, cwd, env):
                source = cmd[3]
                data = files[source]
                record = dict(version=1, source_sha256=digest(data), expressions=[])
                if cmd[-1] == "--syntax":
                    record.update(file=source, source_bytes=len(data), types=[],
                                  patterns=[], declarations=[])
                else:
                    record.update(schema=2, source_file=source, compiler_sha=BLOOD,
                                  references=[], bodies=[], calls=[])
                wire = json.dumps(record, separators=(",", ":")) + "\n"
                (folder / f"{key}.stdout").write_bytes(wire.encode())
                return wire

            receipt = {}
            with patch("target.run", fake_reader):
                export(out, Path(__file__), None, files, {}, receipt, native=True)
            manifest = json.loads((out / "native" / "manifest.json").read_text())
            self.assertEqual(manifest["version"], 1)
            self.assertEqual(Path(manifest["workspace_root"]), root)
            self.assertEqual(manifest["workspace_sha256"], receipt["workspace_sha256"])
            self.assertEqual(manifest["exporter_sha256"], digest(Path(__file__).read_bytes()))
            self.assertEqual(len(manifest["files"]), len(files))
            for entry, path in zip(manifest["files"], sorted(files), strict=True):
                self.assertEqual(entry["relative"], path)
                self.assertEqual(Path(entry["source"]), root / path)
                for kind in ("facts", "syntax"):
                    saved = Path(entry[kind])
                    self.assertEqual(saved, out / "native" / path / f"{kind}.json")
                    self.assertEqual(digest(saved.read_bytes()), receipt["facts"][path][kind + "_sha256"])
                    self.assertEqual(entry[kind + "_sha256"], digest(saved.read_bytes()))
                    self.assertNotIn("workspace_sha256", json.loads(saved.read_text()))
            self.assertFalse((out / "crate").exists())
            # Only a completed, provenance-matched export can be reused.
            receipt.update(status="exported", checked=True, revision="r", spec_sha256="spec",
                           target="demo", files={path: {"staged_sha256": digest(data)}
                                                 for path, data in files.items()},
                           compiler_sha=BLOOD, compiler_sha256="bin", adapter_patch_sha256="patch")
            (out / "receipt.json").write_text(json.dumps(receipt))
            matching = dict(receipt)
            self.assertEqual(set(read_export(out, files, matching)), set(files))
            self.assertIn("reused_manifest_sha256", matching)
            ledger = audit(out)
            self.assertEqual(ledger["files"], 2)
            self.assertEqual(ledger["dependency_edges"], 0)
            self.assertEqual(ledger["manifest_sha256"], matching["reused_manifest_sha256"])
            graph = out / "dependencies.json"
            graph.write_text('[{"source":"extra"}]')
            with self.assertRaisesRegex(TargetError, "dependency records"):
                audit(out)
            graph.write_text("[]")
            with self.assertRaisesRegex(TargetError, "count differs"):
                wrong = dict(receipt)
                wrong["facts"]["src/a.blood"]["calls"] = 2
                (out / "receipt.json").write_text(json.dumps(wrong))
                audit(out)
            receipt["facts"]["src/a.blood"]["calls"] = 0
            (out / "receipt.json").write_text(json.dumps(receipt))
            for key in ("workspace_sha256", "adapter_patch_sha256", "exporter_sha256",
                        "compiler_sha256", "revision", "spec_sha256"):
                with self.subTest(key=key), self.assertRaisesRegex(TargetError, "differs"):
                    read_export(out, files, {**receipt, key: "changed"})
            for kind in ("syntax", "facts"):
                p = Path(manifest["files"][0][kind])
                raw = p.read_bytes()
                p.write_bytes(raw + b" ")
                with self.assertRaisesRegex(TargetError, "bytes or path"):
                    read_export(out, files, receipt)
                p.write_bytes(raw)
            (root / "new.blood").write_bytes(b"fn changed() {}")
            with self.assertRaisesRegex(TargetError, "workspace changed"):
                read_export(out, files, receipt)

    def test_detached_report_import_rechecks_provenance_and_preserves_raw_bytes(self):
        import copy
        from checked_facts import workspace_digest
        with tempfile.TemporaryDirectory() as directory:
            root=Path(directory)
            source="src/demo.blood"
            data=ROOT
            out=root/"output"
            (out/"pinned"/"src").mkdir(parents=True)
            (out/"pinned"/source).write_bytes(data)
            package=root/"bundle"
            package.mkdir()
            patch_file=Path(__file__).resolve()
            exe_hash=digest(patch_file.read_bytes())
            context=workspace_digest(out/"pinned")
            identity=dict(compiler_sha=BLOOD,workspace_sha256=context,
                          adapter_patch_sha256=exe_hash,exporter_sha256=exe_hash)
            report=dict(version=1,schema=2,source_file=source,source_sha256=digest(data),
                        calls=[],bodies=[],references=[],expressions=[],conditions=[],
                        schema_revision=1,**identity)
            syntax=dict(version=1,file=source,source_bytes=len(data),source_sha256=digest(data),
                        types=[],patterns=[],declarations=[],expressions=[])
            raw_facts=json.dumps(report,separators=(",",":")).encode()+b"\n"
            raw_syntax=json.dumps(syntax,indent=2).encode()+b"\n"
            (package/"facts.json").write_bytes(raw_facts)
            (package/"syntax.json").write_bytes(raw_syntax)
            manifest=dict(schema=1,**identity,files=[dict(relative=source,
                       facts="facts.json",syntax="syntax.json",facts_sha256=digest(raw_facts),
                       syntax_sha256=digest(raw_syntax))])
            m=package/"reports.json"
            def store(obj):
                m.write_text(json.dumps(obj))
            store(manifest)
            receipt=dict(identity,checked=True)
            files={source:data}
            self.assertEqual(read_checked_import(package,files,receipt),
                             {source:{"facts":raw_facts,"syntax":raw_syntax}})
            self.assertEqual(receipt["imported_report_manifest_sha256"],digest(m.read_bytes()))
            for name in identity:
                broken=dict(identity);broken[name]="a"*64
                with self.subTest(field=name),self.assertRaises(TargetError):
                    read_checked_import(package,files,broken)
            for delta in (dict(schema=True),dict(schema=2),dict(files=[]),
                          dict(files=[{**manifest["files"][0],"relative":"src/wrong.blood"}]),
                          dict(files=[{**manifest["files"][0],"facts":"../facts.json"}]),
                          dict(files=[{**manifest["files"][0],"facts":"syntax.json"}]),
                          dict(files=[{**manifest["files"][0],"facts_sha256":"0"*64}])):
                store(dict(manifest,**delta))
                with self.subTest(delta=delta),self.assertRaises(TargetError):
                    read_checked_import(package,files,identity)
            store(manifest)
            with self.assertRaises(TargetError):
                read_checked_import(package,{source:data+b" "},identity)
            f=package/"facts.json"
            for wrong in (dict(report,workspace_sha256="1"*64),dict(report,schema_revision=2)):
                raw=json.dumps(wrong).encode()
                f.write_bytes(raw)
                copy_manifest=copy.deepcopy(manifest)
                copy_manifest["files"][0]["facts_sha256"]=digest(raw)
                store(copy_manifest)
                with self.assertRaises(TargetError):
                    read_checked_import(package,files,identity)
            f.write_bytes(raw_facts)
            other=package/"other.json";f.rename(other);f.symlink_to(other)
            store(manifest)
            with self.assertRaises(TargetError):
                read_checked_import(package,files,identity)
            f.unlink();other.rename(f)
            m.write_text('{"schema":1,"schema":1}')
            with self.assertRaises(TargetError):
                read_checked_import(package,files,identity)
            store(manifest)
            with patch("target.run",side_effect=AssertionError("import must not run reader")):
                export(out,patch_file,patch_file,files,{},receipt,native=True,imported=package)
            self.assertEqual(receipt["export_origin"],"verified-imported-reports")
            self.assertEqual((out/"native"/source/"facts.json").read_bytes(),raw_facts)
            self.assertEqual((out/"native"/source/"syntax.json").read_bytes(),raw_syntax)
            self.assertEqual(receipt["facts"][source]["conditions"],0)
            self.assertFalse((out/"crate").exists())

    def test_batch_export_invokes_one_wrapper_and_rechecks_all_payloads(self):
        from checked_facts import workspace_digest
        with tempfile.TemporaryDirectory() as directory:
            out=Path(directory).resolve(); root=out/"pinned"
            (root/"src").mkdir(parents=True)
            files={"src/z.blood":ROOT,"src/a.blood":LIB}
            for path,data in files.items():(root/path).write_bytes(data)
            reader=Path(__file__).resolve();sha=digest(reader.read_bytes())
            ctx=workspace_digest(root)
            identity=dict(compiler_sha=BLOOD,workspace_sha256=ctx,
                          adapter_patch_sha256=sha,exporter_sha256=sha)
            invocations=[]
            def fake_wrapper(folder,key,command,cwd,env=None):
                invocations.append((key,list(map(str,command))))
                self.assertEqual(key,"batch-wrapper")
                self.assertEqual(cwd,root)
                self.assertEqual(list(command)[-4:],["--file","src/a.blood","--file","src/z.blood"])
                dest=out/"batch-reader";dest.mkdir()
                entries=[];stream=[]
                for i,(path,data) in enumerate(sorted(files.items())):
                    p=dest/f"file-{i:04d}";p.mkdir()
                    common=dict(version=1,source_sha256=digest(data))
                    fact=dict(common,schema=2,schema_revision=1,source_file=path,
                              calls=[],expressions=[],references=[],bodies=[],conditions=[],**identity)
                    surface=dict(common,file=path,source_bytes=len(data),declarations=[],
                                 expressions=[],types=[],patterns=[])
                    row={"relative":path}
                    for kind,record in (("facts",fact),("syntax",surface)):
                        file=p/(kind+".json")
                        file.write_text(json.dumps(record)+"\n")
                        row[kind]=file.relative_to(dest).as_posix()
                        row[kind+"_sha256"]=digest(file.read_bytes())
                        stream.append(json.dumps(dict(kind=kind,report=record)))
                    entries.append(row)
                (dest/"reports.json").write_text(json.dumps(dict(schema=1,files=entries,**identity)))
                (dest/"batch.stdout.jsonl").write_text("\n".join(stream)+"\n")
                (dest/"batch.exit").write_text("0\n")
                (dest/"batch-timing.json").write_text(json.dumps(dict(reader_invocations=1,
                                                                         wall_seconds=0.01,file_count=2)))
                return "one invocation"
            receipt=dict(checked=True,compiler_sha=BLOOD)
            with patch("target.run",fake_wrapper):
                export(out,reader,reader,files,{},receipt,native=True,batch=True)
            self.assertEqual(len(invocations),1)
            self.assertEqual(receipt["export_origin"],"fresh-batch-reader")
            self.assertEqual(receipt["batch_timing"]["reader_invocations"],1)
            manifest=wire((out/"native/manifest.json").read_bytes())
            self.assertEqual([x["relative"] for x in manifest["files"]],sorted(files))
            for entry in manifest["files"]:
                for kind in ("facts","syntax"):
                    self.assertEqual(digest(Path(entry[kind]).read_bytes()),entry[kind+"_sha256"])
            self.assertNotIn("imported_report_manifest_sha256",receipt)
            self.assertFalse((out/"crate").exists())

    def test_staged_native_cache_requires_valid_receipt_and_regular_files(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            sha = "4" * 64
            manifest = ('Package { name: "pkg" ffi: Ffi { archives: [Archive {'
                        'sha256: "' + sha + '" }] } }').encode()
            slot = root / "in" / sha
            slot.mkdir(parents=True)
            (slot / "data").write_bytes(b"x")
            lock = {"pkg": {"path": "src"}}
            with patch("target_workspace.subprocess.check_output", return_value=manifest):
                with self.assertRaisesRegex(TargetError, "incomplete archive"):
                    stage_native_cache(slot.parent, root / "out1", lock, root, "rev")
                (slot / ".archive-sha256").write_text(sha + "\n")
                staged = stage_native_cache(slot.parent, root / "out2", lock, root, "rev")
                self.assertEqual(staged[sha]["files"], 2)
                (slot / "link").symlink_to("data")
                with self.assertRaisesRegex(TargetError, "not a regular"):
                    stage_native_cache(slot.parent, root / "out3", lock, root, "rev")

    @patch.dict(os.environ, B2R_STRICT_SOURCE="1")
    def test_rust_pattern_accepts_borrowed_text_fields_without_cloning(self):
        import b2r
        import b2r_std
        from types import SimpleNamespace as Node

        emitter = object.__new__(b2r.Emit)
        text = b2r.R("text", b2r.STR, "ref")
        literal = b2r.R('"suffix"', b2r.STR, "ref", lit=True)
        borrowed = b2r.R("suffix", b2r.STR, "ref")
        owned = b2r.R("item.0", b2r.STR, "place")
        for arg, rust in ((literal, '"suffix"'), (borrowed, '::core::convert::AsRef::<str>::as_ref(suffix)'),
                          (owned, '::core::convert::AsRef::<str>::as_ref(&item.0)')):
            call = Node(args=[Node(e=text), Node(e=arg)])
            self.assertEqual(b2r_std.STDFN["std.text.ends_with"](emitter, call, None).c,
                             f"text.ends_with({rust})")
            for name in ("contains", "starts_with", "ends_with"):
                call = Node(f=Node(name=name), args=[Node(e=arg)])
                with patch.object(emitter, "strarg", return_value=arg):
                    self.assertEqual(b2r_std.METHOD["str", name](emitter, text, call, None).c,
                                     f"text.{name}({rust})")


if __name__ == "__main__":
    unittest.main()
