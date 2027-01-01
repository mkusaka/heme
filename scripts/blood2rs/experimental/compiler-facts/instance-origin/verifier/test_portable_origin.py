"""Synthetic wire and exact-inventory controls, no compiler or fixtures needed."""
import copy,unittest
from pathlib import Path
import baseline_core as b
import exact_facts_offsets as f
import verify_expanded as e
import origin_gate as v

class FactsWire(unittest.TestCase):
    def setUp(self):
        # Synthetic FactsSig in pinned declaration order. reads and the real
        # ownership vector span intentionally share identical four bytes.
        self.sig=(bytes(4)+b'\x01\x01\x00\x00'+b'\x01\x00'+b'\x01\x00'+
                  b'\x01\x01\x00'+b'\x01\x00'+b'\x01\x00'+b'\x00'+
                  b'\x01\x00'+b'\x00'+b'\x00'+b'\x00'+b'\x00'+b'\x00'+b'\x00')
        self.raw=self.sig+b'\x01\x01\x00\x00'+b'\x00\x00\x00\x01'
        self.g={'facts_complete':True,'use_count':1,'uses':[{'release':'copy'}],'place_count':1,'block_count':1,'op_count':1}
        self.ownership={'loans':[],'drops':[]}
    def verify(self,raw=None,g=None,o=None):return f.verify_facts(self.g if g is None else g,self.ownership if o is None else o,self.raw if raw is None else raw)
    def test_exact_offset(self):
        p=self.verify();self.assertEqual(p['ownership_span'],[len(self.sig),len(self.sig)+4]);self.assertEqual(p['equal_fragment_offsets_observed'],[4,len(self.sig)]);self.assertEqual(p['field_spans']['sig.reads'],[4,8]);self.assertEqual(p['facts_bytes'],len(self.raw))
    def test_prior_fragment_not_real_release(self):
        a=bytearray(self.raw);a[len(self.sig)+1]=0
        with self.assertRaisesRegex(ValueError,'release projection differs'):self.verify(bytes(a))
    def test_trailing(self):
        with self.assertRaisesRegex(ValueError,'trailing'):self.verify(self.raw+b'\0')
    def test_truncation(self):
        for i in range(len(self.raw)):
            with self.subTest(i=i),self.assertRaises(ValueError):self.verify(self.raw[:i])
    def test_noncanonical_varint(self):
        with self.assertRaisesRegex(ValueError,'noncanonical'):self.verify(self.sig+b'\x81\x00'+self.raw[len(self.sig)+1:])
    def test_false_complete(self):
        with self.assertRaisesRegex(ValueError,'complete false'):self.verify(self.raw[:-1]+b'\0')
    def test_projection_release(self):
        g=copy.deepcopy(self.g);g['uses'][0]['release']='read'
        with self.assertRaisesRegex(ValueError,'release projection differs'):self.verify(g=g)
    def test_projection_loans(self):
        o={'loans':[{'holder':0,'lenders':[0],'kind':'view','starts':'before:0','ends':[]}],'drops':[]}
        with self.assertRaisesRegex(ValueError,'loans projection differs'):self.verify(o=o)
    def test_projection_drops(self):
        with self.assertRaisesRegex(ValueError,'drops projection differs'):self.verify(o={'loans':[],'drops':[{'place':0,'at':'after:0'}]})
    def test_invalid_enum(self):
        a=bytearray(self.raw);a[len(self.sig)+1]=4
        with self.assertRaisesRegex(ValueError,'unknown packed enum'):self.verify(bytes(a))
    def test_duplicate_json(self):
        with self.assertRaises(ValueError):b.decode(b'{"a":1,"a":2}')
    def test_strict_scalar(self):self.assertNotEqual(b.canonical(True),b.canonical(1))
    def test_nonfinite_json(self):
        with self.assertRaises(ValueError):b.decode(b'{"a":NaN}')

class ExactInventory(unittest.TestCase):
    def setUp(self):
        self.root=Path('/original/root');self.newroot=Path('/fresh/root');self.sources={'f.blood':'a'*64}
        r={k:None for k in v.LINK_FIELDS};r.update(row_index=0,id_hi=1,id_lo=2,specialization=None,unit_id='1'*64,
            link_unit_kind='symbol',link_unit_hash='2'*64,selected_source_def=False,source_file='/original/root/f.blood',source_origin='local',
            source_pkg='a',source_ns='app',source_label='f',owner='app.f',calls_status='ready',calls=[],calls_sha256='3'*64)
        self.old={'link_products':[r]};self.new=copy.deepcopy(self.old);self.new['link_products'][0].update(source_file='/fresh/root/f.blood',selected_source_def=True)
    def validate(self):return e.whole_inventory(self.old,self.new,self.root,self.newroot,self.sources)
    def test_exact_prefix(self):self.assertEqual(self.validate()['all_ordered_full_inventory_rows_exact'],1)
    def test_source_origin(self):
        self.new['link_products'][0]['source_origin']='mounted'
        with self.assertRaises(ValueError):self.validate()
    def test_call_digest(self):
        self.new['link_products'][0]['calls_sha256']='4'*64
        with self.assertRaises(ValueError):self.validate()
    def test_new_outside(self):
        self.new['link_products'][0]['source_file']='/elsewhere/f.blood'
        with self.assertRaises(ValueError):self.validate()
    def test_unknown_source(self):
        self.new['link_products'][0]['source_file']='/fresh/root/no.blood'
        with self.assertRaises(ValueError):self.validate()
    def test_no_partial(self):
        self.new['link_products']=[]
        with self.assertRaises(ValueError):self.validate()
if __name__=='__main__':unittest.main()
