"""Offline input-preparation invariants; no repository/network/native access."""
import tempfile
import unittest
from pathlib import Path
import prepare_original as p


class OriginalCliPinsTest(unittest.TestCase):
    def test_source_and_workspace_digests(self):
        pins, source = p.pins()
        self.assertEqual(2267, len(source))
        self.assertEqual(681, sum(k.startswith('std/') for k in source))
        self.assertEqual(1646, pins['workspace_digest_source_count'])
        self.assertEqual(p.sha(p.SOURCE_PROJECTION), source['workspace.blood'])
        self.assertEqual('913dcb55782987d8e1cbff91fbcaffc08ad74278b19132eeb3770b427a60128e',
                         pins['workspace_sha256'])

    def test_exact_selected_context(self):
        pins, source = p.pins()
        self.assertEqual(15,len(pins['files']))
        self.assertEqual({r['relative'] for r in pins['files']},
                         {r for g in pins['raw_groups'] for r in g['files']})
        for row in pins['files']:
            self.assertEqual(source[row['relative']],row['source_sha256'])
        rows=[r for r in pins['files'] if r['relative']=='src/cli_args.blood']
        self.assertEqual(1,len(rows))
        self.assertEqual('e71a6060271c112c760615efb3006e7314d0ea3ace9a59a0ab3fad5195a4d566',
                         rows[0]['facts_sha256'])

    def test_missing_workspace_or_report_refuses(self):
        pins,source=p.pins()
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises((ValueError,FileNotFoundError)):
                p.verify_workspace(Path(tmp),source,pins)
            with self.assertRaises((ValueError,FileNotFoundError)):
                p.verify_reports(Path(tmp),pins['files'])

    def test_strict_json_and_path(self):
        self.assertFalse(p.path_is_relative('../outside'))
        self.assertFalse(p.path_is_relative('/root'))
        self.assertFalse(p.path_is_relative('.git/config'))
        with self.assertRaises(ValueError):
            p.read_json(b'{"version":1,"version":2}')


if __name__=='__main__':
    unittest.main()
