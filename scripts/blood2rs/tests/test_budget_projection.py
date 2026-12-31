"""Independent synthetic projection-contract fixtures; no compiler execution."""
import copy
from hashlib import sha256
import sys
import unittest
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import bparse
from budget_projection import verify_source, ProjectionError, _decimal_u64

FILE='src/budget.blood'


def fixture(attributes,values,*,decl_type='fn'):
    # Synthetic native shape with explicit atom ranges. These unit fixtures
    # are not claims about what the pinned compiler accepts; real parser
    # reports have their own byte/hash replay gate.
    source=('namespace demo\n// 日本語\n'+attributes+'\n'+
            ('fn f()->u64 { 999 }\n' if decl_type=='fn' else 'const F: u64 = 999;\n')).encode()
    items,_=bparse.parse_src(source.decode(),strict=True)
    item=items[0]
    expr=[]
    args=[]
    offset=0
    for key,original,kind,text in values:
        b=original.encode()
        i=source.index(b,offset)
        expr.append(dict(id=len(expr),kind=kind,text=text,start=i,end=i+len(b)))
        args.append(dict(key=key,value=len(expr)-1))
        offset=i+len(b)
    if decl_type=='fn':
        # Independent body and unrelated literal in the source header/body.
        body=source.index(b'{')
        end=source.index(b'}')+1
        root=len(expr)
        expr.append(dict(id=root,kind='block',text='',start=body,end=end))
        at=source.index(b'999',body)
        expr.append(dict(id=len(expr),kind='lit',text='999',start=at,end=at+3))
    else:
        root=len(expr);at=source.index(b'999',offset)
        expr.append(dict(id=root,kind='lit',text='999',start=at,end=at+3))
    d=dict(id=0,kind=item.k,name=item.name,ns=item.ns,canonical='demo.'+item.name,
           start=item.start,end=item.end,root=root,attrs=[a[0] for a in item.attrs],
           budget_args=args)
    return source,dict(version=1,file=FILE,source_sha256=sha256(source).hexdigest(),
        source_bytes=len(source),declarations=[d],expressions=expr,types=[],patterns=[])


