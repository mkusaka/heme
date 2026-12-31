"""Declared package graph and namespace grouping are independent of host execution."""
import sys
from pathlib import Path
import unittest
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import b2r
from package_graph import graph_plan,check_graph_report
from target_closure import TargetError


class PackageGraphTests(unittest.TestCase):
    def setUp(self):
        self.files={
            "workspace.blood":b'Workspace { toolchain:"0.0.28", members:["libs/*"] }',
            "libs/dep/package.blood":b'Package { name:"plugin", caps:[] }',
            "libs/host/package.blood":b'Package { name:"plugin.host", caps:[], deps:[Dep{name:"plugin"}] }',
            "libs/dep/base.blood":b'namespace plugin\npub fn a()->u64 { 1 }',
            "libs/host/main.blood":b'namespace plugin.host\npub fn b()->u64 { plugin.a() }'
        }

    def test_graph_and_longest_prefix(self):
        graph,plan=graph_plan(self.files,"plugin.host")
        self.assertEqual(list(plan),["plugin","plugin.host"])
        self.assertEqual(plan["plugin.host"]["dependencies"],["plugin"])
        saved=b2r.CONF
        try:
            b2r.CONF=b2r.Conf("pkg","libs/host","plugin.host",
                               {"plugin":"dep","plugin.host.tools":"tools"})
            w=b2r.World.__new__(b2r.World)
            w.ext={"plugin":[],"plugin.host.tools":[]};w.user=set()
            w.stdt={};w.struct={};w.enum={};w.used=set();w.svcs=set()
            self.assertTrue(b2r.own_path(["plugin","host","Item"]))
            self.assertEqual(w.tkey(["plugin","host","Item"]),"Item")
            self.assertEqual(w.tkey(["plugin","Item"]),"plugin.Item")
            self.assertEqual(w.tkey(["plugin","host","tools","Item"]),"plugin.host.tools.Item")
            self.assertEqual(w.rpath("plugin.host.tools.f"),"tools::f")
        finally:b2r.CONF=saved

    def test_check_requires_entire_staged_package_set(self):
        _,plan=graph_plan(self.files,"plugin.host")
        valid={"ok":True,"diagnostics":[],"packages":["plugin","plugin.host"],"bindings":"a"*64}
        check_graph_report(valid,plan)
        for bad in (dict(packages=["plugin.host"]),dict(packages=["plugin","plugin.host","extra"]),
                    dict(packages=["plugin","plugin.host","plugin.host"]),dict(diagnostics=["x"]),
                    dict(bindings=""),dict(ok=False)):
            with self.subTest(bad=bad):
                with self.assertRaises(TargetError):check_graph_report(dict(valid,**bad),plan)

    def test_graph_refuses_unmatched_or_overlapping_stages(self):
        for path,data in (
            ("workspace.blood",self.files["workspace.blood"].replace(b"0.0.28",b"0.0.27")),
            ("libs/dep/nested/package.blood",b'Package { name:"nested", caps:[] }'),
            ("libs/dep/package.blood",b'Package { name:"plugin", caps:[], platform:[] }'),
            ("libs/dep/package.blood",b'Package { name:"plugin", caps:[.Network] }'),
            ("libs/host/package.blood",b'Package {name:"plugin.host", caps:[], deps:[Dep{name:"plugin", link:[]}] }'),
        ):
            with self.subTest(path=path,data=data),self.assertRaises(TargetError):
                graph_plan({**self.files,path:data},"plugin.host")

    def test_host_and_capability_refused(self):
        for suffix in (b', entry:"plugin.main"', b', ffi:.Some{}'):
            files=dict(self.files)
            files["libs/dep/package.blood"]=b'Package { name:"plugin", caps:[]'+suffix+b'}'
            with self.assertRaises(TargetError):graph_plan(files,"plugin.host")


if __name__=="__main__":unittest.main()
