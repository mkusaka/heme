"""Actual derived marker/generated primary/Access graph proof tamper controls."""
import argparse,copy,sys,unittest
from pathlib import Path
import verify_r3b_report as v
b=v.b
class Controls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.raw=b.decode(b.pinned(ARGS.raw,ARGS.raw_sha));cls.g=v.v.Gate(ARGS.validator_dir,ARGS.old_compiler_source);sm=b.selected_sources(cls.raw,ARGS.root)
        nm=v.read_source_map(ARGS.normal,ARGS.normal_sha,ARGS.root);cls.contracts,_=v.read_normal(ARGS.normal,ARGS.normal_sha,nm)
        m=b.decode(b.pinned(ARGS.surface_manifest,ARGS.surface_manifest_sha));cls.surfaces,_=v.read_surfaces([(f,z['path'],z['sha256'])for f,z in m.items()],sm)
        cls.row=next(z for z in cls.raw['instances']if z['status']=='checked_derived_op');cls.p=cls.row['derived_proof'];cls.src=sm[cls.row['file']];cls.link=next(z for z in cls.raw['link_products']if b.product(z)==b.product(cls.row))
    def run_gate(self,p=None,row=None,contracts=None,surfaces=None):
        return v.special.derived(self.row if row is None else row,self.p if p is None else p,self.src,self.g,self.link,self.contracts if contracts is None else contracts,self.surfaces if surfaces is None else surfaces)
    def test_actual_derived_marker(self):
        x=self.run_gate();self.assertTrue(x['actual_marker_form']['marker_owner']);self.assertTrue(x['actual_graph']['complete_cfg_decoded_to_end']);self.assertTrue(x['actual_generated_primary']['method_body_id_compiler_projection_not_independent_def_decoder']);self.assertFalse(x['authored_body_span_inferred'])
    def test_trait_op_tamper(self):
        p=copy.deepcopy(self.p);p['trait_op']+=1
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_dense_op_tamper(self):
        p=copy.deepcopy(self.p);p['dense_op']+=1
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_generated_source_span_never_invented(self):
        p=copy.deepcopy(self.p);p['source_start']=1;p['source_end']=2
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_stub_raw_digest_mutation(self):
        p=copy.deepcopy(self.p);p['stub_form_hex']+='00'
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_stub_owner_other_subject(self):
        p=copy.deepcopy(self.p);p['attached_target']['name']='ui.Fake'
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_generated_raw_tamper(self):
        p=copy.deepcopy(self.p);p['generated_output_hex']+='00';p['generated_output_bytes']+=1;p['generated_output_sha256']=b.sha(bytes.fromhex(p['generated_output_hex']))
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_generated_primary_stem_tamper(self):
        p=copy.deepcopy(self.p);p['generated_def_stem']='0'*64
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_trait_contract_identity_mutation(self):
        p=copy.deepcopy(self.p);p['trait_path']['hops'][-1]['id_lo']+=1
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_access_selected_cfg_digest_tamper(self):
        p=copy.deepcopy(self.p);p['access_cfg_sha256']='0'*64
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_actual_graph_authored_span_invention(self):
        p=copy.deepcopy(self.p);p['graph']['operations'][0]['start']=1;p['graph']['operations'][0]['end']=2
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_generated_subject_raw_suffix_tamper(self):
        row=copy.deepcopy(self.row);row['derived_proof']['dense_op']+=1
        with self.assertRaises(ValueError):v.pack.new_suffix(row,self.g)
if __name__=='__main__':
    p=argparse.ArgumentParser()
    for n in ('raw','root','normal','surface-manifest','validator-dir','old-compiler-source'):p.add_argument('--'+n,type=Path,required=True)
    for n in ('raw-sha','normal-sha','surface-manifest-sha'):p.add_argument('--'+n,required=True)
    ARGS=p.parse_args();b.need(ARGS.raw_sha=='776793f21f76d0126bb8ea3c05b79094ee31d747151ff07150bbf87939207ed8','exact actual full regression raw differs')
    unittest.main(argv=[sys.argv[0]])
