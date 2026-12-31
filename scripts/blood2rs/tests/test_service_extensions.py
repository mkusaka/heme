"""Service helpers are checked functions, not Rust inherent methods on traits."""
import os
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import bparse
import b2r

API = """namespace demo
pub enum Error { Missing }
pub service Store {
    fn write(n: u64) -> u64 fails { Error }
}
"""
HELPERS = """namespace demo
pub fn Store.set(n: u64) -> u64 needs { Store } fails { Error } {
    Store.write(n)?
}
priv fn Store.save(n: u64) -> u64 needs { Store } fails { Error } {
    demo.Store.set(n)?
}
"""


def generate(files, strict=True, ext=None):
    src = {name: bparse.parse_src(text, strict=True) for name, text in files.items()}
    deps = {ns: [('api.blood', bparse.parse_src(text, sig=True, strict=True))]
            for ns, text in (ext or {}).items()}
    conf = b2r.Conf('demo', 'src', 'demo', ext={ns:'linked' for ns in deps})
    with patch.dict(os.environ, {'B2R_STRICT_SOURCE': '1' if strict else '0'}), \
            patch.object(b2r, 'CONF', conf), \
            patch.object(b2r, 'load', return_value=([], src, deps)):
        world = b2r.World()
        result = {}
        for filename in files:
            emit = b2r.Emit(world, filename)
            emit.msgs = []
            result[filename] = emit.file_out()
            if emit.msgs:
                raise ValueError(emit.msgs)
        return result


class ServiceHelpers(unittest.TestCase):
    def test_separate_file_dispatch_visibility_and_fallibility(self):
        result = generate({'api.blood':API, 'ext.blood':HELPERS})
        api, ext = result['api.blood'], result['ext.blood']
        self.assertIn('pub trait Store:', api)
        self.assertIn('STORE.active()', api)
        self.assertIn('pub use super::__b2r_extension_5_Store_set::set;', api)
        self.assertIn('pub(crate) use super::__b2r_extension_5_Store_save::save;', api)
        self.assertNotIn('fn set(', api)
        self.assertNotIn('impl Store', ext)
        self.assertIn('pub fn set(n: u64) -> Result<u64, Error>', ext)
        self.assertIn('store::write(n)', ext)
        self.assertIn('store::set(n)', ext)

    def test_legacy_and_ordinary_type(self):
        src = API + HELPERS.split('namespace demo')[1].split('priv fn')[0]
        self.assertIn('impl Store', generate({'all.blood':src}, strict=False)['all.blood'])
        data = """namespace demo
pub struct Point { pub x: u64 }
pub fn Point.first(x: u64) -> Point { Point { x } }
"""
        self.assertIn('impl Point', generate({'point.blood':data})['point.blood'])

    def test_ambiguous_binding_rejected(self):
        with self.assertRaisesRegex(ValueError, 'ambiguous service function'):
            generate({'api.blood':API, 'a.blood':HELPERS, 'b.blood':HELPERS})
        with self.assertRaisesRegex(ValueError, 'ambiguous service function'):
            generate({'api.blood':API, 'a.blood':HELPERS.replace('Store.set','Store.write')})

    def test_external_dispatch_and_helpers_use_the_service_module(self):
        ext = (API + HELPERS.split('namespace demo')[1]).replace('demo', 'devices')
        src = """namespace demo
pub fn go(n: u64) -> u64 needs { devices.Store } fails { devices.Error } {
    let first = devices.Store.write(n)?
    devices.Store.set(first)?
}
"""
        rust = generate({'caller.blood':src}, ext={'devices':ext})['caller.blood']
        self.assertIn('linked::store::write(n)?', rust)
        self.assertIn('linked::store::set(first)', rust)

    def test_unknown_helper_is_not_silently_accepted(self):
        with self.assertRaisesRegex(ValueError, 'service fn'):
            generate({'api.blood':API, 'a.blood':HELPERS.replace('Store.write', 'Store.absent')})


if __name__ == '__main__':
    unittest.main()
