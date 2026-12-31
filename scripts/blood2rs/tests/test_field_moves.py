"""Regression guards for the pure move-field/mutate/restore lowering."""
import os
import sys
from pathlib import Path
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import bparse
import b2r
import kept


class FieldMoveTests(unittest.TestCase):
    def test_only_local_mutate_then_exact_restore(self):
        src="""namespace demo
pub struct Value { pub rows: Vec<u64> }
pub struct Owner { pub value: Value }
fn mutate(mut x: Value) { x.rows.clear() }
pub fn fix(mut o: Owner) {
    let value = move o.value
    mutate(mut value)
    o.value = move value
}
"""
        items,tokens=bparse.parse_src(src,strict=True)
        rtype,owner,callee,caller=items
        callee.user=True
        w=SimpleNamespace(pkg={"source.blood":(items,tokens)},fn={"mutate":callee},
            norm=lambda t:t,shared=set(),iscopy=lambda t:False,
            struct={"Value":rtype,"Owner":owner},enum={},borrows=lambda t:False,deep=lambda:set())
        e=b2r.Emit(w,"source.blood")
        e.curfn=caller
        e.env=[{"o":(b2r.P("Owner"),"mref","o")}]
        e.ex=lambda node:b2r.R("o.value",b2r.P("Value"),"place")
        e.coerce_arg=lambda r,mode,t:"&mut "+r.c
        old=b2r.CONF
        b2r.CONF=b2r.Conf("demo","src","demo")
        try:
            with patch.dict(os.environ,{"B2R_STRICT_SOURCE":"1"}):
                statements=caller.body.stmts
                code=e.mutate_moved_field(statements,[])
                self.assertEqual(code,"mutate(&mut o.value);")
                self.assertEqual(len(e.field_fold_proofs),1)
                credit,errors=kept.field_rewrite_credit(code,e.field_fold_proofs)
                self.assertEqual(credit,{"value":1})
                self.assertEqual(errors,[])
                credit,errors=kept.field_rewrite_credit("mutate(&mut wrong);",e.field_fold_proofs)
                self.assertEqual(credit,{})
                self.assertEqual(len(errors),1)
                self.assertIsNone(e.mutate_moved_field(statements,[bparse.N("name",v="value")]))
                callee.fails=[b2r.P("Error")]
                self.assertIsNone(e.mutate_moved_field(statements,[]))
                callee.fails=[]
                callee.needs=["std.sys.Fs"]
                self.assertIsNone(e.mutate_moved_field(statements,[]))
                callee.needs=[]
                statements[2].l.name="another"
                self.assertIsNone(e.mutate_moved_field(statements,[]))
                statements[2].l.name="value"
                statements[1].e.args[0].mode="move"
                self.assertIsNone(e.mutate_moved_field(statements,[]))
                statements[1].e.args[0].mode="mut"
            with patch.dict(os.environ,{"B2R_STRICT_SOURCE":"0"}):
                self.assertIsNone(e.mutate_moved_field(statements,[]))
        finally:b2r.CONF=old


if __name__=="__main__":unittest.main()
