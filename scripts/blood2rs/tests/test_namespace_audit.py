"""Small namespace inventory CLI tests. No application execution."""
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))

from namespace_audit import inventory, selected_files
from namespace_plan import PlanError


class NamespaceAudit(unittest.TestCase):
    def test_selected_batch_and_lexical_hint_not_same_as_checked_binding(self):
        with TemporaryDirectory() as tmp:
            root=Path(tmp)
            src=root/'src';src.mkdir()
            (src/'a.blood').write_text('namespace a\nenum E { V }\nfn make() -> E { E.V }\nfn E.get(e: E) -> u64 { 1 }')
            (src/'b.blood').write_text('namespace b\nenum E { V }\nfn make() -> E { E.V }\nfn E.get(e: E) -> u64 { 2 }')
            (src/'c.blood').write_text('namespace c\nfn run(e: a.E) -> u64 { e.get() }\n'
                                       'fn from_other() -> b.E { b.E.V }\nfn shadow(E: u64) -> u64 { E }')
            (src/'bad_tests.blood').write_text('this is deliberately not parsed')
            (src/'package.blood').write_text('not a source')
            excluded=['src/*_tests.blood']
            data=inventory(root,['src/*.blood'],excluded)
            self.assertEqual(data['files'],3)
            self.assertEqual(sorted(c['preferred'] for c in data['collisions']),['E','make'])
            alloc=data['allocations']
            self.assertEqual(len(alloc),data['symbols'])
            self.assertEqual(len({r['rust_path'] for r in alloc}),len(alloc))
            self.assertEqual(data['categories']['variant'],2)
            refs=data['reference_audit']
            self.assertEqual(refs['potential_receiver_occurrences'],1)
            self.assertTrue(all(r['requires_compiler'] for v in refs['counts'] for r in v['sample']))
            hints=[r for group in refs['counts'] for r in group['sample'] if group['kind']=='path' and r['written']=='b.E.V']
            self.assertEqual(hints[0]['hint']['space'],'variant')
            self.assertEqual(hints[0]['hint']['full'],'b.E.V')
            self.assertTrue(any(v['status']=='local_or_generic_shadow_possible' for v in refs['counts']))
            self.assertTrue(all(not r['exact_span'] for v in refs['counts'] if v['kind']=='type' for r in v['sample']))
            tool=Path(__file__).resolve().parents[1]/'namespace_audit.py'
            r=subprocess.run([sys.executable,'-B',str(tool),'--root',str(root),
                              '--exclude',excluded[0],'src/*.blood'],capture_output=True,check=True)
            self.assertEqual(json.loads(r.stdout),data)

    def test_input_scope_fails_closed(self):
        with TemporaryDirectory() as tmp:
            root=Path(tmp)
            (root/'a.blood').write_text('namespace p\nfn f() {}')
            with self.assertRaises(PlanError):selected_files(root,['../*.blood'],[])
            with self.assertRaises(PlanError):selected_files(root,['*.blood'],['*.blood'])
            (root/'link.blood').symlink_to(root/'a.blood')
            with self.assertRaises(PlanError):selected_files(root,['*.blood'],[])


if __name__=='__main__':
    unittest.main()
