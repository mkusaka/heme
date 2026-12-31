"""Fail-closed namespace bridge tests, using only original Blood parser ASTs."""
from pathlib import Path
import sys
import unittest
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))

import bparse
from namespace_plan import Key, is_rust_ident
from namespace_lower import SourceInput, LoweringError, lower_package, _same, _nodes


def record(i,s):
    return SourceInput(f'src/u{i}.blood',s.encode(),bparse.parse_src(s,strict=True)[0])


A='''namespace a
@derive(Copy)
pub struct Cell { x: u64 }
pub enum Ink { Left, Right }
pub fn make(x: u64) -> Cell { Cell { x } }
pub fn Cell.get(c: Cell) -> u64 { c.x }
pub fn color() -> Ink { Ink.Left }
pub fn choose(i: Ink) -> u64 { match i { Ink.Left => 1, Ink.Right => 2 } }
pub const ZERO: u64 = 0
'''
B='''namespace b
@derive(Copy)
pub struct Cell { y: u64 }
pub enum Ink { Left, Right }
pub fn make(y: u64) -> Cell { Cell { y } }
pub fn Cell.get(c: Cell) -> u64 { c.y }
pub fn color() -> Ink { Ink.Right }
pub fn choose(i: Ink) -> u64 { match i { Ink.Left => 10, Ink.Right => 20 } }
pub const ZERO: u64 = 1
'''
C='''// 日本語
namespace app
pub fn f() -> u64 {
 let x: a.Cell = a.make(3)
 let y: b.Cell = b.make(4)
 a.Cell.get(x) + b.Cell.get(y) + a.choose(a.Ink.Left) + b.choose(b.Ink.Right) + a.ZERO + b.ZERO
}
pub fn stable(x: u64) -> u64 { x + 1 }
'''


