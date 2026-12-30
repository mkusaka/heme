"""Offline contract tests for the Blood release updater."""
import argparse
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import regenerate
import update


class UpdateTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name).resolve()
        self.tag = 'v1.2.3'
        self.checks = '\n'.join(f'{i!s:0>64}  blood-1.2.3-{host}.tar.gz'
                                for i, host in enumerate(update.HOSTS, 1))

    def test_annotated_and_lightweight_tags(self):
        ref = f'refs/tags/{self.tag}'
        line = 'a' * 40 + '\t' + ref
        self.assertEqual(update.resolve_tag(line, self.tag), 'a' * 40)
        peeled = 'b' * 40 + '\t' + ref + '^{}'
        self.assertEqual(update.resolve_tag(line + '\n' + peeled, self.tag), 'b' * 40)
        for bad in ('', line + '\n' + line, line + '-rc1', peeled):
            with self.assertRaises(ValueError):
                update.resolve_tag(bad, self.tag)

    def test_bad_manifest_never_writes_pin(self):
        pin = self.base / 'upstream.toml'
        original = (update.ROOT / update.PIN).read_text()
        pin.write_text(original)
        for bad in ('', self.checks[1:], self.checks + '\n' + self.checks,
                    self.checks.replace('1.2.3', '1.2.4')):
            with patch.object(update, 'output', side_effect=['c' * 40 + '\trefs/tags/v1.2.3', bad]):
                with self.assertRaises(ValueError):
                    update.pin(pin, self.tag)
            self.assertEqual(pin.read_text(), original)

    def test_pin_and_tool_versions_preserve_other_fields(self):
        pin = self.base / 'upstream.toml'
        shutil.copyfile(update.ROOT / update.PIN, pin)
        old = update.tomllib.loads(pin.read_text())
        with patch.object(update, 'output', side_effect=['c' * 40 + '\trefs/tags/v1.2.3', self.checks]):
            result = update.pin(pin, self.tag)
        self.assertEqual(result['tool'], old['tool'])
        self.assertEqual(result['commit'], 'c' * 40)
        self.assertEqual(result['toolchain']['macos-arm64'], '3'.zfill(64))
        with patch.object(update, 'output', side_effect=[t['blood'] + ' 4.5.6' for t in result['tool']]):
            update.versions(pin, result['tool'], self.base)
        for t in result['tool']:
            t['version'] = '4.5.6'
        self.assertEqual(update.tomllib.loads(pin.read_text()), result)
        with patch.object(update, 'output', side_effect=AssertionError('network on pinned tag')):
            self.assertEqual(update.pin(pin, self.tag), result)

    def test_snapshot_patch_contains_only_new_changes(self):
        checkout = self.base / 'checkout'
        checkout.mkdir()
        update.output('git', 'init', '-q', cwd=checkout)
        path = checkout / 'README.md'
        path.write_text('base\n')
        update.output('git', 'add', '.', cwd=checkout)
        path.write_text('local edits\n')
        job = update.Update(self.base, self.base / 'blood')
        update.snapshot(checkout, job.root)
        self.assertEqual((job.root / 'README.md').read_text(), 'local edits\n')
        (job.root / 'README.md').write_text('candidate\n')
        (job.root / 'new.rs').write_text('new file\n')
        update.output('git', 'add', 'README.md', cwd=job.root)
        self.assertEqual(job.finish(), 0)
        self.assertEqual(path.read_text(), 'local edits\n')
        update.output('git', 'apply', self.base / 'update.patch', cwd=checkout)
        self.assertEqual(path.read_text(), 'candidate\n')
        self.assertEqual((checkout / 'new.rs').read_text(), 'new file\n')

    def test_package_is_not_partly_installed(self):
        dest = self.base / 'crates/heme-wc/src'
        out = self.base / 'packages/hwc/patched'
        names = self.base / 'scripts/blood2rs/names'
        for p in (dest, out, names):
            p.mkdir(parents=True)
        original = '//! `apps/bwc/main.blood`.\nold\n'
        (dest / 'main.rs').write_text(original)
        (dest / 'lib.rs').write_text('manual\n')
        (out / 'main.rs').write_text(original.replace('old', 'new'))
        (out / 'lib.rs').write_text('collision\n')
        (out / 'mods.rs').write_text('do not install\n')
        (out / 'used.txt').write_text('type Test')
        def install(issues):
            regenerate.install(self.base, self.base / 'packages', {'package': 'hwc', 'issues': issues})
            return issues
        self.assertTrue(install([]))
        self.assertEqual((dest / 'lib.rs').read_text(), 'manual\n')
        (out / 'lib.rs').unlink()
        self.assertTrue(install(['unresolved']))
        self.assertEqual((dest / 'main.rs').read_text(), original)
        self.assertFalse((names / 'hwc.txt').exists())
        self.assertFalse(install([]))
        self.assertFalse((dest / 'mods.rs').exists())
        self.assertIn('new', (dest / 'main.rs').read_text())
        self.assertEqual((names / 'hwc.txt').read_text(), 'type Test\n')

    def test_maps_surface_unexplained_omissions(self):
        job = update.Update(self.base, self.base / 'blood')
        docs = job.root / 'docs/tools'
        docs.mkdir(parents=True)
        (docs / 'hwc.md').write_text('Known test: requires a compile-time deriver.')

        def map_output(name, *args):
            (job.logs / (name + '.log')).write_text(
                'LOST apps/bwc/x.blood Known test missing\n'
                'LOST apps/bwc/x.blood New case missing\n')
            return True

        with patch.object(job, 'step', side_effect=map_output):
            job.test_maps([{'binary': 'hwc', 'source': 'apps/bwc', 'crate': 'heme-wc'}])
        self.assertEqual(job.report['unmatched_tests']['hwc'], ['Known test', 'New case'])
        self.assertEqual(job.report['issues'], ['hwc: port or document missing test: New case'])

    def test_repaired_candidate_is_verified_not_overwritten(self):
        job = update.Update(self.base, self.base / 'blood')
        pin = job.root / update.PIN
        pin.parent.mkdir(parents=True)
        shutil.copyfile(update.ROOT / update.PIN, pin)
        upstream = update.tomllib.loads(pin.read_text())
        report = self.base / 'report.json'
        original = {'after': upstream['commit'], 'packages': list(update.edits.AT),
                    'issues': ['manual correction needed']}
        report.write_text(json.dumps(original))
        args = argparse.Namespace(tag=upstream['tag'], resume=self.base, stop_after='verify', benchmark=False)
        with patch.object(job, 'step', return_value=True), patch.object(job, 'verify') as verify, \
                patch.object(update, 'output', return_value=''), patch.object(job, 'generate') as generate:
            job.prepare(args)
            verify.assert_called_once_with('verify', False, upstream['tool'])
            generate.assert_not_called()
            args.tag = 'v9.9.9'
            with self.assertRaises(ValueError):
                job.prepare(args)
        self.assertEqual(json.loads(report.read_text()), original)

    def test_ci_can_restore_only_binaries_and_marker(self):
        host = {('Linux', 'x86_64'): 'linux-x86_64', ('Linux', 'aarch64'): 'linux-arm64',
                ('Darwin', 'arm64'): 'macos-arm64'}[platform.system(), platform.machine()]
        upstream = update.tomllib.loads((update.ROOT / update.PIN).read_text())
        key = ' '.join([upstream['tag'], upstream['commit'], host, upstream['toolchain'][host]])
        (self.base / '.heme-pin').write_text(key + '\n')
        (self.base / 'bin').mkdir()
        (self.base / 'bin/bwc').touch(mode=0o755)
        subprocess.run([update.ROOT / 'scripts/build-blood.sh', self.base, 'hwc'], check=True,
                       env=dict(os.environ, HEME_BLOOD_SOURCES='0', PATH='/usr/bin:/bin'))
        self.assertFalse((self.base / 'src').exists())

    def test_stale_oracle_is_rejected_before_cache_hit(self):
        (self.base / 'bin').mkdir()
        fake = self.base / 'bin/bwc'
        fake.touch(mode=0o755)
        (self.base / '.heme-pin').write_text('another version\n')
        p = subprocess.run([update.ROOT / 'scripts/build-blood.sh', self.base, 'hwc'],
                           capture_output=True, text=True)
        self.assertNotEqual(p.returncode, 0)
        self.assertIn('stale or unidentified', p.stderr)


if __name__ == '__main__':
    unittest.main()
