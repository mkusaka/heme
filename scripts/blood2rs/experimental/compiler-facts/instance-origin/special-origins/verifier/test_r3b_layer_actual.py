"""One actual R3b pure written-layer proof plus negative tamper controls."""
import argparse,copy,sys,unittest
from pathlib import Path
import verify_r3b_report as v
b=v.b
class Controls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.raw=b.decode(b.pinned(ARGS.raw,ARGS.raw_sha));cls.g=v.v.Gate(ARGS.validator_dir,ARGS.old_compiler_source)
        sm=b.selected_sources(cls.raw,ARGS.root);cls.src=sm['provide.blood'];cls.contracts,_=v.read_normal(ARGS.normal,ARGS.normal_sha,sm);cls.surfaces,_=v.read_surfaces([('provide.blood',str(ARGS.syntax),ARGS.syntax_sha)],sm)
        cls.row=next(z for z in cls.raw['instances'] if z['status']=='checked_layer_op')
        cls.link=next(z for z in cls.raw['link_products'] if b.product(z)==b.product(cls.row))
        cls.p=cls.row['layer_proof']
    def run_gate(self,p=None,row=None,link=None,contracts=None,surfaces=None):
        return v.special.layer(self.row if row is None else row,self.p if p is None else p,self.src,self.g,self.link if link is None else link,self.contracts if contracts is None else contracts,self.surfaces if surfaces is None else surfaces)
    def test_actual_provider(self):
        x=self.run_gate();self.assertTrue(x['actual_graph']['complete_cfg_decoded_to_end']);self.assertEqual(x['actual_literal']['literal_u64_bits'],1);self.assertEqual(x['actual_access_route']['actual_access_bytes'],196)
    def test_actual_special_suffix(self):
        z=v.pack.new_suffix(self.row,self.g)
        self.assertTrue(z);self.assertEqual(len(z),self.row['r1_checked_unit_appended_bytes'])
    def test_literal_bits_mutation(self):
        p=copy.deepcopy(self.p);p['literal_return']['bits']=7
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_source_member_span_mutation(self):
        p=copy.deepcopy(self.p);p['source_start']+=1
        with self.assertRaisesRegex(ValueError,'member identity/span'):self.run_gate(p=p)
    def test_actual_access_raw_mutation(self):
        p=copy.deepcopy(self.p);p['access_checked_unit_hex']='00'+p['access_checked_unit_hex'][2:]
        if self.p['access_checked_unit_hex'].startswith('00'):p['access_checked_unit_hex']='01'+p['access_checked_unit_hex'][2:]
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_actual_access_wrong_digest(self):
        p=copy.deepcopy(self.p);p['access_checked_unit_sha256']='0'*64
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_actual_packed_cfg_mutation(self):
        p=copy.deepcopy(self.p);p['cfg_hex']+='00';p['cfg_sha256']=b.sha(bytes.fromhex(p['cfg_hex']))
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_actual_effect_claim_mutation(self):
        p=copy.deepcopy(self.p);p['effects']['host_reach']=1
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_provider_service_path_mutation(self):
        p=copy.deepcopy(self.p);p['service_path']['hops'][0]['name']='app.Fake'
        with self.assertRaisesRegex(ValueError,'prior Contract'):self.run_gate(p=p)
    def test_written_route_mutation(self):
        p=copy.deepcopy(self.p);p['source_member']=1
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_actual_call_list_mutation(self):
        p=copy.deepcopy(self.p);root=next(z for z in self.raw['instances']if z['caller']=='app.main');p['calls']=[{'id_hi':root['id_hi'],'id_lo':root['id_lo'],'unit_id':root['unit_id'],'specialization':root['specialization'],'target_mask':255}]
        with self.assertRaisesRegex(ValueError,'Link Calls differ'):self.run_gate(p=p)
    def test_actual_unknown_service_capability(self):
        p=copy.deepcopy(self.p);p['service_path']['hops'][0]['capability']=1
        cs=copy.deepcopy(self.contracts);cs[(self.row['id_hi'],self.row['id_lo'])]['services'][0]['hops'][0]['capability']=1
        with self.assertRaisesRegex(ValueError,'not actual local ordinary service'):self.run_gate(p=p,contracts=cs)
    def test_suffix_route_tamper(self):
        row=copy.deepcopy(self.row);row['layer_proof']['source_body']+=1
        with self.assertRaisesRegex(ValueError,'new special Option suffix'):v.pack.new_suffix(row,self.g)
if __name__=='__main__':
    p=argparse.ArgumentParser()
    for n in ('raw','root','normal','syntax','validator-dir','old-compiler-source'):p.add_argument('--'+n,type=Path,required=True)
    for n in ('raw-sha','normal-sha','syntax-sha'):p.add_argument('--'+n,required=True)
    ARGS=p.parse_args();b.need(ARGS.raw_sha=='298988462744917d71cbaed8f0cd6a742948795414c6ed75f133e9eec95c4b72','exact actual provider test fixture bytes differ')
    unittest.main(argv=[sys.argv[0]])
