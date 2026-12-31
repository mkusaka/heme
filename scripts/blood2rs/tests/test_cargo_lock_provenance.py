"""Generated runtime resolution must retain the exact pinned dependencies."""
from pathlib import Path
import sys
import tempfile
import unittest
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from cargo_lock_provenance import verify
from target_closure import TargetError

SOURCE="registry+https://github.com/rust-lang/crates.io-index"
BASE=(f'version=4\n[[package]]\nname="heme-rt"\nversion="0.1.0"\n'
      f'[[package]]\nname="libc"\nversion="1.0.0"\nsource="{SOURCE}"\nchecksum="{"1"*64}"\n').encode()
ACTUAL=BASE+b'[[package]]\nname="native-root"\nversion="0.0.0"\n'


class CargoPinTests(unittest.TestCase):
    def test_exact_subset_and_path_root(self):
        with tempfile.TemporaryDirectory() as d:
            top=Path(d).resolve();repo=top/"heme";crate=top/"target"
            local=repo/"crates/heme-rt/Cargo.toml";local.parent.mkdir(parents=True);local.write_text('[package]\nname="heme-rt"')
            meta={"workspace_root":str(crate),"workspace_members":["root"],"resolve":{"root":"root"},
                  "packages":[{"name":"native-root","version":"0.0.0","id":"root","source":None,"manifest_path":str(crate/"Cargo.toml")},
                    {"name":"heme-rt","version":"0.1.0","id":"rt","source":None,"manifest_path":str(local)},
                    {"name":"libc","version":"1.0.0","id":"libc","source":SOURCE,"manifest_path":str(top/"cache/libc/Cargo.toml")}]}
            result=verify(BASE,ACTUAL,meta,crate,repo)
            self.assertTrue(result["all_dependencies_pinned"])
            self.assertEqual(result["counts"]["external_packages"],1)
            with self.assertRaises(TargetError):verify(BASE,ACTUAL.replace(b'1'*64,b'2'*64),meta,crate,repo)
            meta["packages"][1]["manifest_path"]=str(top/"unexpected/Cargo.toml")
            with self.assertRaises(TargetError):verify(BASE,ACTUAL,meta,crate,repo)

if __name__=="__main__":unittest.main()
