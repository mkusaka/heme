"""Read-only actual Lifted parent/child/blank-key controls."""
import argparse,copy,sys,unittest
from pathlib import Path
import revalidate_r3b_lifted_key as x
r=x.r;b=r.b
class Controls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.raw=b.decode(b.pinned(ARGS.raw,ARGS.raw_sha));cls.g=r.v.Gate(ARGS.validator_dir,ARGS.old_compiler_source);cls.src=b.selected_sources(cls.raw,ARGS.root)
        sm=b.decode(b.pinned(ARGS.surface_manifest,ARGS.surface_manifest_sha));cls.surfaces,_=r.read_surfaces([(f,z['path'],z['sha256'])for f,z in sm.items()],cls.src)
        cls.rows={b.product(z):z for z in cls.raw['instances']};cls.links={b.product(z):z for z in cls.raw['link_products']}
        cls.row=next(z for z in cls.raw['instances']if z['status']=='checked_lifted');cls.p=cls.row['lifted_proof'];cls.link=cls.links[b.product(cls.row)]
        cls.source=x.source_pin(ARGS.compiler_source)
    def run_gate(self,p=None,row=None,rows=None,links=None,surfaces=None):
        return r.special.lifted(self.row if row is None else row,self.p if p is None else p,self.src[self.row['file']],self.g,self.link,self.rows if rows is None else rows,self.links if links is None else links,self.surfaces if surfaces is None else surfaces,common_gate=x.lifted_blank_common)
    def test_actual_lifted(self):
        q=self.run_gate();self.assertTrue(q['actual_child_request_memo_verified']);self.assertTrue(q['actual_callback_input_cfg_complete_decode']);self.assertFalse(q['request_env_tail_independently_decoded']);self.assertFalse(q['actual_graph']['generated_source_spans_inferred'])
    def test_original_strict_gate_unchanged(self):
        with self.assertRaisesRegex(ValueError,x.FIRST_REASON):r.special.lifted(self.row,self.p,self.src[self.row['file']],self.g,self.link,self.rows,self.links,self.surfaces)
    def test_blank_key_flag_mutation(self):
        p=copy.deepcopy(self.p);p['graph']['request_key']['is_plain']=False
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_capture_plain_key_flag_mutation(self):
        row=copy.deepcopy(self.row);row['capture_observation']['request_plain']=False
        with self.assertRaises(ValueError):self.run_gate(row=row)
    def test_missing_actual_request_memo(self):
        row=copy.deepcopy(self.row);row['specialization']=None
        with self.assertRaises(ValueError):self.run_gate(row=row)
    def test_plain_origin_relabel(self):
        row=copy.deepcopy(self.row);row['observed_origin']['kind']='plain'
        with self.assertRaises(ValueError):self.run_gate(row=row)
    def test_parent_source_hash_mutation(self):
        p=copy.deepcopy(self.p);p['parent_source_hash']='0'*64
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_parent_checked_unit_sha_mutation(self):
        p=copy.deepcopy(self.p);p['parent_checked_unit_sha256']='0'*64
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_parent_callback_cfg_hash_mutation(self):
        p=copy.deepcopy(self.p);p['parent_closure_cfg_sha256']='0'*64
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_callback_signature_mutation(self):
        p=copy.deepcopy(self.p);p['callback_sig_hash']='0'*64
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_unknown_child_request_memo(self):
        row=copy.deepcopy(self.row);row['specialization']='0'*64
        with self.assertRaises(ValueError):self.run_gate(row=row)
    def test_actual_parent_call_mask_mutation(self):
        p=copy.deepcopy(self.p);p['parent_call']['target_mask']=1
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_actual_parent_parameters_mutation(self):
        p=copy.deepcopy(self.p);p['parent_parameters_hex']+='00';p['parent_parameters_bytes']+=1;p['parent_parameters_sha256']=b.sha(bytes.fromhex(p['parent_parameters_hex']))
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_actual_callback_raw_digest_mutation(self):
        p=copy.deepcopy(self.p);p['request_parameter_sha256']='0'*64
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_generated_authored_span_mutation(self):
        p=copy.deepcopy(self.p);op=p['graph']['operations'][0];op['start']=1;op['end']=2
        with self.assertRaises(ValueError):self.run_gate(p=p)
    def test_unknown_parent_identity(self):
        p=copy.deepcopy(self.p);p['parent_unit_id']='0'*64
        with self.assertRaises(ValueError):self.run_gate(p=p)
if __name__=='__main__':
    p=argparse.ArgumentParser()
    for n in ('raw','root','surface-manifest','validator-dir','old-compiler-source','compiler-source'):p.add_argument('--'+n,type=Path,required=True)
    for n in ('raw-sha','surface-manifest-sha'):p.add_argument('--'+n,required=True)
    ARGS=p.parse_args();b.need(ARGS.raw_sha=='776793f21f76d0126bb8ea3c05b79094ee31d747151ff07150bbf87939207ed8','exact actual full regression raw differs')
    unittest.main(argv=[sys.argv[0]])
