"""Static host inventory does not invoke a compiler, linker or host process."""
import sys
from pathlib import Path
import unittest
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from host_inventory import inventory_package,entry_details


class HostInventoryTests(unittest.TestCase):
    def test_entry_providers_and_real_abi_declarations(self):
        files={
            "app/package.blood":b'Package { name:"app", version:"0.1.0", entry:"app.main", caps:[] }',
            "app/main.blood":b'''namespace app
@repr(C,nopad) @derive(abi.C, Copy)
pub struct Arguments { pub width:u64 }
pub extern service Host { fn ask(width:u64)->u64 = "real_host_ask" }
pub layer Live = { Host }
pub fn main()->u64 { provide { Live } { Host.ask(2) } }
''',
            "app/one.blood":b'namespace app.one\npub fn collide()->u64 { 1 }',
            "app/two.blood":b'namespace app.two\npub fn collide()->u64 { 2 }'
        }
        package={"path":"app","deps":[]}
        row=inventory_package(files,package)
        self.assertEqual(row["parse_errors"],[])
        self.assertEqual(row["extern_services"][0]["full"],"app.Host")
        self.assertEqual(row["extern_services"][0]["methods"][0]["symbol"],"real_host_ask")
        self.assertEqual(row["abi_derives"][0]["full"],"app.Arguments")
        self.assertTrue(row["abi_derives"][0]["requires_compiler_expansion"])
        self.assertEqual(row["potential_flatten_collisions"][0]["short_name"],"collide")
        entry=entry_details(files,package,{"app":row})
        self.assertEqual(entry["full"],"app.main")
        self.assertFalse(entry["compiler_resolved"])
        self.assertEqual(entry["provided_layers"][0]["layers"][0]["classification"],"bundles")
        self.assertEqual(entry["provided_layers"][0]["layers"][0]["matches"][0]["layers"],["Host"])


if __name__=="__main__":unittest.main()
