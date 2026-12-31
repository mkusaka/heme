#!/usr/bin/env python3
"""Small independent negative tests for the report wrapper, never a fake compiler."""
from __future__ import annotations
import importlib.util
import tempfile
from pathlib import Path
import unittest

spec=importlib.util.spec_from_file_location("reader_wrapper",Path(__file__).with_name("run-v2.py"))
m=importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)

class WrapperTest(unittest.TestCase):
    def test_utf8_byte_span(self):
        data='namespace x\n"値:$x"\n'.encode()
        start=data.index("値".encode())
        good={"file":"src/x.blood","start":start,"end":start+len("値".encode())}
        m.verify_span(good,data,"src/x.blood")
        with self.assertRaises(UnicodeDecodeError):
            m.verify_span({**good,"start":start+1},data,"src/x.blood")
        with self.assertRaises(ValueError):
            m.verify_span({**good,"file":"another.blood"},data,"src/x.blood")
        with self.assertRaises(ValueError):
            m.verify_span({**good,"start":True},data,"src/x.blood")

    def test_context_hash_includes_dependencies(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            (root/"workspace.blood").write_text('Workspace { members:["src"] }')
            (root/"source.blood").write_text("namespace x\npub fn me() {}")
            dep=root/"other.blood"
            dep.write_text("namespace x\npub const C:u64=1")
            before=m.workspace_digest(root)
            dep.write_text("namespace x\npub const C:u64=2")
            self.assertNotEqual(before,m.workspace_digest(root))
            # Metadata unrelated to the compiler's source inputs is excluded.
            stable=m.workspace_digest(root)
            (root/"trace.log").write_text("trace")
            self.assertEqual(stable,m.workspace_digest(root))

    def test_duplicate_json_refusal(self):
        with tempfile.TemporaryDirectory() as tmp:
            p=Path(tmp)/"data.json"
            p.write_text('{"version":1,"version":2}')
            with self.assertRaises(ValueError): m.read_json(p)
            p.write_text('{"ty": NaN}')
            with self.assertRaises(ValueError): m.read_json(p)

    def test_ref_location(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            p=root/"x.blood"
            p.write_text("pub fn x() {}")
            good={"status":"item_anchor","file":str(p),"start":0,"end":len(p.read_bytes())}
            m.verify_references([good],root)
            self.assertEqual(good["file"],"x.blood")
            with self.assertRaises(ValueError):
                m.verify_references([{**good,"end":100}],root)
            with self.assertRaises(ValueError):
                m.verify_references([{**good,"status":"location_unavailable"}],root)

if __name__=="__main__":
    unittest.main()