class BudgetProjectionTest(unittest.TestCase):
    def good(self):
        return fixture('@budget(max_heap_allocs: ((1_000)))',
                       [('max_heap_allocs','((1_000))','lit','1_000')])

    def result(self,source,syntax,**kw):
        return verify_source(FILE,source,syntax,**kw)

    def test_grouped_exact_literal_id_key_bytes(self):
        data,syntax=self.good()
        d=self.result(data,syntax)
        self.assertFalse(d['diagnostics'])
        r=d['receipts'][0]
        self.assertEqual(r['status'],'exact_projection')
        self.assertEqual(r['max_heap_allocs'],1000)
        self.assertEqual(r['actual_arena_rows'][0]['id'],0)
        a=r['budgets'][0]['args'][0]
        self.assertEqual(data[a['start']:a['end']],b'((1_000))')
        self.assertEqual(data[a['arg_start']:a['arg_end']],b'max_heap_allocs: ((1_000))')
        self.assertEqual(r['body_range'],(syntax['expressions'][1]['start'],syntax['expressions'][1]['end']))

    def test_legacy_candidates_not_projection_success(self):
        data,syntax=self.good()
        del syntax['declarations'][0]['budget_args']
        r=self.result(data,syntax)
        self.assertEqual(r['projection_counts'],{'missing_budget_projection':1})
        rec=r['receipts'][0]
        self.assertEqual(rec['candidate_arena_ids'],[[0]])
        self.assertEqual(rec['candidate_max_heap_allocs'],1000)
        self.assertNotIn('max_heap_allocs',rec)
        self.assertTrue(r['diagnostics'])

    def test_additive_wire_compatibility_requires_old_fields_identical(self):
        data,syntax=self.good()
        old=copy.deepcopy(syntax)
        del old['declarations'][0]['budget_args']
        r=self.result(data,syntax,previous=old)
        self.assertTrue(r['previous_projection_unchanged'])
        old['expressions'][0]['text']='2_000'
        with self.assertRaises(ProjectionError):
            self.result(data,syntax,previous=old)

    def test_unsupported_decl_unknown_positional_duplicate_preserved(self):
        cases=[
          ('@budget(max_steps: 9)',[('max_steps','9','lit','9')],'unsupported_budget_key'),
          ('@budget(max_heap_allocs = 0)',[('','max_heap_allocs = 0','assign','')],'unsupported_budget_key'),
          ('@budget(1)',[('','1','lit','1')],'unsupported_budget_key'),
          ('@budget(max_heap_allocs: 0, runtime: true)',[('max_heap_allocs','0','lit','0'),('runtime','true','lit','true')],'unsupported_budget_count_or_arity'),
          ('@budget(max_heap_allocs: 0, max_heap_allocs: 1)',[('max_heap_allocs','0','lit','0'),('max_heap_allocs','1','lit','1')],'unsupported_budget_count_or_arity'),
          ('@budget(max_heap_allocs: 0)\n@budget(max_heap_allocs: 1)',[('max_heap_allocs','0','lit','0'),('max_heap_allocs','1','lit','1')],'unsupported_budget_count_or_arity'),
          ('@budget()',[],'unsupported_budget_count_or_arity'),
        ]
        for attrs,args,expected in cases:
            with self.subTest(attrs=attrs):
                data,syntax=fixture(attrs,args)
                r=self.result(data,syntax)
                self.assertFalse(r['diagnostics'])
                self.assertEqual(r['receipts'][0]['policy'],expected)
                self.assertIsNone(r['receipts'][0]['max_heap_allocs'])
        d,s=fixture('@budget(max_heap_allocs: 0)',[('max_heap_allocs','0','lit','0')],decl_type='const')
        self.assertEqual(self.result(d,s)['receipts'][0]['policy'],'unsupported_declaration')

    def test_nonliteral_radix_suffix_signed_float_bool_string_overflow(self):
        for value,kind,text,policy in [
            ('MAX','path','','unsupported_nonliteral_budget'),
            ('(1+2)','binary','+','unsupported_nonliteral_budget'),
            ('- 1','lit','-1','unsupported_nondecimal_or_overflow_budget'),
            ('0x10','lit','0x10','unsupported_nondecimal_or_overflow_budget'),
            ('0u64','lit','0u64','unsupported_nondecimal_or_overflow_budget'),
            ('1.0','lit','1.0','unsupported_nondecimal_or_overflow_budget'),
            ('false','lit','false','unsupported_nondecimal_or_overflow_budget'),
            ('"0"','lit','"0"','unsupported_nondecimal_or_overflow_budget'),
            ('18446744073709551616','lit','18446744073709551616','unsupported_nondecimal_or_overflow_budget'),
        ]:
            with self.subTest(value=value):
                data,syntax=fixture('@budget(max_heap_allocs: '+value+')',
                                   [('max_heap_allocs',value,kind,text)])
                r=self.result(data,syntax)
                self.assertFalse(r['diagnostics'])
                self.assertEqual(r['receipts'][0]['policy'],policy)
                self.assertIsNone(r['receipts'][0]['max_heap_allocs'])

    def test_malformed_projection_refused(self):
        for mut,reason in [
           (lambda s:s['declarations'][0].update(budget_args=[]),'budget_argument_count_mismatch'),
           (lambda s:s['declarations'][0]['budget_args'][0].update(key='max_steps'),'invalid_budget_key_or_arena_id'),
           (lambda s:s['declarations'][0]['budget_args'][0].update(value=999),'invalid_budget_key_or_arena_id'),
           (lambda s:s['declarations'][0]['budget_args'][0].update(value=True),'invalid_budget_key_or_arena_id'),
           (lambda s:s['declarations'][0]['budget_args'][0].update(value=2),'budget_value_not_exact_original_expr'),
           (lambda s:s['expressions'][0].update(text='1000'),'budget_value_not_exact_original_expr'),
           (lambda s:s['declarations'][0].update(attrs=[]),'budget_owner_mismatch'),
           (lambda s:s['declarations'][0].update(root=0),'budget_header_body_identity_unproven'),
        ]:
            with self.subTest(reason=reason):
                data,syntax=self.good();mut(syntax)
                report=self.result(data,syntax)
                self.assertIn(reason,[d['status'] for d in report['diagnostics']])

    def test_duplicate_expr_id_or_span_not_one_link(self):
        data,syntax=self.good()
        syntax['expressions'].append(dict(syntax['expressions'][0],id=3))
        r=self.result(data,syntax)
        self.assertEqual(r['receipts'][0]['status'],'budget_value_not_exact_original_expr')
        data,syntax=self.good()
        syntax['expressions'][0]['id']=1
        with self.assertRaises(ProjectionError):
            self.result(data,syntax)

    def test_source_digest_utf8_and_decl_bounds_are_verified(self):
        data,syntax=self.good()
        with self.assertRaises(ProjectionError): self.result(data+b'\n',syntax)
        syntax['expressions'][0]['start']=data.index('日'.encode())+1
        with self.assertRaises(ProjectionError): self.result(data,syntax)

    def test_optional_empty_array_with_no_original_budget(self):
        data,syntax=fixture('@inline',[])
        self.assertFalse(self.result(data,syntax)['diagnostics'])
        del syntax['declarations'][0]['budget_args']
        self.assertFalse(self.result(data,syntax)['diagnostics'])
        syntax['declarations'][0]['budget_args']=[dict(key='max_heap_allocs',value=0)]
        self.assertEqual(self.result(data,syntax)['diagnostics'][0]['status'],'budget_owner_not_original')

    def test_decimal_matches_pinned_resolver_not_python_numeric_parser(self):
        for spelling,expected in [('0',0),('1_000',1000),('1__0',10),
                ('18446744073709551615',2**64-1),('9'*10000,None),('_1',None),('1_',None),
                ('١',None),('0x10',None),('0u64',None),('-1',None),('()',None)]:
            with self.subTest(spelling=spelling[:30]):
                self.assertEqual(_decimal_u64(spelling),expected)


if __name__=='__main__':
    unittest.main()
