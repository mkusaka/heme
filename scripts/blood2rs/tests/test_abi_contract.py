"""Conservative prototype rules: no calls, link operations or C host code."""
import sys
from pathlib import Path
import unittest
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
import bparse
from abi_contract import contract,callback_marker,c_assert,verified_layouts,foreign_items,rust_foreign_type
from target_closure import TargetError,digest


class HostContractTests(unittest.TestCase):
    def function(self,sig):
        return bparse.parse_src(f"namespace demo\nextern service S {{ {sig} }}",sig=True,strict=True)[0][0].fns[0]

    def test_exact_scalars_slice_access_and_length(self):
        fn=self.function('fn f(x:u64, a:[u8], mut b:[T], @ptr mut c:[f32]) -> i64 = "c_f"')
        rt,args=contract(fn,"demo",{"demo.T":"CType"})
        self.assertEqual((rt,args),("int64_t",["uint64_t","const uint8_t *","size_t","CType *","size_t","float *"]))
        self.assertIn('int64_t (*)(uint64_t, const uint8_t *, size_t, CType *, size_t, float *)',
                      c_assert("c_f",rt,args))

    def test_exact_callback_marker_and_flat_view(self):
        fn=self.function('fn f(a:Option<std.ffi.CFn<Marker>>) = "c_f"')
        self.assertEqual(callback_marker(fn.params[0].ty,"demo"),"demo.Marker")
        self.assertEqual(contract(fn,"demo",{},{"demo.Marker":("uint64_t",["const CType *"])}),
                         ("void",["uint64_t (*)(const CType *)"]))
        with self.assertRaises(TargetError):contract(fn,"demo",{},{"other.Marker":("void",[])})
        self.assertEqual(contract(self.function('fn call(x:T) -> u32 = "f"'),
                                  "demo",{"demo.T":"CType"}),("uint32_t",["const CType *"]))

    def test_raw_rust_declaration_types(self):
        records={"CType":"Abi_demo_T"}
        self.assertEqual(rust_foreign_type("size_t",records),"usize")
        self.assertEqual(rust_foreign_type("const CType *",records),"*const Abi_demo_T")
        self.assertEqual(rust_foreign_type("float *",records),"*mut f32")
        self.assertEqual(rust_foreign_type("uint64_t (*)(uint64_t, const CType *, uint64_t)",records),
                         'Option<unsafe extern "C" fn(u64, *const Abi_demo_T, u64) -> u64>')
        for bad in ("unknown", "const Other *", "void *", "u64[2]", "uint64_t (*)(,float)"):
            with self.subTest(bad=bad):
                with self.assertRaises(TargetError):rust_foreign_type(bad,records)

    def test_unsupported_unchecked_shapes_refused(self):
        for sig in ('fn f(move x:u64) = "c_f"','fn f(x:Unverified) = "c_f"',
                    'fn f(x:str) = "c_f"','fn f()->str = "c_f"','fn f(x:[Foreign]) = "c_f"'):
            with self.subTest(sig=sig):
                with self.assertRaises(TargetError):contract(self.function(sig),"demo",{})
        with self.assertRaises(TargetError):c_assert("f); bad(", "void",[])

    def test_layout_digest_is_an_input_contract(self):
        files={"a.h":b"header","src/t.blood":b"source"}
        row={"revision":"pin","c_and_rust_compiled":True,"header_sha256":{"a.h":digest(files["a.h"])},
             "types":{"demo.T":{"status":"layout-verified","source":"src/t.blood",
                                "source_sha256":digest(files["src/t.blood"]),"c_type":"CType"}}}
        self.assertEqual(verified_layouts(files,row,"pin"),{"demo.T":"CType"})
        for changed in ("a.h","src/t.blood"):
            with self.assertRaises(TargetError):verified_layouts(dict(files,**{changed:b"stale"}),row,"pin")

    def test_production_symbol_inventory_excludes_tests(self):
        data=b'''namespace demo
extern service S {
    @c_symbol("c_callback") fn cb() -> std.ffi.CFn<Marker>
}
@c_fn("c_callback")
pub fn cb_impl(x:u64)->u64 { x }
'''
        services,exports,providers=foreign_items({"src/base.blood":data,"src/base_tests.blood":data},["src/"])
        self.assertEqual(len(services),1)
        self.assertEqual(len(exports["c_callback"]),1)
        self.assertEqual(len(providers["demo.Marker"]),1)


if __name__=="__main__":unittest.main()
