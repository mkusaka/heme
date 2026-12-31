"""Synthetic expanded C literal and exact assertion controls; no compiler execution."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from target_closure import TargetError
from abi_derived_layout import literal_c_decl, extracted_contract


SOURCE=b"namespace ui\n@repr(C, nopad) @derive(abi.C) pub struct Capabilities { bits: u64 }\n"
LAYOUT=dict(size=8,align=8,offsets={"bits":0},variants=[])
C='typedef struct Capabilities { uint64_t bits; } Capabilities;\n_Static_assert(sizeof(Capabilities) == 8, "s");\n_Static_assert(_Alignof(Capabilities) == 8, "a");\n_Static_assert(offsetof(Capabilities, bits) == 0, "o");\n'


def report(c=C,source=None):
    binding="ui.C_for_Capabilities"
    if source is None:
        source="namespace ui\nimpl abi.C for Capabilities { fn c_decl(probe: Option<Capabilities>) -> str { "+json.dumps(c)+" } }\n"
    return dict(target="ui.Capabilities",binding="ui.Capabilities",count=1,
                items=[dict(name=binding,binding=binding,source=source,error=None)])


class DerivedLayoutTests(unittest.TestCase):
    def test_literal_uses_actual_escaped_text_and_complete_layout_assertions(self):
        c,source=literal_c_decl(SOURCE,json.dumps(report()).encode(),"ui.Capabilities")
        self.assertEqual(c,C)
        extracted_contract(c,"Capabilities",LAYOUT)
        self.assertIn("fn c_decl",source)

    def test_incomplete_wrong_or_interpolated_derive_is_refused(self):
        for bad in (dict(report(),count=True),dict(report(),target="ui.Other"),
                    dict(report(),items=[]),report(c="#include </other>\n"+C),
                    report(source='namespace ui\nimpl abi.C for Capabilities { fn c_decl(probe: Option<Capabilities>) -> str { "a $unexpected" } }')):
            with self.assertRaises((ValueError,TargetError)):
                literal_c_decl(SOURCE,json.dumps(bad).encode(),"ui.Capabilities")
        for bad in (C.replace("sizeof(Capabilities) == 8","sizeof(Capabilities) == 16"),
                    C.replace("_Static_assert(offsetof(Capabilities, bits) == 0, \"o\");\n",""),
                    C+C.replace("bits","extra")):
            with self.assertRaises(TargetError):extracted_contract(bad,"Capabilities",LAYOUT)


if __name__=="__main__":unittest.main()
