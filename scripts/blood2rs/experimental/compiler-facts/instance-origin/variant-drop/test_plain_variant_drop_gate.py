import argparse,copy,sys,unittest
from pathlib import Path
import baseline_core as b
import plain_variant_drop_gate as v
SHA='65ccf60603f6c4cc44987465e0b8d9947b2dc7443056ddfce0c388d99040e7c9'
class Controls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        raw=b.decode(b.pinned(ARGS.raw,ARGS.raw_sha));x=next(r for r in raw['instances'] if r['id_hi']==7 and r['id_lo']==12603);p=x['plain_proof'];cls.g=p['place_graph'];cls.o=p['ownership'];cls.ops=p['operations'];cls.wire=b.load_old_validator(ARGS.validator_dir).place_validator
    def run_gate(self,g=None,o=None,ops=None):return v.drop_only_paths(self.g if g is None else g,self.o if o is None else o,self.ops if ops is None else ops,self.wire)
    def test_actual_pairs(self):
        ids,rec=self.run_gate();self.assertEqual(ids,{'paths':{43,44,45},'places':{45,46,47}});self.assertEqual([r['actual_drops'] for r in rec],[[{'place':i,'at':'entry:45'}] for i in (45,46,47)])
    def test_lost_drop(self):
        o=copy.deepcopy(self.o);o['drops']=[x for x in o['drops'] if x['place']!=45]
        with self.assertRaisesRegex(ValueError,'lacks actual drop'):self.run_gate(o=o)
    def test_duplicate_drop(self):
        o=copy.deepcopy(self.o);o['drops'].append({'place':45,'at':'entry:45'})
        with self.assertRaisesRegex(ValueError,'duplicate detached'):self.run_gate(o=o)
    def test_bad_drop_point(self):
        o=copy.deepcopy(self.o);o['drops'].append({'place':45,'at':'entry:999999'})
        with self.assertRaises(ValueError):self.run_gate(o=o)
    def test_parent_ref(self):
        g=copy.deepcopy(self.g);g['paths'][0]['up']=43
        with self.assertRaisesRegex(ValueError,'parent'):self.run_gate(g=g)
    def test_use_ref(self):
        g=copy.deepcopy(self.g);g['uses'][0]['place']=45
        with self.assertRaisesRegex(ValueError,'source op'):self.run_gate(g=g)
    def test_transfer_ref(self):
        g=copy.deepcopy(self.g);g['transfers'][0]['target_place']=45
        with self.assertRaisesRegex(ValueError,'source op'):self.run_gate(g=g)
    def test_loan_ref(self):
        o=copy.deepcopy(self.o);o['loans'].append({'holder':45,'lenders':[]})
        with self.assertRaisesRegex(ValueError,'loan'):self.run_gate(o=o)
    def test_wrong_pair(self):
        g=copy.deepcopy(self.g);g['places'][45]['path_id']=44
        with self.assertRaises(ValueError):self.run_gate(g=g)
    def test_unsupported_element(self):
        g=copy.deepcopy(self.g);g['paths'][43]['steps'][0]['kind']='element'
        with self.assertRaises(ValueError):self.run_gate(g=g)
    def test_noncomplete(self):
        g=copy.deepcopy(self.g);g['facts_complete']=False
        with self.assertRaises(ValueError):self.run_gate(g=g)
    def test_wrong_phase(self):
        g=copy.deepcopy(self.g);g['phase']='instance_checked'
        with self.assertRaises(ValueError):self.run_gate(g=g)
if __name__=='__main__':
    ap=argparse.ArgumentParser(description='Replay twelve source-backed variant-drop controls on the exact actual archived expanded raw graph')
    ap.add_argument('--raw',type=Path,required=True);ap.add_argument('--raw-sha',required=True);ap.add_argument('--validator-dir',type=Path,required=True)
    ARGS=ap.parse_args();b.need(ARGS.raw_sha==SHA,'this actual regression fixture SHA differs')
    unittest.main(argv=[sys.argv[0]])
