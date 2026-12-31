"""Source-owned test-budget contract and emission ledger controls."""
import copy
from pathlib import Path
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import bparse
import b2r
from budget_policy import BudgetError, guard_record, heap_limit, source_contracts, validate_emission
from target_closure import TargetError


class BudgetPolicyTests(unittest.TestCase):
    def fn(self,value="0",args="max_heap_allocs: ",prefix=""):
        raw="namespace demo\n"+prefix+"@budget("+args+value+")\nfn f()->u64 { 0 }\n"
        return raw.encode(),bparse.parse_src(raw,strict=True)[0][0]

    def test_pinned_decimal_literal_subset(self):
        for raw,expected in [("0",0),("1_000",1000),("1__23",123),("(2)",2),
                             ("18446744073709551615",2**64-1)]:
            with self.subTest(raw=raw):self.assertEqual(heap_limit(self.fn(raw)[1]),expected)
        for raw in ("3u64","0x10","-1","1+2","18446744073709551616","1.0","true"):
            with self.subTest(raw=raw),self.assertRaises(BudgetError):
                heap_limit(self.fn(raw)[1])

    def test_unknown_positional_duplicate_or_runtime_budget_is_refused(self):
        for args,value in [("max_steps: ","1"),("max_buffer_copies: ","0"),
                           ("","1"),("max_heap_allocs = ","0"),
                           ("max_heap_allocs: 0, runtime: ","true"),
                           ("max_heap_allocs: 0, max_heap_allocs: ","1")]:
            with self.subTest(args=args),self.assertRaises(BudgetError):
                heap_limit(self.fn(value,args)[1])
        with self.assertRaises(BudgetError):
            heap_limit(self.fn(prefix="@budget(max_heap_allocs: 0)\n")[1])

    def test_exact_source_function_and_hygienic_test_only_guard(self):
        data=b"namespace demo\n@budget(max_heap_allocs: 7)\nfn f(_blood2rs_alloc_budget:u64)->u64 { _blood2rs_alloc_budget }\n"
        expected=source_contracts({"src/f.blood":data})
        self.assertEqual(len(expected),1)
        only=next(iter(expected.values()))
        self.assertEqual(only["guard_name"],"_blood2rs_alloc_budget_")
        self.assertIn("#[cfg(test)]",only["guard_code"])
        self.assertIn("rt::testing::AllocBudget::new(7u64)",only["guard_code"])
        self.assertEqual(only["caller"],"demo.f")

    def test_emission_ledger_matches_every_original_and_exact_guard(self):
        data,item=self.fn("0")
        file="src/f.blood"
        expected=source_contracts({file:data})
        proof=guard_record(item,"f.blood",b2r.walk)
        code=proof["guard_code"].encode()
        paths={file:"f.rs"}
        actual={"f.rs":b"fn f() {\n"+code+b"}\n"}
        result=validate_emission(expected,[proof],paths,"src",actual)
        self.assertEqual(result["emitted_budget_guards"],1)
        for proofs,files in [([],actual),([proof,proof],actual),
                             ([dict(proof,caller="demo.other")],actual),
                             ([dict(proof,max_heap_allocs=1)],actual),
                             ([proof],{"f.rs":b""}),([proof],{"f.rs":code+code})]:
            with self.assertRaises(TargetError):validate_emission(expected,proofs,paths,"src",files)

    def test_unsupported_non_function_or_nested_declaration_refused(self):
        raw=b'namespace demo\n@budget(max_heap_allocs: 0)\ntest "t" { assert true }\n'
        with self.assertRaises(BudgetError):source_contracts({"src/t.blood":raw})


if __name__=="__main__":unittest.main()
