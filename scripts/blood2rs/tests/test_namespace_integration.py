"""Strict integration hooks without compiling the actual fixture."""
import sys
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import b2r,bparse
from checked_facts import item_name,snapshot_source_nodes,unchanged_source_node


class NamespaceIntegrationTests(unittest.TestCase):
    def pkg(self,root,sources):
        pkg={}
        for f,src in sources.items():
            path=root/"src"/f;path.parent.mkdir(exist_ok=True)
            path.write_text(src)
            pkg[f]=bparse.parse_src(src,strict=True)
        return pkg

    def test_copy_on_write_bridge_preserves_compiler_source_identity(self):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            pkg=self.pkg(root,{
                "a.blood":'namespace demo\n@derive(Copy) pub struct Node { pub value:u64 }\npub fn a()->Node { Node { value: 1 } }',
                "b.blood":'namespace demo.other\n@derive(Copy) pub struct Node { pub value:f32 }\npub fn b()->Node { Node { value: 0.5 } }',
            })
            originals={f:snapshot_source_nodes(items,b2r.walk) for f,(items,_) in pkg.items()}
            old_a=pkg["a.blood"][0]
            old_value=next(n for n in b2r.walk(old_a) if n.k=="int")
            self.assertTrue(b2r.namespace_collision_needed(pkg))
            lowered,_=b2r.lower_strict_namespace(pkg,SimpleNamespace(src=["src"],ns="demo",ext={},shared={}),root)
            self.assertEqual(len(lowered.aliases),2)
            self.assertNotEqual(pkg["a.blood"][0][0].name,pkg["b.blood"][0][0].name)
            self.assertEqual(old_a[0].name,"Node")
            self.assertEqual(item_name(pkg["a.blood"][0][1]),"demo.a")
            self.assertIsNone(pkg["a.blood"][0][0].start)
            new_value=next(n for n in b2r.walk(pkg["a.blood"][0]) if n.k=="int")
            self.assertIs(old_value,new_value)
            self.assertTrue(unchanged_source_node(new_value,originals["a.blood"]))

    def test_legacy_test_only_namespace_dispatch_does_not_trigger_aliasing(self):
        with tempfile.TemporaryDirectory() as d:
            pkg=self.pkg(Path(d),{
                "a_tests.blood":"namespace demo\npriv fn helper()->u64 { 1 }",
                "b_tests.blood":"namespace demo.other\npriv fn helper()->u64 { 2 }",
            })
            self.assertFalse(b2r.namespace_collision_needed(pkg))

    def test_private_same_canonical_production_identity_is_detected(self):
        with tempfile.TemporaryDirectory() as d:
            pkg=self.pkg(Path(d),{
                "a.blood":"namespace demo\npriv fn helper()->u64 { 1 }",
                "b.blood":"namespace demo\npriv fn helper()->u64 { 2 }",
            })
            self.assertTrue(b2r.namespace_collision_needed(pkg))


if __name__=="__main__":unittest.main()
