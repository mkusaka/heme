"""Synthetic sidecar contract tests; real compiler reports are tested separately."""
import copy
import json
from pathlib import Path
import sys
import tempfile
import unittest
from types import SimpleNamespace

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import bparse
import b2r
from checked_facts import CheckedFacts,FactsError,digest,item_name,ground_type,workspace_digest,snapshot_source_nodes

PIN="c3b7430d145ebedb7248e0b92a86780d14c8c211"
FAKE_SHA="a"*64
CALLER="demo.f"

class FactContractTests(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name)
        self.path="src/demo.blood"
        self.data='namespace demo\n// 色\nfn f()->f32 { std.f32.sqrt(4.0) }\n'.encode()
        file=self.root/self.path
        file.parent.mkdir()
        file.write_bytes(self.data)
        self.literal=self.data.index(b"4.0")
        self.call=self.data.index(b"std.f32.sqrt")
        self.end=self.data.index(b")",self.call)+1
        self.mapping={"demo.blood":self.path}

    def row(self,start,end,kind,ty="f32",**kw):
        return {"file":self.path,"start":start,"end":end,"caller":CALLER,"expr_id":start,
                "phase":"typed","kind":kind,"ty":ty,"status":"exact",**kw}

    def report(self,rows):
        return {"version":1,"schema":2,"compiler_sha":PIN,"source_file":self.path,
                "source_sha256":digest(self.data),"adapter_patch_sha256":FAKE_SHA,
                "exporter_sha256":FAKE_SHA,"workspace_sha256":workspace_digest(self.root),"expressions":rows,"calls":[],"bodies":[]}

    def index(self,report,strict=False):
        return CheckedFacts(self.root,self.mapping,PIN,[report],strict=strict)

    def node(self,start,end,kind="float",**kw):
        node=bparse.N(kind,start=start,end=end,**kw)
        return node

    def branch_fixture(self):
        self.data="namespace demo\nfn f(a: bool,b: bool)->bool { a && b }\n".encode()
        (self.root/self.path).write_bytes(self.data)
        items,_=bparse.parse_src(self.data.decode(),strict=True)
        node=next(n for n in b2r.walk(items) if n.k=="bin" and n.op=="&&")
        start,end=bparse.fact_span(node)
        body=CALLER+"#cfg"
        row=self.row(start,end,"source_expression",ty=None,body=body)
        row["status"]="no_graph_op"
        branch=dict(file=self.path,start=start,end=end,caller=CALLER,body=body,
                    expr_id=row["expr_id"],value_body=0,phase="typed",kind="and",
                    continues_on_true=True,materialized=False,result_ty="bool",
                    type_origin="checker_bool_materialization_rule",status="branch_checked",
                    first_value=1,first_body=0,first_ty="bool")
        report=dict(self.report([row]),schema_revision=1,conditions=[branch])
        return report,node,branch

    def test_branch_is_nonmaterialized_provenance(self):
        report,node,branch=self.branch_fixture()
        facts=self.index(report,True)
        self.assertTrue(facts.guard_condition("demo.blood",node,CALLER,"and"))
        self.assertTrue(facts.guard_condition("demo.blood",node,CALLER,"and"))
        self.assertIsNone(facts.choose("demo.blood",node,CALLER))
        self.assertEqual(facts.audit()["used_branch_condition_sites"],1)
        self.assertEqual(facts.audit()["used_scalar_sites"],0)
        facts.finish(self.root/"audit.json")
        self.assertEqual(facts.audit()["branch_condition_records"],1)
        duplicate=copy.deepcopy(branch)
        facts=self.index(dict(report,conditions=[branch,duplicate]),True)
        self.assertEqual(facts.audit()["branch_condition_sites"],1)
        with self.assertRaises(FactsError):
            self.index(dict(report,conditions=[branch,dict(branch,continues_on_true=False)]),True)
        for caller,kind in (("demo.other","and"),(CALLER,"or")):
            with self.subTest(caller=caller,kind=kind),self.assertRaises(FactsError):
                facts.guard_condition("demo.blood",node,caller,kind)
        self.assertFalse(facts.guard_condition("other.blood",node,CALLER,"and"))

    def test_branch_identity_and_schema_are_not_fabricated(self):
        report,node,branch=self.branch_fixture()
        for delta in (dict(schema_revision=0),dict(schema_revision=True),dict(schema_revision=2),
                      dict(conditions=None),dict(expressions=[])):
            with self.subTest(delta=delta),self.assertRaises(FactsError):
                self.index(dict(report,**delta),True)
        for delta in (dict(materialized=True),dict(value_id=3),dict(op=4),
                      dict(result_ty="f32"),dict(expr_id=999),dict(start=0),
                      dict(caller="other.f"),dict(phase="checked"),dict(first_value=None),
                      dict(continues_on_true=1),dict(value_body=-1)):
            with self.subTest(delta=delta),self.assertRaises(FactsError):
                self.index(dict(report,conditions=[dict(branch,**delta)]),True)
        for delta in (dict(continues_on_true=False),
                      dict(status="type_unavailable",type_origin="checker_dead_first_value",result_ty=None)):
            facts=self.index(dict(report,conditions=[dict(branch,**delta)]),True)
            with self.subTest(delta=delta),self.assertRaises(FactsError):
                facts.guard_condition("demo.blood",node,CALLER,"and")
            self.assertEqual(facts.audit()["used_branch_condition_sites"],0)
            self.assertEqual(facts.audit()["unavailable_branch_condition_sites"],1)

    def test_value_body_marker_requires_actual_paired_checked_tables(self):
        from checked_facts import value_body_provenance,is_value_body_patch
        from target import validate_report,batch_wrapper_for
        from target_closure import TargetError
        patch=Path(__file__).resolve().parents[1]/"experimental/compiler-facts/compiler-v2.3-value.patch"
        patch_sha=digest(patch.read_bytes())
        self.assertTrue(is_value_body_patch(patch_sha))
        self.assertEqual(batch_wrapper_for(patch_sha).name,"run-v2.3-value-batch.py")
        self.assertEqual(batch_wrapper_for(FAKE_SHA).name,"run-v2.2-batch.py")
        root=CALLER+"#cfg"
        row=dict(self.row(self.literal,self.literal+3,"literal",body=root,op=1),phase="checked")
        decl=dict(file=self.path,caller=CALLER,body=root,start=self.call,end=self.end,
                  kind="fn",result="f32",fails=[],op_count=1,missing_span_ops=0)
        observation=dict(file=self.path,caller=CALLER,body=root,id_hi=5,id_lo=1,
                         kind="value",identity_match=True,facts_complete=True)
        report=dict(self.report([row]),adapter_patch_sha256=patch_sha,references=[],
                    access_body_kinds=[observation],checked_bodies=[dict(caller=CALLER,loans=[],drops=[])],
                    declarations=[dict(decl,phase="typed"),dict(decl,phase="checked")],
                    value_checked_bodies=[CALLER])
        self.assertEqual(value_body_provenance(report,self.path,self.data,required=True),[CALLER])
        validate_report(report,self.path,self.data)
        facts=self.index(report,True)
        self.assertEqual(facts.audit()["value_checked_body_markers"],{self.path:[CALLER]})
        old=dict(report);old.pop("value_checked_bodies");old.pop("access_body_kinds")
        with self.assertRaisesRegex(TargetError,"missing ValueBody"):
            validate_report(old,self.path,self.data)
        old["adapter_patch_sha256"]=FAKE_SHA
        validate_report(old,self.path,self.data)
        for delta in (dict(value_checked_bodies=[CALLER,CALLER]),
                      dict(value_checked_bodies=["other.fn"]),dict(checked_bodies=[]),
                      dict(checked_bodies=[dict(caller=CALLER,loans=None,drops=[])]),
                      dict(declarations=[dict(decl,phase="typed")]),
                      dict(declarations=[dict(decl,phase="typed"),dict(decl,phase="checked",start=self.call+1)]),
                      dict(expressions=[]),dict(access_body_kinds=None),
                      dict(access_body_kinds=[]),
                      dict(access_body_kinds=[dict(observation,facts_complete=False)]),
                      dict(access_body_kinds=[dict(observation,identity_match=False)]),
                      dict(access_body_kinds=[dict(observation,kind="solved_concrete")]),
                      dict(access_body_kinds=[observation,dict(observation,id_lo=2)]),
                      dict(access_body_kinds=[observation,dict(observation,facts_complete=False)])):
            with self.subTest(delta=delta),self.assertRaises(FactsError):
                self.index(dict(report,**delta),True)

    def test_original_while_tail_control_does_not_pick_unit_or_never(self):
        self.data=b"namespace demo\nfn f(a: bool) { while a { if a { () } } }\n"
        (self.root/self.path).write_bytes(self.data)
        items,_=bparse.parse_src(self.data.decode(),strict=True)
        node=next(n for n in b2r.walk(items) if n.k=="if")
        lo,hi=bparse.fact_span(node)
        def value(id,ty,v):
            r=self.row(lo,hi,"expression_value",ty=ty,body="root",value_id=v,value_body=0)
            return dict(r,expr_id=id)
        values=[value(10,"!",11),value(11,"()",12),value(20,"()",13),value(21,"!",11)]
        lit=dict(self.row(lo,hi,"literal",ty="()",body="root",op=0),
                 phase="checked",literal_bits=0,expr_id=20)
        fill=dict(self.row(lo,hi,"fill",ty=None,body="root",op=1),
                  phase="checked",status="non_value",expr_id=20)
        read=dict(self.row(lo,hi,"read",ty="()",body="root",op=2),
                  phase="checked",expr_id=21)
        ops=[lit,fill,read]
        def index(rows,orig=True):
            return CheckedFacts(self.root,self.mapping,PIN,[self.report(rows)],strict=True,
                 source_nodes={"demo.blood":snapshot_source_nodes(items,b2r.walk)} if orig else None)
        facts=index(values+ops)
        result=facts.choose("demo.blood",node,CALLER)
        self.assertEqual((result.ty,result.raw_ty,result.callee,result.intrinsic),(None,None,None,None))
        self.assertEqual(facts.audit()["unconsumed_while_tail_control_sites"],1)
        self.assertEqual(facts.audit()["used_scalar_sites"],0)
        for rows in ([*values[:-1],dict(values[-1],ty="f32"),*ops],
                     values+[lit,read],
                     [*values[:-1],dict(values[-1],value_body=1),*ops],
                     [*values[:-1],dict(values[-1],value_id=14),*ops],
                     [*values[:-1],dict(values[-1],expr_id=22),*ops]):
            with self.assertRaises(FactsError):
                index(rows).choose("demo.blood",node,CALLER)
        with self.assertRaises(FactsError):
            index(values+ops,orig=False).choose("demo.blood",node,CALLER)

    def test_scalar_match_is_exact_utf8_span(self):
        r=self.row(self.literal,self.literal+3,"scalar")
        facts=self.index(self.report([r]))
        n=self.node(self.literal,self.literal+3)
        match=facts.choose("demo.blood",n,CALLER)
        self.assertEqual(match.ty,"f32")
        facts.use_scalar(match)
        self.assertEqual(facts.audit()["used_scalar_sites"],1)
        self.assertIsNone(facts.choose("demo.blood",self.node(self.literal+1,self.literal+3),CALLER))
        self.assertIsNone(facts.choose("demo.blood",bparse.N("float"),CALLER))

    def test_source_node_identity_refuses_reused_default_offsets(self):
        r=self.row(self.literal,self.literal+3,"scalar")
        n1=self.node(self.literal,self.literal+3)
        n2=self.node(self.literal,self.literal+3)
        facts=CheckedFacts(self.root,self.mapping,PIN,[self.report([r])],
                source_nodes={"demo.blood":frozenset([n1])})
        self.assertEqual(facts.choose("demo.blood",n1,CALLER).ty,"f32")
        self.assertIsNone(facts.choose("demo.blood",n2,CALLER))
        self.assertEqual(facts.audit()["unproven_source_node_origins"],1)

    def test_mutated_original_parser_fields_are_not_authoritative(self):
        r=self.row(self.literal,self.literal+3,"scalar")
        n=self.node(self.literal,self.literal+3,v="4.0")
        originals=snapshot_source_nodes([n],b2r.walk)
        facts=CheckedFacts(self.root,self.mapping,PIN,[self.report([r])],
                source_nodes={"demo.blood":originals})
        self.assertEqual(facts.choose("demo.blood",n,CALLER).ty,"f32")
        n.v="9.0"
        self.assertIsNone(facts.choose("demo.blood",n,CALLER))
        self.assertEqual(facts.audit()["unproven_source_node_origins"],1)

    def test_bad_report_refused(self):
        r=self.row(self.literal,self.literal+3,"scalar")
        base=self.report([r])
        for field,value in (("schema",1),("compiler_sha","0"*40),("source_sha256","0"*64),
                            ("source_file","../demo.blood"),("adapter_patch_sha256","INVALID"),
                            ("exporter_sha256",None)):
            with self.subTest(field=field):
                report=copy.deepcopy(base);report[field]=value
                with self.assertRaises(FactsError): self.index(report)
        a=copy.deepcopy(base)
        # Offset one byte into the actual Japanese UTF-8 sequence.
        a["expressions"][0]["start"]=self.data.index("色".encode())+1
        with self.assertRaises(FactsError): self.index(a)
        a=copy.deepcopy(base);a["expressions"].append(copy.deepcopy(r))
        with self.assertRaises(FactsError): self.index(a)

    def test_exact_repeated_source_value_only(self):
        r=self.row(self.literal,self.literal+3,"expression_value",body="root",value_id=4,value_body=0)
        facts=self.index(self.report([r,copy.deepcopy(r)]))
        self.assertEqual(facts.audit()["repeated_source_value_records"],1)
        self.assertEqual(facts.audit()["records"]["exact"],2)
        self.assertEqual(facts.choose("demo.blood",self.node(self.literal,self.literal+3),CALLER).ty,"f32")
        with self.assertRaises(FactsError):
            self.index(self.report([r,dict(r,ty="f64")]))

    def test_unavailable_and_conflicts_not_selected(self):
        r=self.row(self.literal,self.literal+3,"scalar")
        q=dict(r,expr_id=r["expr_id"]+1,phase="checked",ty="f64")
        base=self.report([r,q])
        n=self.node(self.literal,self.literal+3)
        facts=self.index(base)
        self.assertIsNone(facts.choose("demo.blood",n,CALLER))
        self.assertEqual(facts.audit()["ambiguous_sites"],1)
        facts=self.index(base,True)
        with self.assertRaises(FactsError): facts.choose("demo.blood",n,CALLER)
        facts=self.index(self.report([dict(r,status="unavailable",ty=None,start=None,end=None)]))
        self.assertIsNone(facts.choose("demo.blood",n,CALLER))
        self.assertEqual(facts.audit()["records"]["unavailable"],1)

    def test_source_value_not_cfg_intermediate(self):
        # A checked expression and several different temporaries can share
        # the same UTF-8 byte span; only the value of the source expression
        # is its type. Non-value/source-only coverage is not exact type data.
        node=self.node(self.literal,self.literal+3)
        value=self.row(self.literal,self.literal+3,"expression_value",body="root",value_id=4,value_body=0)
        tmp=dict(value,kind="literal",ty="u64",op=2,value_id=None,value_body=None)
        fill=dict(tmp,kind="fill",ty=None,op=3,status="non_value")
        unknown=dict(value,kind="source_expression",ty=None,status="no_graph_op",value_id=None,value_body=None)
        match=self.index(self.report([tmp,fill,unknown,value])).choose("demo.blood",node,CALLER)
        self.assertEqual(match.raw_ty,"f32")
        self.assertEqual(match.ty,"f32")

    def test_ground_structural_types_guard_nominals(self):
        d=SimpleNamespace(name="Shape",ns="demo",gen=[])
        w=SimpleNamespace(norm=lambda t:t,struct={"Shape":d},enum={},user={"Shape"})
        self.assertEqual(ground_type("std.Vec<(demo.Shape, f32)>",w,"demo"),
                         b2r.P("Vec",("tup",[b2r.P("demo.Shape"),b2r.P("f32")])))
        self.assertEqual(ground_type("()",w,"demo"),b2r.UNIT)
        for raw in ("other.Shape", "Shape<T>", "std.Option<?0>", "Shape#0", "mut Shape",
                    "Shape trailing", "fn(u64) -> u64", "[u8; 2]"):
            with self.subTest(raw=raw):
                self.assertIsNone(ground_type(raw,w,"demo"))
        self.assertIsNone(ground_type("Shape",w,"other"))

    def test_checked_drop_witness_not_a_move_proof(self):
        args=[dict(ty="f32",mode="view",release="read",transient=True,lent=False,
                   changes=0,place=9,local=2)]
        call=self.row(self.call,self.end,"call",phase="checked",body=CALLER+"#cfg",op=3,args=args)
        report=self.report([call])
        report["checked_bodies"]=[{"caller":CALLER,"loans":[],"drops":[{"place":9,"at":"after:3"}]}]
        hits=self.index(report).audit()["same_place_read_then_drop_candidates"]
        self.assertEqual(len(hits),1)
        self.assertEqual(hits[0]["local"],2)
        report["checked_bodies"][0]["drops"][0]["place"]=8
        self.assertEqual(self.index(report).audit()["same_place_read_then_drop_candidates"],[])
        report["checked_bodies"][0]["drops"][0]["at"]="invalid"
        with self.assertRaises(FactsError): self.index(report)

    def test_strict_unused_refusal(self):
        facts=self.index(self.report([self.row(self.literal,self.literal+3,"scalar")]),True)
        out=self.root/"audit.json"
        with self.assertRaises(FactsError): facts.finish(out)
        self.assertEqual(json.loads(out.read_text())["used_scalar_sites"],0)

    def test_body_identity_guard(self):
        facts=self.index(self.report([self.row(self.literal,self.literal+3,"scalar")]),True)
        with self.assertRaises(FactsError):
            facts.choose("demo.blood",self.node(self.literal,self.literal+3),"demo.other")

    def test_dependency_context_guard(self):
        report=self.report([self.row(self.literal,self.literal+3,"scalar")])
        other=self.root/"src"/"other.blood"
        other.write_text("namespace demo\nconst K: u64 = 1\n")
        with self.assertRaises(FactsError): self.index(report)
        other.unlink()
        report.pop("workspace_sha256")
        with self.assertRaises(FactsError): self.index(report,True)
        self.assertFalse(self.index(report).audit()["verified_workspace_dependencies"])

    def test_actual_exporter_digest_check(self):
        r=self.report([self.row(self.literal,self.literal+3,"scalar")])
        with self.assertRaises(FactsError):
            CheckedFacts(self.root,self.mapping,PIN,[r],exporter_sha="b"*64)

    def test_duplicate_object_member_refusal(self):
        p=self.root/"duplicate.json"
        p.write_text('{"schema":2,"schema":1}')
        with self.assertRaises(FactsError):
            CheckedFacts.from_path(self.root,self.mapping,PIN,p)

    def test_reviewed_intrinsic_lowering_and_contradiction(self):
        lit=self.row(self.literal,self.literal+3,"scalar")
        call=self.row(self.call,self.end,"intrinsic",intrinsic="f32_sqrt",
                      args=[{"ty":"f32","mode":"view"}])
        facts=self.index(self.report([lit,call]))
        # Synthetic AST source key. Independent real parser and exporter
        # end-to-end tests use the compiler's actual spans.
        e=self.node(self.call,self.end,"call", f=bparse.N("dot",e=bparse.N("dot",e=bparse.N("name",v="std"),name="f32"),name="sqrt"),
                    args=[bparse.N("arg",mode="",name=None,e=self.node(self.literal,self.literal+3,v="4.0",suf=None))],targs=[])
        w=SimpleNamespace(checked=facts,norm=lambda t:t,fn={},const={},iscopy=lambda t:True,pkg={"demo.blood":([],[])})
        out=b2r.Emit(w,"demo.blood")
        out.curfn=SimpleNamespace(name="f",ns="demo",k="fn")
        out.current_item=out.curfn
        # path() only needs external namespaces, consts, and locals here.
        saved=b2r.CONF
        try:
            b2r.CONF=b2r.Conf("demo","src","demo")
            r=out.ex(e)
            self.assertEqual((r.c,r.t),("f32::sqrt(4.0)",b2r.P("f32")))
            self.assertEqual(facts.audit()["used_resolved_call_sites"],1)
            self.assertEqual(facts.audit()["used_scalar_sites"],2)
            self.assertEqual(item_name(out.curfn),CALLER)
            contradictory=dict(call,args=[{"ty":"f64"}])
            w.checked=self.index(self.report([lit,contradictory]))
            with self.assertRaises(FactsError): out.ex(e)
        finally:
            b2r.CONF=saved

    def test_resolved_trait_member_uses_ufcs(self):
        # The sidecar here is synthetic by design. Real trait records and
        # end-to-end Rust tests separately exercise the native exporter.
        src="""namespace demo
@derive(Copy)
pub struct Meter { pub value: f32 }
pub trait Measure { fn score(s: Self) -> f32 }
impl Measure for Meter { fn score(s: Meter) -> f32 { s.value } }
pub fn f(m: Meter)->f32 { m.score() }
"""
        self.data=src.encode()
        (self.root/self.path).write_bytes(self.data)
        items,tokens=bparse.parse_src(src,strict=True)
        struct,trait,impl,fn=items
        e=fn.body.stmts[0].e
        start,end=bparse.fact_span(e)
        name="demo.Measure.score"
        row=self.row(start,end,"call",phase="checked",body="root",op=4,
                     callee=name,callee_kind="trait_op",trait_name="demo.Measure",member=0,
                     args=[{"ty":"demo.Meter","mode":"view"}],
                     evidence=[{"kind":"impl","definition":"demo.Measure_for_Meter","inner":[]}])
        value=self.row(start,end,"expression_value",body="root",value_id=8,value_body=0)
        facts=self.index(self.report([row,value]))
        w=SimpleNamespace(checked=facts,fn={},const={},traits={"Measure"},impls={"Meter":[impl]},
                          user={"Meter"},struct={"Meter":struct},enum={},lt=set(),
                          pkg={"demo.blood":(items,tokens)},selfty=None,stdimpl={},
                          iscopy=lambda t: bool(t and t[0]=="path" and t[1] in ("Meter","f32")))
        def norm(t):
            if t==b2r.P("demo.Meter"):return b2r.P("Meter")
            if t==b2r.P("Self") and w.selfty:return w.selfty
            return t
        w.norm=norm
        out=b2r.Emit(w,"demo.blood")
        out.curfn=fn;out.current_item=fn
        out.env=[{"m":(b2r.P("Meter"),"place","m")}]
        saved=b2r.CONF
        try:
            b2r.CONF=b2r.Conf("demo","src","demo")
            result=out.ex(e)
            self.assertEqual(result.c,"<Meter as Measure>::score(&m)")
            self.assertEqual(facts.audit()["used_trait_sites"],1)
            self.assertEqual(facts.audit()["ownership_guard_sites"],1)
            row2=dict(row,member=1)
            w.checked=self.index(self.report([row2,value]))
            invalid=w.checked.choose("demo.blood",e,CALLER)
            with self.assertRaises(FactsError):out.checked_trait(e,b2r.P("f32"),invalid)
            row3=dict(row,evidence=[dict(row["evidence"][0],definition="demo.Measure_for_Other")])
            w.checked=self.index(self.report([row3,value]))
            invalid=w.checked.choose("demo.blood",e,CALLER)
            with self.assertRaises(FactsError):out.checked_trait(e,b2r.P("f32"),invalid)

        finally:
            b2r.CONF=saved

    def test_strict_parser_cache_does_not_reuse_legacy_rewrite(self):
        # Parser cache identity contains the strict/source mode in addition
        # to source and parser digests.
        file=self.root/self.path
        file.write_text("namespace demo\nfn f(x: u64)->u64 { x }\n")
        saved=(b2r.ROOT,b2r.paths.CACHE)
        try:
            b2r.ROOT=str(self.root)+"/";b2r.paths.CACHE=str(self.root/"cache")
            b2r.cached("demo",[str(file)])
            b2r.cached("demo",[str(file)],strict=True)
            paths=list((self.root/"cache").glob("*/*"))
            self.assertEqual(len(paths),2)
            self.assertEqual(sum(p.name.startswith("strict_") for p in paths),1)
        finally:
            b2r.ROOT,b2r.paths.CACHE=saved

    def test_float_expected_type_not_overwrite_suffix(self):
        out=b2r.Emit.__new__(b2r.Emit)
        unsuffixed=bparse.N("float",v="4.0",suf=None)
        explicit=bparse.N("float",v="4.0",suf="f64")
        self.assertEqual(out.x_float(unsuffixed,b2r.P("f32")).t,b2r.P("f32"))
        self.assertEqual(out.x_float(explicit,b2r.P("f32")).t,b2r.P("f64"))

if __name__=="__main__":
    unittest.main()
