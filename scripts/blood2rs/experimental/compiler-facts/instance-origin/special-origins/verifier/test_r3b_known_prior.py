"""Controls using actual immutable R1 fixture bytes plus explicit synthetic tampering.
No new R3b compiler run or proof is claimed by these tests.
"""
import argparse,copy,sys,unittest
from pathlib import Path
import verify_r3b_report as v
b=v.b
class Controls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.old=b.decode(b.pinned(ARGS.raw,ARGS.raw_sha));cls.scope=ARGS.scope
        cls.g=v.v.Gate(ARGS.validator_dir,ARGS.old_compiler_source)
        cls.sources=b.selected_sources(cls.old,ARGS.source_root);cls.why=v.known_reasons(ARGS.compiler_source)
        cls.row=next(r for r in cls.old['instances'] if r['status'] in ('checked_plain','checked_instance'))
        cls.old_suffix=v.pack.old_r1_suffix(cls.row,cls.g)
        cls.synthetic=cls.row|{k:None for k in v.source.R3B_EXTRA}
        cls.synthetic.update(r1_checked_unit_sha256=cls.row['checked_unit_sha256'],r1_checked_unit_bytes=cls.row['rev3_checked_unit_bytes']+cls.row['checked_unit_appended_bytes'],r1_checked_unit_appended_bytes=6,r1_checked_unit_appended_sha256=b.sha(b'\0'*6),checked_unit_appended_bytes=cls.row['checked_unit_appended_bytes']+6,checked_unit_appended_sha256=b.sha(cls.old_suffix+b'\0'*6),checked_unit_sha256=b.sha(b'test-only synthetic digest'))
        cls.p=cls.row['proof'] or cls.row['plain_proof'];cls.cfg=cls.g.v.digest_bytes(cls.p,'cfg')
    def check(self,x):return v.row_prefix(self.row,x,self.g,self.why)
    def test_actual_original_r1_pack_suffix(self):
        self.assertTrue(v.pack.old_r1_suffix(self.row,self.g)==self.old_suffix)
    def test_synthetic_empty_extension(self):
        self.assertTrue(self.check(self.synthetic)['new_r3b_suffix_exact_reconstructed'])
    def test_source_owner_mutation(self):
        n=copy.deepcopy(self.synthetic);n['capture_observation']['source_hi']+=1
        with self.assertRaises(ValueError):self.check(n)
    def test_origin_mutation(self):
        n=copy.deepcopy(self.synthetic);n['observed_origin']['kind']='lifted'
        with self.assertRaises(ValueError):self.check(n)
    def test_new_suffix_hash_mutation(self):
        n=copy.deepcopy(self.synthetic);n['r1_checked_unit_appended_sha256']='0'*64
        with self.assertRaises(ValueError):self.check(n)
    def test_actual_old_prefix_wrong(self):
        n=copy.deepcopy(self.synthetic);n['r1_checked_unit_sha256']='0'*64
        with self.assertRaises(ValueError):self.check(n)
    def test_actual_old_prefix_size_wrong(self):
        n=copy.deepcopy(self.synthetic);n['r1_checked_unit_bytes']+=1
        with self.assertRaises(ValueError):self.check(n)
    def test_actual_new_suffix_size_wrong(self):
        n=copy.deepcopy(self.synthetic);n['checked_unit_appended_bytes']+=1
        with self.assertRaises(ValueError):self.check(n)
    def test_actual_combined_hash_wrong(self):
        n=copy.deepcopy(self.synthetic);n['checked_unit_appended_sha256']='0'*64
        with self.assertRaises(ValueError):self.check(n)
    def test_ordinary_double_capture(self):
        n=copy.deepcopy(self.synthetic);n['layer_proof']={};n['layer_reason']='checked_layer_op'
        with self.assertRaises(ValueError):self.check(n)
    def test_ordinary_changed_status(self):
        n=copy.deepcopy(self.synthetic);n['status']='checked_layer_op';n['reason']='checked_layer_op'
        with self.assertRaises(ValueError):self.check(n)
    def test_ordinary_unknown_reason(self):
        n=copy.deepcopy(self.synthetic);n['special_reason']='invented'
        with self.assertRaises(ValueError):self.check(n)
    def test_cfg_decode_exact(self):
        g=v.wire.cfg_decode(self.cfg)
        self.assertEqual(g['packed_sha256'],self.p['cfg_sha256'])
        self.assertEqual(g['packed_span'],[0,len(self.cfg)])
    def test_cfg_trailing_byte(self):
        with self.assertRaises(ValueError):v.wire.cfg_decode(self.cfg+b'\0')
    def test_cfg_truncated_byte(self):
        with self.assertRaises(ValueError):v.wire.cfg_decode(self.cfg[:-1])
    def verify_graph(self,p,generated=False):
        return v.graph.verify_projection(p,self.row,self.sources[self.row['file']],self.g,phase=p['place_graph']['phase'],body=p['place_graph']['body'],generated=generated,authored_span=None if generated else (p['source_start'],p['source_end']))
    def test_cfg_projected_actual(self):
        cfg,e=self.verify_graph(self.p);self.assertTrue(e['complete_cfg_decoded_to_end'])
    def test_actual_projection_wrong_op(self):
        p=copy.deepcopy(self.p);p['operations'][0]['kind']='invented'
        with self.assertRaises(ValueError):self.verify_graph(p)
    def test_generated_with_authored_spans(self):
        with self.assertRaises(ValueError):self.verify_graph(self.p,generated=True)
    def test_parameters_duplicate(self):
        # synthetic Packed InputKey(Member{7,2},Parameter,None), empty value,
        # repeated exactly twice; no semantic report synthesized.
        u=self.g.v.vi
        item=b'\0'+u(7)+u(2)+bytes([7,0])+u(0)
        with self.assertRaisesRegex(ValueError,'duplicate'):v.wire.Wire(u(2)+item+item).parameters()
    def test_parameters_empty_and_trailing(self):
        self.assertEqual(v.wire.Wire(b'\0').parameters(),({},[]))
        with self.assertRaises(ValueError):v.wire.Wire(b'\0\0').parameters()
    def test_unknown_parameter_subject(self):
        with self.assertRaises(ValueError):v.wire.Wire(b'\1\5\0').parameters()
    def test_access_wrong_variant(self):
        with self.assertRaises(ValueError):v.wire.Wire(b'\1').impl_access()
    def test_form_missing_bucket(self):
        with self.assertRaises(ValueError):v.wire.form_envelope({'form':b'not a Form','slots':[]})
    def test_form_generated_primary_bad_trailer(self):
        # raw DefContent with a deliberately wrong GeneratedBatch length.
        raw=b'\x08\0\0\0\0GBT1\0'
        with self.assertRaises(ValueError):v.wire.generated_primary(raw)
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--scope',required=True);p.add_argument('--raw',type=Path,required=True);p.add_argument('--raw-sha',required=True)
    for n in ('source-root','validator-dir','old-compiler-source','compiler-source'):p.add_argument('--'+n,type=Path,required=True)
    ARGS=p.parse_args();unittest.main(argv=[sys.argv[0]])
