"""A mutable slice and a later scalar read can borrow disjoint fields directly."""
import os
import sys
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import bparse
import b2r


class DisjointArguments(unittest.TestCase):
    def setUp(self):
        source = """namespace demo
pub struct Module { pub size: u32 }
pub struct Memory { pub data: Bytes }
pub struct Table {
    pub data: Vec<Module>,
    pub input: Vec<u64>,
    pub buffer: Vec<u64>,
    pub memories: Vec<Memory>,
    pub fallback: Bytes,
}
pub fn Table.feed(mut t: Table, i: u64, size: u64) {
    forward(mut t.input[0u64], mut t.buffer[i..i + 256u64],
            mut t.memories[i].data.slice_mut(0u64, size), t.data[i].size.to_u64())
}
"""
        items, tokens = bparse.parse_src(source, strict=True)
        self.args = items[-1].body.stmts[0].e.args
        self.codes = [
            '&mut self.input[0]',
            '&mut self.buffer[i as usize..(i + 256) as usize]',
            '&mut self.memories[i as usize].data[..size as usize]',
            'self.data[i as usize].size as u64',
        ]
        structs = {it.name:it for it in items[:-1]}
        world = SimpleNamespace(pkg={'test.blood':(items,tokens)}, norm=lambda ty:ty,
                                struct=structs, user=set(structs))
        self.emit = b2r.Emit(world, 'test.blood')
        self.emit.env = [{'t': (b2r.P('Table'), 'mref', 'self'),
                          'i': (b2r.U64, 'place', 'i'), 'size': (b2r.U64, 'place', 'size')}]
        self.emit.viewof = {}

    def direct(self, strict=True):
        with patch.dict(os.environ, {'B2R_STRICT_SOURCE':'1' if strict else '0'}), \
                patch.object(b2r, 'CONF', b2r.Conf('demo', 'src', 'demo')):
            return self.emit.disjoint_field_args(self.args, self.codes, {3})

    def test_guarded_in_order(self):
        self.assertTrue(self.direct())
        self.assertFalse(self.direct(False))
        self.args[2].e.f.e = bparse.N('dot', e=bparse.N('name', v='t'), name='fallback')
        self.codes[2] = '&mut self.fallback[..size as usize]'
        self.assertTrue(self.direct())

    def test_same_first_field_refused(self):
        self.args[0].e.e.name = 'data'
        self.codes[0] = '&mut self.data[0]'
        self.assertFalse(self.direct())

    def test_general_call_or_computed_index_refused(self):
        self.args[2].e.f.name = 'fetch'
        self.assertFalse(self.direct())
        self.args[2].e.f.name = 'slice_mut'
        self.args[1].e.b = bparse.N('call', f=bparse.N('name', v='tick'))
        self.assertFalse(self.direct())

    def test_alias_or_root_borrow_refused(self):
        self.emit.viewof['t'] = 'other'
        self.assertFalse(self.direct())
        self.emit.viewof.clear()
        self.args[0].e = bparse.N('name', v='t')
        self.codes[0] = '&mut self'
        self.assertFalse(self.direct())


if __name__ == '__main__':
    unittest.main()
