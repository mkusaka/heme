"""Run the generated #[test] functions: run.py only runs program entry points."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1]))
import b2r
import bparse
import paths


class PropTests(unittest.TestCase):
    def test_invalid_prop_attributes(self):
        for head in ('@trials(1) test', '@seed(0) @seed(3) prop', '@trials() prop'):
            with self.subTest(head=head), self.assertRaises(bparse.SyntaxErr):
                bparse.parse_src(head + ' "x" {}')

    def test_generated_properties(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            (d / 'package.blood').write_text('Package { name: "probrun" }\n')
            shutil.copytree(HERE / 'prop', d / 'src')
            subprocess.run([paths.TOOLCHAIN, 'test'], cwd=d, check=True,
                           env=dict(os.environ, BLOOD_TOOLCHAIN='local', BLOOD_TOOLCHAIN_AUTO='0',
                                    BLOOD_CACHE_DIR=paths.BLOOD + '/cache'))
        src = os.path.relpath(HERE / 'prop', paths.PINNED)
        b2r.CONF = b2r.Conf('probrun', src, 'probrun')
        world = b2r.World()
        emit = b2r.Emit(world, 'prop_tests.blood')
        emit.msgs = []
        code = emit.file_out()
        self.assertEqual(emit.msgs, [])
        self.assertEqual(code.count('#[test]'), 3)
        self.assertIn('"probrun.pr default trials", None, 100,', code)
        with tempfile.TemporaryDirectory(dir=paths.WORK) as tmp:
            d = Path(tmp)
            rt = Path(paths.REPO) / 'crates/heme-rt'
            (d / 'Cargo.toml').write_text(f'''[workspace]
[package]
name = "probrun"
version = "0.0.0"
edition = "2024"
[dependencies]
heme-rt = {{ path = "{rt}" }}
''')
            (d / 'src').mkdir()
            (d / 'src/lib.rs').write_text('#![cfg(test)]\nuse heme_rt as rt;\n' + code)
            subprocess.run([*paths.CARGO, 'test', '--lib', '--target-dir', paths.WORK + '/prop-target'],
                           cwd=d, check=True)


if __name__ == '__main__':
    unittest.main(warnings='ignore')
