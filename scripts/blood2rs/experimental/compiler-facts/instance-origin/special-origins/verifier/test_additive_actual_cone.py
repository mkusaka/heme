"""Exact actual additive Link/Calls cone plus explicit tamper controls.
No compiler or target execution and no claim outside-cone products unused.
"""
import argparse,copy,sys,unittest
from pathlib import Path
import verify_r3b_additive as a
b=a.b
class Controls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.report=b.decode(b.pinned(ARGS.raw,ARGS.raw_sha))
        cls.g=a.r.v.Gate(ARGS.validator_dir,ARGS.old_compiler_source)
        cls.inv,cls.links=cls.g.inventory(cls.report,ARGS.root)
        cls.selected={b.product(z):z for z in cls.report['instances']}
        cls.root=next(k for k,z in cls.selected.items() if z['caller']=='app.main')
        cls.leaf=next(k for k,z in cls.selected.items() if z['caller']=='app.One')
        cls.outside=next(k for k,z in cls.links.items() if k not in cls.selected and z['calls_status']=='ready' and z['calls']==[])
    def run_gate(self,report=None,links=None,selected=None):return a.exact_cone(self.report if report is None else report,self.links if links is None else links,self.selected if selected is None else selected)
    def test_actual_cone(self):
        x=self.run_gate()
        self.assertEqual(self.inv['actual_link_inventory_rows'],462);self.assertEqual(len(x['actual_ready_direct_call_closure']),2);self.assertEqual(x['actual_ready_direct_call_count'],1)
        self.assertEqual(x['distinct_global_link_products_outside_root_call_closure'],460)
        self.assertTrue(x['all_reachable_products_in_selected_scope'] and x['all_selected_products_reached_by_root_calls']);self.assertFalse(x['outside_products_unused_claimed'])
    def test_old_fixture_defid_not_reused(self):
        r=self.report|{'entry_lo':3}
        with self.assertRaisesRegex(ValueError,'entry product'):self.run_gate(report=r)
    def test_root_missing(self):
        s={k:z for k,z in self.selected.items() if k!=self.root}
        with self.assertRaisesRegex(ValueError,'entry product'):self.run_gate(selected=s)
    def test_child_missing(self):
        x={k:z for k,z in self.links.items() if k!=self.leaf}
        with self.assertRaisesRegex(ValueError,'child absent'):self.run_gate(links=x)
    def test_child_memo_not_guessed(self):
        x=copy.deepcopy(self.links);x[self.root]['calls'][0]['specialization']='0'*64
        with self.assertRaisesRegex(ValueError,'child absent'):self.run_gate(links=x)
    def test_unavailable_reached_calls(self):
        x=copy.deepcopy(self.links);x[self.leaf]['calls_status']='unavailable';x[self.leaf]['calls']=None
        with self.assertRaisesRegex(ValueError,'reachable Calls unavailable'):self.run_gate(links=x)
    def test_invalid_mask(self):
        x=copy.deepcopy(self.links);x[self.root]['calls'][0]['target_mask']=0
        with self.assertRaisesRegex(ValueError,'invalid mask'):self.run_gate(links=x)
    def test_extra_actual_reached_outside_selection_not_discarded(self):
        x=copy.deepcopy(self.links);q=self.outside;x[self.root]['calls'].append(dict(id_hi=q[0],id_lo=q[1],specialization=q[2],unit_id=q[3],target_mask=255))
        z=self.run_gate(links=x);self.assertFalse(z['all_reachable_products_in_selected_scope']);self.assertEqual(len(z['actual_unselected_reachable_products']),1)
    def test_extra_selected_outside_cone_not_promoted(self):
        z=self.run_gate(selected=self.selected|{self.outside:self.links[self.outside]});self.assertFalse(z['all_selected_products_reached_by_root_calls']);self.assertEqual(len(z['actual_selected_not_in_root_call_closure']),1)
    def test_actual_call_sha_mutation_refused_by_inventory(self):
        q=copy.deepcopy(self.report);root=next(z for z in q['link_products'] if b.product(z)==self.root);root['calls'][0]['target_mask']=1
        with self.assertRaisesRegex(ValueError,'Calls Pack SHA mismatch'):self.g.inventory(q,ARGS.root)
if __name__=='__main__':
    p=argparse.ArgumentParser()
    for n in ('raw','validator-dir','old-compiler-source','root'):p.add_argument('--'+n,type=Path,required=True)
    p.add_argument('--raw-sha',required=True);ARGS=p.parse_args()
    b.need(ARGS.raw_sha=='db55627412d80523ed57d3bbf67322aa8a4a33dd8f1be65c9c60e87401e185be','exact actual additive cone regression fixture differs')
    unittest.main(argv=[sys.argv[0]])
