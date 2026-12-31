"""Canonical binding and Rust identifier planning tests; no external compiler."""
from dataclasses import replace
from pathlib import Path
import sys
import unittest
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))

import bparse
from namespace_plan import (
    NamespacePlan, Unit, Context, Key, CheckedBinding, Anchor, PlanError,
    path, rust_ident, is_rust_ident,
)


def unit(file, text):
    return Unit.parse(file,text.encode())


def plan(*texts, reserved=()):
    return NamespacePlan((unit(f'src/u{i}.blood',s) for i,s in enumerate(texts)),reserved=reserved)


def sample():
    return plan('''
namespace ui
enum Ink { Red, Blue }
struct Tape {}
fn Tape.run(t: Tape) {}
const Ink.Zero: u32 = 0
priv fn put(x: u32) -> u32 { x }
fn get(t: Tape) { Tape.run(t) }
trait Paint { fn put(t: Self); }
namespace other
fn one() {}
''','''
namespace ui.slab
struct Ink {}
struct Tape {}
fn Tape.run(t: Tape) {}
priv fn put(x: u32) -> u32 { x }
fn get(t: Tape) { Tape.run(t) }
''','''
namespace unrelated
fn f() {}
''')


class NamespaceTest(unittest.TestCase):
    def test_six_kind_tables_and_owner_paths_are_distinct(self):
        p=sample()
        root={k:s for k,s in p.symbols.items() if s.owner is None}
        self.assertEqual(len({s.rust_ident for s in root.values()}),len(root))
        for ns in ('ui','ui.slab'):
            t=p.symbols[Key('type',ns+'.Tape')]
            run=p.symbols[Key('method',ns+'.Tape.run')]
            self.assertEqual(run.owner,t.key)
            self.assertEqual(run.rust_path,t.rust_ident+'::run')
        self.assertEqual(p.symbols[Key('value','ui.Ink.Zero')].owner,Key('type','ui.Ink'))
        self.assertEqual(p.symbols[Key('method','ui.Paint.put')].rust_path,'Paint::put')
        self.assertEqual(p.symbols[Key('value','unrelated.f')].rust_ident,'f')
        self.assertNotEqual(p.symbols[Key('type','ui.Tape')].rust_ident,p.symbols[Key('type','ui.slab.Tape')].rust_ident)

    def test_ambiguous_short_never_chosen_even_if_only_one_global_candidate(self):
        p=sample()
        a,b,c=(p.context(Key('value',n)) for n in ('ui.get','ui.slab.get','unrelated.f'))
        self.assertEqual(p.lookup('type','Tape',a,bound_names=()).symbol.key,Key('type','ui.Tape'))
        self.assertEqual(p.lookup('type','Tape',b,bound_names=()).symbol.key,Key('type','ui.slab.Tape'))
        self.assertEqual(p.lookup('type','Tape',c,bound_names=()).status,'compiler_required')
        self.assertEqual(p.lookup('type','ui.Tape',c,bound_names=()).symbol.key,Key('type','ui.Tape'))
        self.assertFalse(p.lookup('value','get',c,bound_names=()).resolved)
        self.assertFalse(p.lookup('type','wrong.Tape',a,bound_names=()).resolved)
        self.assertFalse(p.lookup('trait','Paint',c,bound_names=()).resolved)
        self.assertFalse(p.lookup('type','Paint',a,bound_names=()).resolved)
        self.assertEqual(p.lookup('type','Tape',a).status,'scope_required')
        self.assertEqual(p.lookup('type','ui.Tape',a,bound_names=('ui',)).status,'local_binding')
        self.assertEqual(p.lookup('type','Tape',a,bound_names=('Tape',)).status,'local_binding')
        self.assertEqual(p.lookup('method','Tape.run',a,bound_names=()).symbol.key,Key('method','ui.Tape.run'))
        self.assertFalse(p.lookup('value','Tape.run',a,bound_names=()).resolved)
        self.assertFalse(p.lookup('method','Tape.run',a,bound_names=('Tape',)).resolved)

    def test_private_file_scope_and_canonical_compiler_identity(self):
        p=plan('namespace ui\npriv fn f(){}\nfn a(){}',
               'namespace ui\npriv fn f(){}\nfn b(){}',
               'namespace ui\nfn f(){}\nfn c(){}')
        c,pub=p.context(Key('value','ui.c')),Key('value','ui.f')
        keys=[Key('value','ui.f',f'src/u{i}.blood') for i in (0,1)]
        first,second=(p.context(Key('value','ui.'+n)) for n in ('a','b'))
        self.assertEqual(p.lookup('value','f',first,bound_names=()).symbol.key,keys[0])
        self.assertEqual(p.lookup('value','ui.f',second,bound_names=()).symbol.key,keys[1])
        self.assertEqual(p.lookup('value','f',c,bound_names=()).symbol.key,pub)
        self.assertEqual(p.checked(CheckedBinding('value','ui.f'),first).status,'ambiguous_checked_target')
        self.assertEqual(p.checked(CheckedBinding('value','ui.f',private_file=''),first).symbol.key,pub)
        self.assertEqual(p.checked(CheckedBinding('value','ui.f',private_file=keys[0].private_file),first).symbol.key,keys[0])
        self.assertFalse(p.checked(CheckedBinding('value','ui.f',private_file=keys[1].private_file),first).resolved)
        self.assertEqual(len({p.symbols[k].rust_path for k in (*keys,pub)}),3)
        q=plan('namespace ui\npriv fn f(){}\nfn a(){}','namespace ui\nfn b(){}')
        a,b=(q.context(Key('value','ui.'+n)) for n in ('a','b'))
        self.assertFalse(q.lookup('value','f',b,bound_names=()).resolved)
        self.assertEqual(q.checked(CheckedBinding('value','ui.f'),a).status,'private_identity_required')

    def test_associated_receiver_requires_real_binding_and_correct_owner(self):
        p=sample()
        ctx=p.context(Key('value','unrelated.f'))
        owner=Key('type','ui.Tape')
        self.assertFalse(p.method(owner,'run',ctx).resolved)
        wrong=CheckedBinding('method','ui.slab.Tape.run')
        self.assertEqual(p.method(owner,'run',ctx,evidence=wrong).status,'checked_owner_mismatch')
        right=CheckedBinding('method','ui.Tape.run')
        self.assertEqual(p.method(owner,'run',ctx,evidence=right).symbol.key,Key('method','ui.Tape.run'))
        self.assertFalse(p.checked(CheckedBinding('value','ui.Tape.run'),ctx).resolved)
        self.assertFalse(p.checked(CheckedBinding('method','run'),ctx).resolved)
        self.assertFalse(p.checked(CheckedBinding('method','unrelated.Tape.run'),ctx).resolved)
        with self.assertRaises(PlanError): p.method(owner,'Tape.run',ctx,evidence=right)

    def test_absolute_names_and_binding_namespace_no_parent_walk(self):
        p=plan('namespace spec\nstruct A {}\nstruct std.T {}\n'
               'namespace spec.other\nstruct T {}\nfn spec.f() {}\nfn g() {}',
               'namespace global\nfn x() {}\nnamespace root\nnamespace root.deep\nfn y() {}')
        c=p.context(Key('value','spec.f'))
        self.assertEqual(c.lexical,'spec.other')
        self.assertEqual(p.lookup('type','T',c,bound_names=()).symbol.key,Key('type','spec.other.T'))
        self.assertEqual(p.lookup('type','A',c,bound_names=()).symbol.key,Key('type','spec.A'))
        g=p.context(Key('value','spec.other.g'))
        self.assertFalse(p.lookup('type','A',g,bound_names=()).resolved)
        self.assertEqual(p.lookup('type','std.T',g,bound_names=()).symbol.key,Key('type','std.T'))
        with self.assertRaises(PlanError):
            p.lookup('type','A',replace(g,file='unknown.blood'),bound_names=())
        with self.assertRaises(PlanError):
            p.lookup('type','A',replace(g,lexical='spec'),bound_names=())

    def test_lowercase_companions_and_explicit_cross_namespace(self):
        p=plan('namespace pkg\nfn foo.before() {}\nstruct foo {}\nfn foo.after() {}\n'
               'struct foo.Bar {}\nfn foo.Bar.make() {}\nfn ext.make() {}\nfn Upper.make() {}',
               'namespace pkg\nfn foo.sibling() {}')
        for full in ('pkg.foo.before','pkg.foo.after','pkg.foo.Bar.make'):
            self.assertIn(Key('method',full),p.symbols)
        self.assertIn(Key('value','ext.make'),p.symbols)
        self.assertIn(Key('value','pkg.Upper.make'),p.symbols)
        # lowercase companion tag is per file, not any type in the project
        self.assertIn(Key('value','foo.sibling'),p.symbols)
        ctx=p.context(Key('method','pkg.foo.before'))
        self.assertEqual(p.lookup('method','foo.after',ctx,bound_names=()).symbol.key,Key('method','pkg.foo.after'))

    def test_service_generated_module_handle_and_sanitization_same_pool(self):
        p=plan('namespace p\nservice DataOps { fn get() -> u32; }\n'
               'extern service ForeignIo { fn get() -> u32 = "get"; }\nfn data_ops() {}\nconst DATA_OPS: u32=0\n'
               'fn foreign_io() {}\nfn r#type() {}\nfn type_() {}\nfn aè() {}\nfn a_ue8_() {}\n'
               'trait Kind { fn r#type(); fn type_(); }', reserved=('existing',))
        roots=[s for s in p.symbols.values() if s.owner is None]
        emitted=[n for s in roots for _,n in s.emitted_names]
        self.assertEqual(len(emitted),len(set(emitted)))
        self.assertTrue(all(is_rust_ident(n) for n in emitted))
        s=p.symbols[Key('service','p.DataOps')]
        self.assertEqual(s.rust_ident,s.ident_for('trait'))
        self.assertNotEqual(s.ident_for('module'),'data_ops')
        self.assertNotEqual(s.ident_for('handle'),'DATA_OPS')
        ext=p.symbols[Key('service','p.ForeignIo')]
        self.assertIsNone(ext.ident_for('trait'))
        self.assertEqual(ext.rust_ident,ext.ident_for('module'))
        for owner in (s,ext):
            m=p.symbols[Key('method',owner.key.full+'.get')]
            self.assertEqual(m.rust_path,owner.ident_for('module')+'::get')
        self.assertNotEqual(p.symbols[Key('value','p.type')].rust_ident,p.symbols[Key('value','p.type_')].rust_ident)
        self.assertNotEqual(p.symbols[Key('value','p.aè')].rust_ident,p.symbols[Key('value','p.a_ue8_')].rust_ident)
        self.assertNotEqual(p.symbols[Key('method','p.Kind.type')].rust_ident,
                            p.symbols[Key('method','p.Kind.type_')].rust_ident)

    def test_allocation_is_order_independent_and_keeps_nonconflicting_spelling(self):
        a=unit('a.blood','namespace a\nstruct T {}\nstruct a__T {}\nfn normal() {}')
        b=unit('b.blood','namespace b\nstruct T {}\nstruct b__T {}\nfn reserved_fn() {}')
        c=unit('c.blood','namespace c\nfn another() {}')
        def names(us):
            q=NamespacePlan(us,reserved=('reserved_fn',))
            return {k:s.rust_path for k,s in q.symbols.items()}
        allocated=names((a,b,c))
        self.assertEqual(allocated,names((c,b,a)))
        self.assertEqual(allocated,names((b,a,c)))
        self.assertEqual(allocated[Key('value','a.normal')],'normal')
        self.assertEqual(allocated[Key('type','a.a__T')],'a__T')
        self.assertNotEqual(allocated[Key('type','a.T')],'a__T')
        self.assertNotEqual(allocated[Key('value','b.reserved_fn')],'reserved_fn')

    def test_immutable_original_anchors_and_digest_bound_checked_target(self):
        src='// 検証\r\nnamespace p\r\n@inline\r\nfn id(x: u64) -> u64 { x }\r\n'
        data=src.encode()
        items,_=bparse.parse_src(src,strict=True)
        before=repr([vars(n) for n in items])
        q=NamespacePlan((Unit.from_items('src/a.blood',data,items),))
        self.assertEqual(before,repr([vars(n) for n in items]))
        n=items[0]
        s=q.by_decl('src/a.blood',n.start,n.end)
        self.assertEqual(data[n.start:n.end].decode(),src[src.index('@'):].rstrip('\r\n'))
        self.assertEqual(s.key,Key('value','p.id'))
        ctx=q.context(s.key)
        self.assertEqual(q.checked(CheckedBinding('value','p.id',s.declaration.anchor),ctx).symbol,s)
        self.assertFalse(q.checked(CheckedBinding('value','p.id',
            replace(s.declaration.anchor,source_sha256='0'*64)),ctx).resolved)
        self.assertFalse(q.checked(CheckedBinding('value','p.id',
            replace(s.declaration.anchor,start=0)),ctx).resolved)
        self.assertIsNone(q.by_decl('src/a.blood',n.start+1,n.end))
        with self.assertRaises(PlanError): Unit.from_items('src/a.blood',data,[bparse.N('fn',name='bad',ns='p')])

    def test_variant_owner_is_explicit_and_shares_rust_member_allocation(self):
        p=plan('namespace ui\nenum Ink { Text, r#type, type_ }\nfn Ink.type_() {}\nfn f() {}',
               'namespace ui.slab\nenum Ink { Text }\nfn f() {}')
        a,b=(p.context(Key('value',n)) for n in ('ui.f','ui.slab.f'))
        for ctx,ns in ((a,'ui'),(b,'ui.slab')):
            k=Key('variant',ns+'.Ink.Text')
            v=p.symbols[k]
            self.assertEqual(p.lookup('variant','Ink.Text',ctx,bound_names=()).symbol.key,k)
            self.assertEqual(v.owner,Key('type',ns+'.Ink'))
            self.assertEqual(v.rust_path,p.symbols[v.owner].rust_ident+'::Text')
            self.assertFalse(p.lookup('variant','Text',ctx,bound_names=()).resolved)
            self.assertFalse(p.lookup('type','Ink.Text',ctx,bound_names=()).resolved)
        ink=Key('type','ui.Ink')
        m=[s for s in p.symbols.values() if s.owner==ink]
        self.assertEqual(len({s.rust_ident for s in m}),len(m))
        self.assertFalse(p.method(ink,'Text',a,evidence=CheckedBinding('method','ui.Ink.Text')).resolved)
        self.assertEqual(p.lookup('variant','ui.Ink.Text',b,bound_names=()).symbol.key,Key('variant','ui.Ink.Text'))

    def test_impl_and_layer_slots_are_not_inherent_methods(self):
        p=plan('namespace p\ntrait C { fn go(v: Self); }\nstruct S {}\n'
               'impl C for S { fn go(v: S) {} }\n'
               'service Io { fn get(); }\nlayer Host: Io { fn get() {} }\nfn f() {}')
        self.assertEqual(len(p.impl_requests),1)
        self.assertEqual(p.impl_requests[0].compiler_caller,'p.C_for_S')
        self.assertEqual(p.layer_members[0][0],Key('layer','p.Host'))
        self.assertNotIn(Key('method','p.S.go'),p.symbols)
        self.assertNotIn(Key('method','p.Host.get'),p.symbols)
        self.assertIn(Key('method','p.C.go'),p.symbols)
        self.assertIn(Key('method','p.Io.get'),p.symbols)
        ctx=p.context(Key('value','p.f'))
        self.assertFalse(p.method(Key('type','p.S'),'go',ctx).resolved)
        self.assertEqual(p.method(Key('trait','p.C'),'go',ctx,evidence=CheckedBinding('method','p.C.go')).symbol.key,Key('method','p.C.go'))

    def test_member_private_marker_after_attributes(self):
        p=plan('namespace p\nservice Io { @inline\npriv fn get() {} }\nfn f() {}',
               'namespace p\nfn g() {}')
        k=Key('method','p.Io.get','src/u0.blood')
        self.assertIn(k,p.symbols)
        f=p.context(Key('value','p.f'));g=p.context(Key('value','p.g'))
        self.assertTrue(p.lookup('method','Io.get',f,bound_names=()).resolved)
        self.assertFalse(p.lookup('method','Io.get',g,bound_names=()).resolved)

    def test_fail_closed_on_duplicate_blood_bindings_and_invalid_keys(self):
        for fragments in (('namespace p\nfn f(){}\nfn f(){}',),
                          ('namespace p\nfn r#type() {}\nfn type() {}',),
                          ('namespace p\nstruct T {}','namespace p\nstruct T {}')):
            with self.subTest(fragments=fragments),self.assertRaises(PlanError):
                plan(*fragments)
        with self.assertRaises(PlanError):
            NamespacePlan((unit('a.blood','fn f(){}'),unit('a.blood','fn g(){}')))
        with self.assertRaises(PlanError): unit('../a.blood','fn f(){}')
        with self.assertRaises(PlanError): Key('type','r#type')
        with self.assertRaises(PlanError): Key('type','x..y')
        self.assertEqual(path('r#type.x'),'type.x')
        self.assertEqual(rust_ident('type'),'type_')


if __name__=='__main__':
    unittest.main()
