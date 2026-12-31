"""Pure package-boundary witnesses only; no invented compiler resolution."""
from hashlib import sha256
from pathlib import Path
import sys
import unittest
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from sibling_private import UserPackageScope, ScopeError
from namespace_plan import NamespacePlan, Unit, Key, Context


class UserScopeTest(unittest.TestCase):
    def sample(self):
        manifest=b'Workspace{toolchain:"0.0.28",members:["src","src/sub","libs/x","std"]}'
        files={'workspace.blood':manifest}
        for root,name in (('src','app'),('src/sub','sub'),('libs/x','lib'),('std','std')):
            files[root+'/package.blood']=('Package{name:"'+name+'",caps:[]}').encode()
        scope=UserPackageScope(files.get,'a'*64)
        return files,scope

    def test_longest_explicit_root_and_platform_not_inferred(self):
        _,p=self.sample()
        self.assertEqual(p.owner_root('src/search/a.blood'),'src')
        self.assertEqual(p.owner_root('src/sub/m.blood'),'src/sub')
        self.assertEqual(p.owner_root('libs/x/a.blood'),'libs/x')
        self.assertIsNone(p.owner_root('std/core.blood'))
        self.assertIsNone(p.owner_root('compiler/evil.blood'))
        self.assertIsNone(p.owner_root('src2/a.blood'))

    def test_same_lexical_name_not_same_package_when_roots_differ(self):
        _,scope=self.sample()
        data=b'namespace app\npriv fn helper()->u32{1}'
        for file in ('src/sub/b.blood','libs/x/b.blood','std/x.blood'):
            p=NamespacePlan([Unit.parse(file,data)])
            s=p.symbols[Key('value','app.helper',file)]
            self.assertIsNone(scope.prove(Context('src/a.blood','app'),'b'*64,s,'helper'))

    def test_unlisted_nested_package_manifest_prevents_guess(self):
        files,_=self.sample()
        files['src/other/package.blood']=b'Package{name:"other",caps:[]}'
        scope=UserPackageScope(files.get,'a'*64)
        self.assertIsNone(scope.owner_root('src/other/a.blood'))

    def test_manifest_unknowns_duplicates_globals_fail(self):
        files,_=self.sample()
        for m in [b'Workspace{members:["src"]}',
                  b'Workspace{toolchain:"0.0.28",members:["src/*"]}',
                  b'Workspace{toolchain:"0.0.28",members:["../src"]}',
                  b'Workspace{toolchain:"0.0.28",members:["src","src"]}',
                  b'Workspace{toolchain:"0.0.28",members:get_packages()}',
                  b'Workspace{toolchain:"0.0.28",members:["src"],unknown:[]}']:
            with self.subTest(m=m),self.assertRaises(ScopeError):
                UserPackageScope(dict(files,**{'workspace.blood':m}).get,'a'*64)


if __name__=='__main__':unittest.main()
