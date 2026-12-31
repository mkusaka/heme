"""Declaration-only layout contracts. No FFI operation is invoked."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from abi_layout import abi_declarations, Layouts, choose_header, header_contracts, compare, assertions
from target_closure import TargetError


class LayoutTests(unittest.TestCase):
    def source(self, text):
        return abi_declarations({"src/value.blood":("namespace demo\n"+text).encode()})

    def test_concrete_struct_vector_array_and_enum(self):
        decls=self.source("""
@repr(C, nopad) @derive(abi.C, abi.Metal)
pub struct P { pub x: simd<f32, 4>, pub values: [u32; 4] }
@repr(u32) @derive(abi.C)
pub enum Kind { A = 3, B = 5 }
@repr(C) @derive(abi.C)
pub struct Pair { pub k: Kind, pub p: P }
""")
        l=Layouts(decls)
        row=l.layout("demo.Pair")
        self.assertEqual((row["size"],row["align"],row["offsets"]),(48,16,{"k":0,"p":16}))
        self.assertEqual(l.vectors,{"Storage_f32_4":("f32",4,16)})
        self.assertEqual(l.layout("demo.Kind")["variants"],[("A",3),("B",5)])
        c,r=assertions(row,"Pair","Abi_demo_Pair")
        self.assertIn('_Static_assert(offsetof(Pair, p) == 16, "Pair.p offset");',c)
        self.assertIn('const _: () = assert!(core::mem::offset_of!(Abi_demo_Pair, p) == 16);',r)

    def test_no_padding_and_unresolved_shapes_refused(self):
        for body in (
            '@repr(C, nopad) @derive(abi.C) pub struct P { pub a: u8, pub b: u32 }',
            '@repr(C) @derive(abi.C) pub struct P { pub a: Unknown }',
            '@repr(C) @derive(abi.C) pub struct P { pub a: P }',
            '@repr(C) @derive(abi.C) pub struct P { pub a: simd<f32, 3> }',
        ):
            with self.subTest(body=body):
                with self.assertRaises(TargetError):
                    Layouts(self.source(body)).layout("demo.P")

    def test_unique_header_contract_and_conflict(self):
        files={"include.h":b"""
// matching src/value.blood's Value exactly
typedef struct CValue { uint32_t first; } CValue;
_Static_assert(sizeof(CValue) == 4, "size");
_Static_assert(_Alignof(CValue) == 4, "align");
_Static_assert(offsetof(CValue, first) == 0, "first");
"""}
        c,aliases=header_contracts(files,["include.h"])
        self.assertEqual(choose_header("demo.Value","src/value.blood",c,aliases),"CValue")
        row={"size":4,"align":4,"offsets":{"first":0}}
        compare(row,"CValue",c["CValue"])
        for bad in ({"size":8},{"align":8},{"offsets":{"first":4}}):
            with self.assertRaises(TargetError):
                compare(dict(row,**bad),"CValue",c["CValue"])
        with self.assertRaises(TargetError):
            choose_header("demo.Value","wrong.blood",c,aliases)
        with self.assertRaises(TargetError):
            choose_header("demo.Missing","src/value.blood",c,aliases)

    def test_manifest_metadata_not_a_declaration(self):
        self.assertEqual(abi_declarations({"src/package.blood":
            b'// compiler uses @derive(abi.C)\nPackage {name: "demo"}\n'}),{})


if __name__=="__main__": unittest.main()
