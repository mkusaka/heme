"""Synthetic witness contract tests; actual compiler evidence has a separate replay."""
import copy
from dataclasses import asdict, replace
from hashlib import sha256
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import bparse
from checked_facts import FactsError, workspace_digest
from namespace_binding import NamespaceBindings, ReportInput, _nodes
from namespace_plan import Key, NamespacePlan, Unit, PIN


class BindingTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.left = 'src/left.blood'
        self.right = 'src/right.blood'
        self.text = {
            self.left: '''namespace demo
// 日本語の説明
priv fn f(x: u32) -> u32 { x }
fn run() -> u32 { f(2u32) }
trait T { fn first(x: Self) -> u32; fn second(x: Self) -> u32; }
struct S {}
fn invoke(x: S) -> u32 { T.second(x) }
fn run_sib() -> u32 { sibling(2u32) }
fn run_qual() -> u32 { demo.sibling(2u32) }
'''.encode(),
            self.right: b'namespace demo\npriv fn f(x: u32) -> u32 { x }\npriv fn sibling(x:u32)->u32{x}\nnamespace other\npriv fn sibling(x:u32)->u32{x}\nfn f(x: u32)->u32 { x }\nfn g(x:u32)->u32{x}\n'
        }
        self.paths = {'left.blood':self.left,'right.blood':self.right}
        self.items = {}
        units = []
        for emitter, file in self.paths.items():
            target = self.root/file
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(self.text[file])
            tree, _ = bparse.parse_src(self.text[file].decode(), strict=True)
            self.items[emitter] = tree
            units.append(Unit.from_items(file,self.text[file],tree))
        self.plan = NamespacePlan(units)
        self.patch = self.root/'synthetic.patch'
        self.patch.write_bytes(b'synthetic patch identity (unit test only)')
        self.exporter = self.root/'synthetic-exporter'
        self.exporter.write_bytes(b'synthetic exporter identity (never executed)')
        self.report_file = self.root/'report.json'
        self.item = next(x for x in self.items['left.blood'] if getattr(x,'name',None)=='run')
        self.call = next(n for n in _nodes(self.item) if n.k=='call')
        self.caller = 'demo.run'
        self.target = Key('value','demo.f',self.left)

    def make_report(self, *, kind='slot', target=None, member=None, callee=None):
        target = target or self.target
        s = self.plan.symbols[target]
        anchor = s.declaration.anchor
        a,b = bparse.fact_span(self.call)
        row = dict(file=self.left,start=a,end=b,caller=self.caller,body=self.caller+'#cfg',
            kind='call',status='exact',phase='typed',ty='u32',expr_id=7,op=3,
            callee=callee or target.full,definition=target.full,callee_kind=kind,
            slot=0,member=member,trait_name=target.full if kind=='trait_op' else None,
            intrinsic=None)
        value = dict(row,kind='expression_value',op=None,value_id=1,value_body=0)
        for field in ('callee','definition','callee_kind','slot','member','trait_name','intrinsic'):
            value.pop(field)
        da,db = self.item.start,self.item.end
        reference_start = anchor.start
        if target == self.target:
            reference_start = self.text[self.left].index(b'//')
        return dict(version=1,schema=2,compiler_sha=PIN,source_file=self.left,
            source_sha256=sha256(self.text[self.left]).hexdigest(),
            workspace_sha256=workspace_digest(self.root),
            adapter_patch_sha256=sha256(self.patch.read_bytes()).hexdigest(),
            exporter_sha256=sha256(self.exporter.read_bytes()).hexdigest(),
            expressions=[row,dict(row,phase='checked'),value],calls=[],bodies=[],
            declarations=[dict(caller=self.caller,body=self.caller+'#cfg',kind='fn',
                file=self.left,start=da,end=db,phase=p) for p in ('typed','checked')],
            references=[dict(caller=self.caller,name=target.full,kind=s.declaration.kind,
                file=anchor.file,start=reference_start,end=anchor.end,
                status='item_anchor',provenance='typed_slot',slot=0)])

    def load(self, report, *, expected_sha=None, items=None, plan=None, allow=False):
        data = json.dumps(report,sort_keys=True).encode()
        self.report_file.write_bytes(data)
        return NamespaceBindings.from_paths(plan or self.plan,self.root,self.paths,PIN,
            {self.left: ReportInput(self.report_file,
                                  expected_sha or sha256(data).hexdigest())},
            items=items or self.items,patch_file=self.patch,exporter_file=self.exporter,
            allow_user_sibling_private=allow)

    def choice(self, source, node=None, **kwargs):
        return source.bind_call('left.blood', node or self.call,
            item=kwargs.get('item',self.item),caller=kwargs.get('caller',self.caller))

    def test_exact_private_typed_slot_and_separate_target_anchor(self):
        q = self.load(self.make_report())
        result = self.choice(q)
        self.assertTrue(result.resolved,result)
        r = result.receipt
        self.assertEqual(r.target,self.target)
        self.assertEqual(r.binding.declaration,self.plan.symbols[self.target].declaration.anchor)
        self.assertNotEqual(r.source.location,r.binding.declaration.location)
        self.assertLess(r.reference.start,r.definition_anchor.start)  # docs included
        self.assertEqual(r.reference.end,r.definition_anchor.end)
        self.assertEqual(r.reference.slot,r.slot)
        self.assertEqual(r.binding.private_file,self.left)
        self.assertNotEqual(self.plan.symbols[self.target].rust_ident,
                            self.plan.symbols[Key('value','demo.f',self.right)].rust_ident)
        self.assertEqual(q.facts.audit()['matched_sites'],0)
        self.assertEqual(q.facts.audit()['used_resolved_call_sites'],0)

    def test_other_file_private_and_no_suffix_fallback(self):
        r = self.make_report(target=Key('value','demo.f',self.right))
        self.assertEqual(self.choice(self.load(r)).status,'target_private_identity_required')
        r = self.make_report()
        for row in r['expressions'][:2]:
            row['callee'] = row['definition'] = 'missing.f'
        r['references'][0]['name'] = 'missing.f'
        self.assertEqual(self.choice(self.load(r)).status,'target_declaration_anchor_unproven')


    def _pure_package(self):
        (self.root/'workspace.blood').write_text('Workspace {toolchain:"0.0.28",members:["src"]}')
        (self.root/'src/package.blood').write_text('Package {name:"demo",version:"0.1.0",caps:[]}')

    def _sibling_case(self,name='run_sib'):
        self.item=next(i for i in self.items['left.blood'] if getattr(i,'name',None)==name)
        self.call=next(n for n in _nodes(self.item) if n.k=='call')
        self.caller='demo.'+name
        return self.make_report(target=Key('value','demo.sibling',self.right))

    def test_explicit_private_sibling_proof_is_opt_in_and_anchor_only(self):
        self._pure_package()
        r=self._sibling_case()
        self.assertEqual(self.choice(self.load(r)).status,'target_private_identity_required')
        rec=self.choice(self.load(r,allow=True)).receipt
        expected=Key('value','demo.sibling',self.right)
        self.assertEqual(rec.target,expected)
        p=rec.sibling_private
        self.assertIsNotNone(p)
        self.assertEqual(p.package.root,'src')
        self.assertEqual(p.package.name,'demo')
        self.assertEqual(p.workspace_sha256,r['workspace_sha256'])
        self.assertEqual(p.caller_file,self.left)
        self.assertEqual(p.target_file,self.right)
        self.assertEqual(p.lexical_namespace,'demo')
        self.assertEqual(p.realm,'User')
        self.assertEqual(p.unqualified_name,'sibling')
        self.assertEqual(p.target,expected)
        # The plan-wide default does not inherit a new permissive rule.
        self.assertFalse(self.plan.checked(rec.binding,self.plan.context(Key('value',self.caller))).resolved)

    def test_qualified_or_wrong_namespace_private_sibling_refused(self):
        self._pure_package()
        r=self._sibling_case('run_qual')
        self.assertEqual(self.choice(self.load(r,allow=True)).status,'target_sibling_private_unproven')
        self._sibling_case()
        r=self.make_report(target=Key('value','other.sibling',self.right))
        self.assertEqual(self.choice(self.load(r,allow=True)).status,'target_sibling_private_unproven')

    def test_unknown_package_or_competing_same_package_owner_refused(self):
        # Without pinned workspace membership, no new permission.
        r=self._sibling_case()
        self.assertEqual(self.choice(self.load(r,allow=True)).status,'target_sibling_private_unproven')
        self._pure_package()
        root=self.root/'workspace.blood'
        root.write_text('Workspace{toolchain:"0.0.28",members:["src/*"]}')
        r=self._sibling_case()
        self.assertEqual(self.choice(self.load(r,allow=True)).status,'target_sibling_private_unproven')
        self._pure_package()
        (self.root/'src/package.blood').write_text('Package{name:"demo",caps:[.Fs]}')
        r=self._sibling_case()
        self.assertEqual(self.choice(self.load(r,allow=True)).status,'target_sibling_private_unproven')
        self._pure_package()
        self.item=next(i for i in self.items['left.blood'] if getattr(i,'name',None)=='run')
        self.call=next(n for n in _nodes(self.item) if n.k=='call');self.caller='demo.run'
        r=self.make_report(target=Key('value','demo.f',self.right))
        self.assertEqual(self.choice(self.load(r,allow=True)).status,'target_sibling_private_unproven')


    def test_sibling_package_metadata_is_bound_to_checked_workspace(self):
        self._pure_package()
        r=self._sibling_case()
        p=self.root/'src/package.blood';old=p.read_bytes()
        p.write_bytes(old+b' ')
        with self.assertRaises(FactsError):
            self.load(r,allow=True)

    def test_sibling_cannot_get_by_name_without_exact_reference(self):
        self._pure_package()
        r=self._sibling_case()
        r['references'][0].update(status='location_unavailable',file=None,start=None,end=None)
        self.assertEqual(self.choice(self.load(r,allow=True)).status,'target_anchor_unavailable')
        r=self._sibling_case()
        r['references'][0]['slot']=1
        self.assertEqual(self.choice(self.load(r,allow=True)).status,'typed_slot_reference_not_unique')

    def test_exact_public_target_even_when_names_collide(self):
        r = self.make_report(target=Key('value','other.f'))
        result = self.choice(self.load(r))
        self.assertTrue(result.resolved)
        self.assertEqual(result.receipt.target,Key('value','other.f'))

    def test_wrong_slot_and_non_typed_reference_and_duplicate_ref(self):
        for change in ({'slot':1},{'provenance':'contract_slot'},
                       {'provenance':'types_walk','slot':None}):
            r = self.make_report()
            r['references'][0].update(change)
            with self.subTest(change=change):
                self.assertEqual(self.choice(self.load(r)).status,'typed_slot_reference_not_unique')
        r = self.make_report()
        r['references'].append(copy.deepcopy(r['references'][0]))
        self.assertEqual(self.choice(self.load(r)).status,'typed_slot_reference_not_unique')

    def test_wrong_reference_name_and_kind(self):
        for change in ({'name':'other.f'},{'kind':'trait'}):
            r = self.make_report()
            r['references'][0].update(change)
            with self.subTest(change=change):
                self.assertEqual(self.choice(self.load(r)).status,'typed_slot_reference_mismatch')


    def test_target_plan_cannot_change_private_visibility_at_same_source_anchor(self):
        r = self.make_report()
        units=[]
        for f,data in self.text.items():
            u=Unit.parse(f,data)
            if f==self.left:
                u=replace(u,decls=tuple(replace(d,private=False) if d.written=='f' else d for d in u.decls))
            units.append(u)
        forged_plan=NamespacePlan(units)
        q=self.load(r,plan=forged_plan)
        self.assertEqual(self.choice(q).status,'target_declaration_shape_unproven')

    def test_no_anchor_no_resolution(self):
        r = self.make_report()
        r['references'][0].update(status='location_unavailable',file=None,start=None,end=None)
        self.assertEqual(self.choice(self.load(r)).status,'target_anchor_unavailable')
        r = self.make_report()
        r['references'][0].update(file='src/generated.blood')
        self.assertEqual(self.choice(self.load(r)).status,'target_outside_plan')

    def test_use_site_is_not_definition_and_nontrivia_is_not_docs(self):
        r = self.make_report()
        a,b = bparse.fact_span(self.call)
        r['references'][0].update(start=a,end=b)
        self.assertEqual(self.choice(self.load(r)).status,'target_declaration_anchor_unproven')
        r = self.make_report()
        r['references'][0]['start'] = 0  # includes the namespace statement
        self.assertEqual(self.choice(self.load(r)).status,'target_declaration_anchor_unproven')

    def test_ambiguous_phase_and_source_expression_refused(self):
        for field, value, status in (
            ('expr_id',8,'typed_checked_call_disagree'),
            ('op',4,'typed_checked_call_disagree'),
            ('slot',9,'typed_checked_call_disagree'),
        ):
            r = self.make_report()
            r['expressions'][1][field] = value
            with self.subTest(field=field):
                self.assertEqual(self.choice(self.load(r)).status,status)
        r = self.make_report()
        r['expressions'].pop(1)
        self.assertEqual(self.choice(self.load(r)).status,'call_identity_not_unique')
        r = self.make_report()
        r['expressions'][2]['expr_id'] += 1
        self.assertEqual(self.choice(self.load(r)).status,'explicit_source_expression_unproven')
        r = self.make_report()
        r['expressions'].append(dict(r['expressions'][0],op=4))
        self.assertEqual(self.choice(self.load(r)).status,'call_identity_not_unique')

    def test_local_and_intrinsic_not_canonical_targets(self):
        r = self.make_report()
        for row in r['expressions'][:2]:
            row.update(callee_kind='local',callee=None,definition=None,slot=None)
        self.assertEqual(self.choice(self.load(r)).status,'unsupported_callee_kind')

    def test_exact_trait_member_not_implementation_dispatch(self):
        self.item = next(x for x in self.items['left.blood'] if getattr(x,'name',None)=='invoke')
        self.call = next(n for n in _nodes(self.item) if n.k=='call')
        self.caller = 'demo.invoke'
        trait = Key('trait','demo.T')
        r = self.make_report(kind='trait_op',target=trait,member=1,callee='demo.T.second')
        result = self.choice(self.load(r))
        self.assertTrue(result.resolved,result)
        rec = result.receipt
        self.assertEqual(rec.target,Key('method','demo.T.second'))
        self.assertEqual(rec.definition_anchor,self.plan.symbols[trait].declaration.anchor)
        self.assertEqual(rec.binding.declaration,self.plan.symbols[rec.target].declaration.anchor)
        self.assertNotEqual(rec.definition_anchor,rec.binding.declaration)
        for member,callee,status in ((2,'demo.T.second','trait_member_index_unproven'),
                                     (0,'demo.T.second','trait_member_identity_unproven')):
            r = self.make_report(kind='trait_op',target=trait,member=member,callee=callee)
            self.assertEqual(self.choice(self.load(r)).status,status)


    def test_implicit_call_target_not_bound_to_different_written_call(self):
        r = self.make_report(target=Key('value','other.g'))
        self.assertEqual(self.choice(self.load(r)).status,'explicit_callee_spelling_unproven')

    def test_non_source_workspace_and_other_report_slot_ref_not_consumed(self):
        r = self.make_report()
        # An ignored cache directory is not part of the verified workspace.
        r['references'][0]['file'] = '.blood/cache.blood'
        with self.assertRaises(FactsError):
            self.load(r)

        # Caller/slot spellings in another report are not evidence from this
        # file's checker. An otherwise valid source envelope cannot fix that.
        left = self.make_report()
        right = dict(copy.deepcopy(left),source_file=self.right,
                     source_sha256=sha256(self.text[self.right]).hexdigest(),
                     expressions=[],calls=[],bodies=[],declarations=[])
        left['references'] = []
        inputs = {}
        for f,rep in ((self.left,left),(self.right,right)):
            data = json.dumps(rep,sort_keys=True).encode()
            p = self.root/(Path(f).stem+'.json')
            p.write_bytes(data)
            inputs[f] = ReportInput(p,sha256(data).hexdigest())
        q = NamespaceBindings.from_paths(self.plan,self.root,self.paths,PIN,inputs,
            items=self.items,patch_file=self.patch,exporter_file=self.exporter)
        self.assertEqual(self.choice(q).status,'typed_slot_reference_not_unique')

    def test_call_and_current_caller_must_be_original(self):
        q = self.load(self.make_report())
        self.assertEqual(self.choice(q,copy.deepcopy(self.call)).status,'original_call_required')
        self.assertEqual(self.choice(q,caller='demo.other').status,'caller_context_mismatch')
        self.assertEqual(self.choice(q,item=copy.deepcopy(self.item)).status,'caller_context_mismatch')
        self.assertEqual(q.bind_call('right.blood',self.call,item=self.item,caller=self.caller).status,
                         'original_call_required')
        child = next(n for n in _nodes(self.call) if n.k=='int')
        child.v = ('99','u32')
        self.assertEqual(self.choice(q).status,'source_caller_modified')

    def test_wrong_caller_declaration_anchor_and_legacy_conflict(self):
        r = self.make_report()
        r['declarations'][0]['start'] = 0
        self.assertEqual(self.choice(self.load(r)).status,'caller_declaration_unproven')
        r = self.make_report()
        a,b = bparse.fact_span(self.call)
        r['calls'] = [dict(file=self.left,start=a,end=b,caller=self.caller,
                           callee='demo.f',op=4,args=[],result='u32',fails=[])]
        self.assertEqual(self.choice(self.load(r)).status,'legacy_call_conflict')

    def test_report_mutation_not_allowed_even_if_json_is_valid(self):
        r = self.make_report()
        with self.assertRaises(FactsError):
            self.load(r,expected_sha='0'*64)
        r = self.make_report()
        q = self.load(r)
        original = asdict(self.choice(q).receipt)
        # A caller cannot smuggle references into a verified Choice by changing
        # raw dicts on the normal emitter's object after initial validation.
        for rows in q.facts.records.values():
            for row in rows:
                row['callee'] = 'other.f'
        self.assertEqual(asdict(self.choice(q).receipt),original)

    def test_source_workspace_and_artifact_bytes_are_required(self):
        for path in (self.patch,self.exporter,self.root/self.right):
            with self.subTest(path=path.name):
                r = self.make_report()
                old = path.read_bytes()
                path.write_bytes(old+b' ')
                try:
                    with self.assertRaises(FactsError):
                        self.load(r)
                finally:
                    path.write_bytes(old)

    def test_wrong_ast_even_before_snapshot_and_invalid_target_range(self):
        items = copy.deepcopy(self.items)
        changed = next(x for x in items['left.blood'] if getattr(x,'name',None)=='run')
        changed.name = 'forged'
        with self.assertRaises(FactsError):
            self.load(self.make_report(),items=items)
        r = self.make_report()
        r['references'][0]['start'] = self.text[self.left].index('日'.encode())+1
        with self.assertRaises(FactsError):
            self.load(r)
        r = self.make_report()
        r['references'][0]['file'] = '../escape.blood'
        with self.assertRaises(FactsError):
            self.load(r)


if __name__=='__main__':
    unittest.main()