class Bridge(unittest.TestCase):
    def test_nominal_value_constructor_variant_pattern_and_canonical_provenance(self):
        records=[record(i,s) for i,s in enumerate((A,B,C))]
        saved=[bparse.parse_src(r.source.decode(),strict=True)[0] for r in records]
        out=lower_package(records)
        self.assertEqual(len(out.aliases),12)
        for k,v in out.aliases.items():
            self.assertTrue(is_rust_ident(v))
            if k.space=='type':self.assertTrue(v[0].isupper())
        self.assertEqual(len(set(out.aliases.values())),12)
        for r,original in zip(records,saved):
            self.assertTrue(_same(original,r.items))
        for ns,i in (('a',0),('b',1)):
            items=out.items[records[i].file]
            cell=out.aliases[Key('type',ns+'.Cell')]
            ink=out.aliases[Key('type',ns+'.Ink')]
            self.assertEqual(items[0].name,cell)
            self.assertEqual(items[0].original_full,ns+'.Cell')
            self.assertEqual(items[0].original_name,'Cell')
            self.assertEqual(items[0].original_span,(saved[i][0].start,saved[i][0].end))
            self.assertEqual(items[0].original_source_sha256,out.plan.files[records[i].file])
            self.assertEqual(items[0].canonical_key,Key('type',ns+'.Cell'))
            self.assertIsNone(bparse.fact_span(items[0]))
            self.assertEqual(items[2].name,out.aliases[Key('value',ns+'.make')])
            self.assertEqual(items[2].ret[1],cell)
            self.assertEqual(items[2].body.stmts[0].e.name.v,cell)
            self.assertEqual(items[3].name,cell+'.get')
            self.assertEqual(items[3].params[0].ty[1],cell)
            self.assertEqual(items[4].ret[1],ink)
            color=items[4].body.stmts[0].e
            self.assertEqual(color.e.v,ink)
            self.assertEqual(items[5].params[0].ty[1],ink)
            for arm in items[5].body.stmts[0].e.arms if hasattr(items[5].body.stmts[0].e,'arms') else items[5].body.stmts[0].e.a:
                self.assertEqual(arm.pat.name[0],ink)
            self.assertEqual(items[6].name,out.aliases[Key('value',ns+'.ZERO')])
        app=out.items[records[2].file]
        self.assertEqual(app[0].original_full,'app.f')
        self.assertEqual(app[0].body.stmts[0].ty[1],out.aliases[Key('type','a.Cell')])
        self.assertEqual(app[0].body.stmts[1].ty[1],out.aliases[Key('type','b.Cell')])
        self.assertIs(app[1],records[2].items[1])
        for e in out.events:
            self.assertEqual(e.source_sha256,out.plan.files[e.file])
            self.assertEqual(e.definition_sha256,out.plan.files[e.definition_file])
            self.assertIsNotNone(out.plan.by_decl(e.definition_file,e.definition_start,e.definition_end))
            self.assertLess(e.start,e.end)
        self.assertTrue(any(e.binding==Key('method','a.Cell.get') and e.proof=='exact_lexical_path' for e in out.events))
        self.assertTrue(any(e.binding==Key('variant','b.Ink.Right') and e.proof=='exact_lexical_pattern' for e in out.events))
        self.assertTrue(any(e.proof=='exact_lexical_type' and not e.exact_span for e in out.events))

    def test_unchanged_subtrees_keep_identity_and_changed_ranges_are_invalid(self):
        q=[record(0,A),record(1,B),record(2,C)]
        out=lower_package(q)
        orig_nodes={id(n):n for r in q for n in _nodes(r.items)}
        copied=0;shared=0
        for items in out.items.values():
            for n in _nodes(items):
                if id(n) in orig_nodes:
                    self.assertIs(n,orig_nodes[id(n)])
                    shared+=1
                else:
                    self.assertIsNone(bparse.fact_span(n))
                    copied+=1
        self.assertGreater(copied,20)
        self.assertGreater(shared,20)
        self.assertIs(out.items[q[0].file][0].fields[0],q[0].items[0].fields[0])

    def test_allocation_reserves_existing_idents_and_is_deterministic(self):
        q=[record(0,A),record(1,B),record(2,C+'\nfn named(B2rType_a__Cell: u64) -> u64 { B2rType_a__Cell }')]
        out=lower_package(q,reserved=(name for name in ('b2r_value_b__make',)))
        self.assertNotEqual(out.aliases[Key('type','a.Cell')],'B2rType_a__Cell')
        self.assertNotEqual(out.aliases[Key('value','b.make')],'b2r_value_b__make')
        rev=lower_package(list(reversed(q)),reserved=('b2r_value_b__make',))
        self.assertEqual(out.aliases,rev.aliases)
        self.assertEqual(out.events,rev.events)

    def test_private_root_collision_uses_exact_file_not_name_fallback(self):
        a=record(0,'namespace a\npriv fn f() -> u64 { 1 }\nfn g() -> u64 { f() }')
        b=record(1,'namespace a\npriv fn f() -> u64 { 2 }\nfn h() -> u64 { f() }')
        p=lower_package([a,b])
        k0=Key('value','a.f',a.file);k1=Key('value','a.f',b.file)
        self.assertNotEqual(p.aliases[k0],p.aliases[k1])
        self.assertEqual(p.items[a.file][1].body.stmts[0].e.f.v,p.aliases[k0])
        self.assertEqual(p.items[b.file][1].body.stmts[0].e.f.v,p.aliases[k1])
        wrong=record(2,'namespace a\nfn other()->u64 { f() }')
        with self.assertRaisesRegex(LoweringError,'no unique canonical proof'):
            lower_package([a,b,wrong])

    def test_definitely_bound_local_is_never_global(self):
        q=[record(0,A),record(1,B),
           record(2,'namespace app\nfn local(make: u64) -> u64 { make }')]
        out=lower_package(q)
        self.assertIs(out.items[q[2].file][0],q[2].items[0])
        self.assertEqual(out.items[q[2].file][0].body.stmts[0].e.v,'make')
        self.assertFalse(any(e.file==q[2].file for e in out.events))

    def test_unrelated_package_passthrough_no_false_claim(self):
        r=record(0,'namespace a\ntrait A { fn get(x: Self) -> u64; }')
        out=lower_package([r])
        self.assertIs(out.items[r.file],r.items)
        self.assertFalse(out.aliases)
        self.assertFalse(out.events)

    def test_refuse_no_suffix_and_no_unproved_dispatch(self):
        cases=[
            ('namespace app\nfn bad() -> Cell { Cell { x: 1 } }','no unique canonical proof'),
            ('namespace app\nfn bad() -> fake.Cell { fake.Cell { x: 1 } }','no unique canonical proof'),
            ('namespace app\nfn bad(x: a.Cell) -> u64 { x.get() }','receiver call'),
            ('namespace app\nfn bad() -> u64 { a.make(1).get() }','computed callee'),
            ('namespace app\nfn bad() -> a.Ink { .Left }','implicit variant owner'),
            ('namespace app\nfn bad(i:a.Ink) -> u64 { let j = i; match j {.Left => 1, _ => 2} }','implicit variant pattern owner'),
            ('namespace app\nfn bad() -> a.Cell { .{ x: 1 } }','implicit constructor'),
            ('namespace app\nfn bad() -> u64 { let make = 0; make }','local/generic scope'),
            ('namespace app\nfn bad<Cell>(x: Cell) -> Cell { a.make<Cell>(1) }','generic specialization'),
            ('namespace app\nfn bad<Cell>() -> u64 { Cell.get() }','generic owner'),
            ('namespace app\ntype Wrap = a.Cell','unsupported declaration'),
            ('namespace app\ntrait C { fn get(x: Self); }','unsupported declaration'),
            ('namespace app\nfn bad() -> str { std.meta.type_name<a.Cell>() }','generic specialization'),
            ('namespace app\nfn bad(x:a.Cell) -> str { "value $x" }','implicit Show'),
            ('namespace app\nfn bad(x:a.Cell) -> str { std.Show.show(x) }','reflection or ABI'),
        ]
        for text,error in cases:
            with self.subTest(text=text):
                q=[record(0,A),record(1,B),record(2,text)]
                originals=[bparse.parse_src(r.source.decode(),strict=True)[0] for r in q]
                with self.assertRaisesRegex(LoweringError,error):
                    lower_package(q)
                self.assertTrue(all(_same(a,r.items) for a,r in zip(originals,q)))

    def test_typed_parameter_shorthand_match_variants(self):
        outer='''namespace q
        @derive(Copy) enum Kind { Empty, One { value: u64 }, Pair(u64,u64) }
        fn read(v: Kind) -> u64 { match v { .Empty => 0, .One {value} => value, .Pair(a,b) => a+b } }
        '''
        inner='''namespace q.sub
        @derive(Copy) enum Kind { Empty, One { value: f32 }, Pair(f32,f32) }
        fn sample(v: Kind) -> f32 { match v { .Empty => 0.0, .One {value} => value, .Pair(a,b) => a+b } }
        '''
        q=[record(0,outer),record(1,inner)]
        out=lower_package(q)
        for r,full in zip(q,('q.Kind','q.sub.Kind')):
            pkey=Key('type',full);alias=out.aliases[pkey]
            fn=r.items[1]
            lowered=out.items[r.file][1]
            self.assertEqual(lowered.params[0].ty[1],alias)
            self.assertIs(lowered.body.stmts[0].e.e,fn.body.stmts[0].e.e)
            for arm,orig in zip(lowered.body.stmts[0].e.arms,fn.body.stmts[0].e.arms):
                self.assertEqual(arm.pat.name,[alias,orig.pat.name[0]])
                self.assertIsNone(bparse.fact_span(arm.pat))
            events=[e for e in out.events if e.file==r.file and e.proof=='exact_typed_parameter_pattern']
            self.assertEqual(len(events),3)
            for e in events:
                self.assertEqual(e.parameter_witness.owner,pkey)
                self.assertEqual(e.parameter_witness.parameter,'v')
                self.assertEqual(e.parameter_witness.declared_type,'Kind')
                self.assertEqual((e.parameter_witness.start,e.parameter_witness.end),
                                 (fn.params[0].start,fn.params[0].end))
                self.assertEqual(e.parameter_witness.source_sha256,out.plan.files[r.file])

    def test_shorthand_pattern_requires_exact_shape_and_no_shadow(self):
        template='namespace q\nenum Kind { Empty, One { value: u64 }, Pair(u64,u64) }\n'
        sibling=record(1,'namespace q.sub\nenum Kind { Empty, One { value: f32 }, Pair(f32,f32) }')
        cases=(
            ('fn f(v: Kind) -> u64 { match v { .One {wrong} => wrong, _ => 0 } }','pattern shape'),
            ('fn f(v: Kind) -> u64 { match v { .One {} => 1, _ => 0 } }','pattern shape'),
            ('fn f(v: Kind) -> u64 { match v { .Empty(1) => 1, _ => 0 } }','pattern shape'),
            ('fn f(v: Kind) -> u64 { match v { .Pair(x) => x, _ => 0 } }','pattern shape'),
            ('fn f(v: Kind) -> u64 { match v { .Absent => 1, _ => 0 } }','no unique visible variant'),
            ('fn f(v: Kind) -> u64 { let v = 0; match v { .Empty => 1, _ => 0 } }','implicit variant pattern owner'),
            ('fn f(v: Kind) -> u64 { match v { .One {value: v} => v, .Empty => 1, _ => 0 } }','implicit variant pattern owner'),
            ('fn f(v: Kind) -> u64 { match v { .Pair(.Empty,b) => b, _ => 0 } }','implicit variant pattern owner'),
        )
        for text,error in cases:
            with self.subTest(text=text),self.assertRaisesRegex(LoweringError,error):
                lower_package([record(0,template+text),sibling])

    def test_known_structural_derives_and_explicit_show_label_contract(self):
        q=[record(0,'namespace outer\n@derive(Eq, std.Hash, Copy) enum Ink { Red, Code { n:u64 } }'),
           record(1,'namespace inner\n@derive(std.Eq, Copy) struct Ink { w:f32 }')]
        out=lower_package(q)
        self.assertTrue(out.aliases)
        self.assertTrue(all(e.required_show_label is None for e in out.events))
        q=[record(0,'namespace outer\n@derive(Eq, std.Hash, Show, Copy) enum Ink { Red, Code { n:u64 } }'),
           record(1,'namespace inner\n@derive(std.Eq, std.Show, Copy) struct Ink { w:f32 }')]
        with self.assertRaisesRegex(LoweringError,'name-bearing or unsupported attribute'):
            lower_package(q)
        out=lower_package(q,preserve_show_names=True)
        for r,ns in zip(q,('outer','inner')):
            item=out.items[r.file][0]
            self.assertEqual(item.required_show_label,'Ink')
            self.assertEqual(item.original_name,'Ink')
            self.assertNotEqual(item.name,'Ink')
            event=next(e for e in out.events if e.binding==Key('type',ns+'.Ink'))
            self.assertEqual(event.required_show_label,'Ink')
        for attr in ('@derive(Show, std.Name)','@derive(Show, abi.C)','@derive(Show, Clone)','@derive(custom.Show)'):
            with self.subTest(attr=attr),self.assertRaisesRegex(LoweringError,'name-bearing or unsupported attribute'):
                lower_package([record(0,'namespace outer\n'+attr+'\nenum Ink { Red }'),q[1]],
                              preserve_show_names=True)
        with self.assertRaises(LoweringError):
            lower_package(q,preserve_show_names='yes')

    def test_refuse_unproven_derives_and_external_binding(self):
        for attr in ('@derive(Show)','@derive(std.Name)','@derive(std.Json)','@derive(abi.C)','@std.Json(foo: true)','@repr(C)'):
            with self.subTest(attr=attr),self.assertRaisesRegex(LoweringError,'name-bearing or unsupported attribute'):
                lower_package([record(0,A.replace('@derive(Copy)',attr)),record(1,B)])
        q=[record(0,'namespace a\nfn run() -> u64 = @intrinsic("run")'),
           record(1,'namespace b\nfn run() -> u64 { 1 }')]
        with self.assertRaisesRegex(LoweringError,'external/intrinsic'):
            lower_package(q)

    def test_no_collision_pass_through_must_still_match_original_source(self):
        r=record(0,'namespace a\nfn original() {}')
        r.items[0].name='other'
        with self.assertRaisesRegex(LoweringError,'AST no longer matches original'):
            lower_package([r])

    def test_mutated_source_ast_refused_before_interpreting_as_original(self):
        q=[record(0,A),record(1,B)]
        x=q[0].items[2].body.stmts[0].e
        x.name.v='unexpected'
        with self.assertRaisesRegex(LoweringError,'AST no longer matches original'):
            lower_package(q)


if __name__=='__main__':
    unittest.main()
