"""Unit controls for the native target receipt/orchestration (no fake compiler execution)."""
import copy
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from target_closure import TargetError, digest
from target_native import audit_roots, validate_projection, validate_budget_audit


class NativeTargetTests(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        root=Path(self.temp.name).resolve()
        self.source="src/demo.blood"
        self.data=b"namespace demo\nfn f()->bool { true }\n"
        p=root/self.source
        p.parent.mkdir()
        p.write_bytes(self.data)
        facts=root/"facts.json";facts.write_bytes(b"{}")
        syntax=root/"syntax.json"
        syntax.write_text(json.dumps(dict(version=1,file=self.source,source_bytes=len(self.data),
             source_sha256=digest(self.data),declarations=[dict(start=15,end=35)],expressions=[],
             patterns=[],types=[])))
        row=dict(relative=self.source,source=str(p),facts=str(facts),facts_sha256=digest(facts.read_bytes()),
                 syntax=str(syntax),syntax_sha256=digest(syntax.read_bytes()))
        self.manifest=dict(version=1,workspace_root=str(root),workspace_sha256="a"*64,
                           exporter_sha256="b"*64,files=[row])
        self.files={self.source:self.data}
        self.audit=dict(schema=1,workspace_sha256="a"*64,semantic_exporter_sha256="b"*64,
                        syntax_exporter_sha256="b"*64,source_files=1,all_declarations=1,
                        requested_roots=["demo.f"],selected=["demo.f"],emitted=["demo.f"],
                        diagnostics=[],emission_ok=True,rust_verified=False,runtime_crates=["heme-math"])

    def test_projection_preserves_every_semantic_identity(self):
        validate_projection(self.manifest,self.manifest,self.files)
        projected=dict(self.manifest,semantic_exporter_sha256="b"*64,syntax_exporter_sha256="c"*64)
        validate_projection(self.manifest,projected,self.files,"c"*64)
        for delta in (dict(workspace_sha256="x"),dict(semantic_exporter_sha256="x"),
                      dict(syntax_exporter_sha256="x"),dict(files=[]),dict(version=True)):
            with self.subTest(delta=delta),self.assertRaises(TargetError):
                validate_projection(self.manifest,dict(projected,**delta),self.files,"c"*64)
        for delta in (dict(facts_sha256="x"),dict(relative="other.blood"),dict(source="else")):
            wrong=copy.deepcopy(projected);wrong["files"][0].update(**delta)
            with self.subTest(delta=delta),self.assertRaises(TargetError):
                validate_projection(self.manifest,wrong,self.files,"c"*64)
        syntax=Path(self.manifest["files"][0]["syntax"])
        syntax.write_bytes(syntax.read_bytes()+b" ")
        with self.assertRaises(TargetError):
            validate_projection(self.manifest,projected,self.files,"c"*64)

    def test_audit_refuses_partial_or_unreviewed_runtime(self):
        self.assertEqual(audit_roots(self.audit,self.manifest),(["demo.f"],["heme-math"]))
        for delta in (dict(all_declarations=0),dict(requested_roots=[]),dict(selected=["f"]),
                      dict(emitted=[]),dict(diagnostics=[{}]),dict(emission_ok=False),
                      dict(rust_verified=True),dict(runtime_crates=["other"]),
                      dict(runtime_crates=["heme-rt","heme-rt"]),dict(workspace_sha256="x")):
            with self.subTest(delta=delta),self.assertRaises(TargetError):
                audit_roots(dict(self.audit,**delta),self.manifest)


    def test_budget_audit_requires_every_original_owner_and_limit(self):
        row={"canonical":"demo.f","name":"f","max_heap_allocs":0}
        expected=[(self.source,row)]
        good=dict(self.audit,test_budgets=[dict(item="demo.f",rust_name="f",max_heap_allocs=0)])
        self.assertEqual(validate_budget_audit(good,expected),1)
        self.assertEqual(validate_budget_audit(self.audit,[]),0)
        for budgets in (None,[],[dict(item="demo.f",rust_name="f",max_heap_allocs=True)],
                        [dict(item="demo.f",rust_name="f",max_heap_allocs=1)],
                        [dict(item="demo.other",rust_name="f",max_heap_allocs=0)],
                        [dict(item="demo.f",rust_name="",max_heap_allocs=0)],
                        good["test_budgets"]*2):
            with self.subTest(budgets=budgets), self.assertRaises(TargetError):
                validate_budget_audit(dict(self.audit,test_budgets=budgets),expected)


if __name__=="__main__":
    unittest.main()
