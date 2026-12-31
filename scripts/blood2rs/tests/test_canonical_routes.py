"""Check actual emitter-route identity requirements against synthetic facts contracts."""
import json
from pathlib import Path
import sys
import unittest
from types import SimpleNamespace

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import bparse
from checked_facts import FactsError
from canonical_routes import CanonicalRoutes
from namespace_plan import Key
from namespace_binding import _nodes
import test_namespace_binding as fixtures


class CanonicalRouteTests(unittest.TestCase):
    def setUp(self):
        self.f=fixtures.BindingTest()
        self.f.setUp()
        self.addCleanup(self.f.doCleanups)

    def routes(self,report):
        b=self.f.load(report)
        routes=CanonicalRoutes(b,self.f.paths,self.f.items)
        choice=b.facts.choose("left.blood",self.f.call,self.f.caller)
        self.assertIsNotNone(choice)
        return routes,choice

    def test_direct_route_requires_exact_original_decl_not_same_spelling(self):
        f=self.f
        routes,choice=self.routes(f.make_report())
        original=next(it for it in f.items["left.blood"] if it.k=="fn" and it.name=="f")
        wrong=next(it for it in f.items["right.blood"] if it.k=="fn" and it.name=="f")
        routes.direct("left.blood",f.call,f.caller,"demo.f",choice,original)
        self.assertEqual(len(routes.used),1)
        for node,caller,callee,target in [
            (f.call,f.caller,"demo.f",wrong),(f.call,"demo.other","demo.f",original),
            (f.call,f.caller,"other.f",original),(bparse.N("call"),f.caller,"demo.f",original),
        ]:
            with self.assertRaises(FactsError):
                routes.direct("left.blood",node,caller,callee,choice,target)
        routes.reset_usage()
        output=f.root/"routes.json";routes.finish(output)
        audit=json.loads(output.read_bytes())
        self.assertEqual(audit["used_canonical_routes"],0)
        self.assertGreaterEqual(audit["available_exact_call_bindings"],1)

    def test_trait_route_requires_exact_owner_member_and_index(self):
        f=self.f
        f.item=next(x for x in f.items["left.blood"] if getattr(x,"name",None)=="invoke")
        f.call=next(n for n in _nodes(f.item) if n.k=="call")
        f.caller="demo.invoke"
        routes,choice=self.routes(f.make_report(kind="trait_op",target=Key("trait","demo.T"),
                                               member=1,callee="demo.T.second"))
        owner=next(it for it in f.items["left.blood"] if it.k=="trait")
        routes.trait("left.blood",f.call,f.caller,"demo.T.second",choice,owner,owner.fns[1],1)
        self.assertEqual(len(routes.used),1)
        for method,member in ((owner.fns[0],1),(owner.fns[1],0)):
            with self.assertRaises(FactsError):
                routes.trait("left.blood",f.call,f.caller,"demo.T.second",choice,owner,method,member)


if __name__=="__main__":unittest.main()
