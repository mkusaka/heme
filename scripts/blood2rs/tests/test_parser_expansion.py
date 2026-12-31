"""Saved-show adapter tests. Reports are synthetic, never executed or trusted as fixtures."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

TOOLS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(TOOLS))
import bparse
import parser_expansion as ex

SOURCE = b'namespace ui\n@derive(abi.C, abi.Metal, Copy) pub struct Row { value: u32 }'


def generated(name='C', target='Row', trait_ns='abi'):
    key = f'ui.{name}_for_{target}'
    code = ('namespace ui\n'
            f'impl {trait_ns}.{name} for ui.{target} {{\n'
            f'    fn describe(probe: std.Option<ui.{target}>) -> str {{ "\\n値\\n" }}\n'
            '}\n')
    return dict(binding=key, name=key, source=code, error=None)


def entry(target='Row', *items):
    return dict(target=f'ui.{target}', binding=f'ui.{target}', count=len(items), items=items)


def read(record, source=SOURCE, require=('abi.C', 'abi.Metal'), **kwargs):
    report = record if isinstance(record, bytes) else json.dumps(record).encode()
    options = dict(source_sha256=sha256(source).hexdigest(), report_sha256=sha256(report).hexdigest())
    options.update(kwargs)
    return ex.read_expansions(source, report, require=require, **options)


class SavedExpansions(unittest.TestCase):
    def test_one_target_retains_unmodified_sources_and_reports_extra_traits(self):
        c, m, copy = generated(), generated('Metal'), generated('Copy', trait_ns='std')
        rows = read(entry('Row', c, m, copy))
        self.assertEqual([i.trait for i in rows], ['abi.C', 'abi.Metal', 'std.Copy'])
        self.assertEqual(rows[0].source, c['source'])
        self.assertEqual(rows[0].binding, 'ui.C_for_Row')
        self.assertEqual(rows[0].methods, ('describe',))

    def test_multiple_unordered_targets(self):
        source = SOURCE + b'\n@derive(abi.C) pub enum Direction { Left, Right }'
        second = entry('Direction', generated(target='Direction'))
        first = entry('Row', generated('Metal'), generated())
        rows = read(dict(ok=True, count=2, items=[second, first]), source)
        self.assertEqual([i.target for i in rows], ['ui.Direction', 'ui.Row', 'ui.Row'])
        for bad in (dict(ok=False, count=2, items=[second, first]),
                    dict(ok=True, count=2, items=[first, first]),
                    dict(ok=True, count=1, items=[first]),
                    dict(ok=True, count=2, items=[second, first], missing=['ui.Direction'])):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                read(bad, source)

    def test_wrong_identity_incomplete_bad_or_duplicate_json(self):
        c, m = generated(), generated('Metal')
        good = entry('Row', c, m)
        for key in ('source_sha256', 'report_sha256'):
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, 'digest'):
                read(good, **{key:'0'*64})
        for bad in (dict(good, count=True), dict(good, target='other.Row'),
                    dict(good, binding='ui.Missing'), entry('Row', c),
                    entry('Row', c, m, c), entry('Row', c, dict(m, error='refused')),
                    entry('Row', generated(trait_ns='other'), m),
                    entry('Row', c, m, generated('Extra')),
                    entry('Row', generated(target='Other'), m),
                    entry('Row', dict(c, name='ui.Wrong', binding='ui.Wrong'), m),
                    b'{"target":"ui.Row","target":"ui.Other","items":[]}'):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                read(bad)

    def test_unsupported_generated_code_is_not_discarded(self):
        c, m = generated(), generated('Metal')
        for wrong in ('', 'fn f() {}', c['source'] + 'fn extra() {}',
                      'namespace ui\nimpl abi.C for Row {}',
                      'namespace ui\nimpl abi.C for Row { fn x(); }',
                      'namespace ui\nimpl abi.C for Row { fn x() { quote { $text } } }',
                      'namespace ui\nimpl abi.C for Row { fn x() {} fn x() {} }'):
            with self.subTest(wrong=wrong), self.assertRaises((bparse.SyntaxErr, ValueError)):
                read(entry('Row', dict(c, source=wrong), m))

    def test_requires_literal_trait_paths_and_real_sites(self):
        for source in (b'@derive(abi.C, abi.C) pub struct Row {}',
                       b'@derive(abi.C + Other) pub struct Row {}',
                       b'@derive(abi.C) pub struct Row<T> {}',
                       b'@derive(other.C) pub struct Row {}',
                       b'@derive(abi.C) pub fn row() {}'):
            with self.subTest(source=source), self.assertRaises(ValueError):
                ex.requested_targets(source, source_sha256=sha256(source).hexdigest(), require=['abi.C'])

    def test_cli_only_outputs_identity_metadata(self):
        report = json.dumps(entry('Row', generated(), generated('Metal'))).encode()
        with tempfile.TemporaryDirectory() as tmp:
            source, saved = Path(tmp) / 'src.blood', Path(tmp) / 'out.json'
            source.write_bytes(SOURCE)
            saved.write_bytes(report)
            out = subprocess.run([sys.executable, '-B', str(TOOLS / 'parser_expansion.py'),
                                  str(source), str(saved), '--source-sha256', sha256(SOURCE).hexdigest(),
                                  '--report-sha256', sha256(report).hexdigest(),
                                  '--require', 'abi.C', '--require', 'abi.Metal'],
                                 capture_output=True, check=True)
            inventory = subprocess.run([sys.executable, '-B', str(TOOLS / 'parser_expansion.py'),
                                        str(source), '--source-sha256', sha256(SOURCE).hexdigest(),
                                        '--require', 'abi.C', '--require', 'abi.Metal', '--targets-only'],
                                       capture_output=True, check=True)
            self.assertEqual(json.loads(inventory.stdout), {'ui.Row': ['abi.C', 'abi.Metal']})
            self.assertEqual(set(Path(tmp).iterdir()), {source, saved})
            rows = json.loads(out.stdout)
            self.assertEqual(rows[0]['generated_sha256'], sha256(generated()['source'].encode()).hexdigest())
            self.assertNotIn('source', rows[0])
            self.assertEqual([i['trait'] for i in rows], ['abi.C', 'abi.Metal'])


if __name__ == '__main__':
    unittest.main()
