"""Input that a reader of Blood gets wrong without noticing."""
import os,sys,unittest
sys.path.insert(0,os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import bparse as b
def body(src): return b.parse_src('namespace x\nfn f() { '+src+' }\n')[0][0].body.stmts
class Parser(unittest.TestCase):
    def test_floats_keep_value_and_type(self):
        for src,v,suf in(('1.5','1.5',None),('1e-3','1e-3',None),('2.5f32','2.5','f32'),('3f64','3','f64'),('6.02e23f64','6.02e23','f64')):
            e=body('let a = '+src)[0].e;self.assertEqual((e.k,e.v,e.suf),('float',v,suf))
        e=body('t.0')[0].e;self.assertEqual((e.k,e.name),('dot','0'))
    def test_integers(self):
        for src,v,suf in(('0o170000','0o170000',None),('0x4000i16','0x4000','i16'),('0xffu8','0xff','u8'),('7u64','7','u64')):
            e=body('let a = '+src)[0].e;self.assertEqual((e.k,e.v,e.suf),('int',v,suf))
    def test_a_variable_named_scope_before_a_block(self):
        e=body('if x == scope { y() }')[0].e;self.assertEqual((e.k,e.c.b.v,len(e.b.stmts)),('if','scope',1))
    def test_a_payload_pattern_before_a_block(self):
        e=body('if r is .Error { err } { y() }')[0].e;self.assertEqual((e.c.pat.fields,len(e.b.stmts)),([('err',None)],1))
    def test_a_payload_pattern_at_the_end_of_a_line(self):
        e=body('if r is .Pair { left, right }\n && left { y() }')[0].e;self.assertEqual((e.c.op,e.c.a.pat.fields,len(e.b.stmts)),('&&',[('left',None),('right',None)],1))
    def test_an_argument_that_moves_a_variant(self):
        for src in('g(move .None)','g(move.x)'): a=body(src)[0].e.args[0];self.assertEqual(a.mode,'move' if ' ' in src else '')
    def test_overflow_kinds_are_told_apart(self):
        its=b.parse_src('namespace x\n@overflow(wrap)\nfn a() {}\n@overflow(trap)\nfn b() {}\n')[0];self.assertEqual([i.attrs[0] for i in its],[('overflow','wrap'),('overflow','trap')])
    def test_an_unknown_attribute_stops(self):
        with self.assertRaises(b.SyntaxErr): b.parse_src('namespace x\n@novel\nfn a() {}\n')
    def test_field_attributes_keep_their_arguments(self):
        f=b.parse_src('namespace x\nstruct A { @cli.Command(short: "c", last_wins: true) count: bool }\n')[0][0].fields[0]
        self.assertEqual([(x.name,x.e.k) for x in f.attrs[0].args],[('short','str'),('last_wins','bool')])
if __name__=='__main__': unittest.main()
