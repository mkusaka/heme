"""Synthetic source-recipe controls, not Blood/compiler/Rust execution."""
import copy,json,unittest
from pathlib import Path
from prepare_cli_probe import CASES_SHA, TEST_SHA,sha,test_source
from prepare_cli_conversion_manifest import parse, NORMALIZED, ALLOWED
from prepare_native_snapshot import flat,MANIFEST_SHA,PATCH_SHA
from generate_cli_probe_rust_tests import harness
ROOT=Path(__file__).parent

class ConsumerSourceControls(unittest.TestCase):
    def setUp(self):
        b=(ROOT/'cli-cases.json').read_bytes()
        self.assertEqual(sha(b),CASES_SHA)
        self.c=json.loads(b)
    def test_exact_synthetic_blood_source(self):
        self.assertEqual(sha(test_source(self.c)),TEST_SHA)
    def test_reject_missing_case(self):
        c=copy.deepcopy(self.c);c['positive_flags'].pop()
        with self.assertRaises(ValueError):test_source(c)
    def test_reject_duplicate_case(self):
        c=copy.deepcopy(self.c);c['positive_flags'][1]=c['positive_flags'][0]
        with self.assertRaises(ValueError):test_source(c)
    def test_reject_nonoriginal_variant(self):
        c=copy.deepcopy(self.c);c['problem_cases'][0][0]='NotOriginal'
        with self.assertRaises(ValueError):test_source(c)
    def test_exact_rust_input_count(self):
        self.assertEqual(harness('cli_takes_value',self.c).count(b'assert_eq!'),40)
        self.assertEqual(harness('cli_problem_text',self.c).count(b'assert_eq!'),6)
    def test_reject_unknown_rust_root(self):
        with self.assertRaises(ValueError):harness('main',self.c)
    def test_duplicate_semantic_json_key_refused(self):
        with self.assertRaises(ValueError):parse(b'{"type":1,"type":2}')
    def test_snapshot_patch_and_manifest(self):
        m=(ROOT/'native-v26-verified-emitter-snapshot.json').read_bytes()
        self.assertEqual(sha(m),MANIFEST_SHA)
        self.assertEqual(sha((ROOT/'native-v26-verified-emitter-snapshot.patch').read_bytes()),PATCH_SHA)
        d=json.loads(m)
        self.assertEqual(len(flat(d['preimage_sha256'])),7)
        self.assertEqual(len(flat(d['postimage_sha256'])),7)
        self.assertEqual(len(d['changed_paths']),5)
    def test_refuse_outside_native_root(self):
        with self.assertRaises(ValueError):flat({'scripts/blood2rs/native/stage/main.blood':'a'*64})
    def test_fixed_first_two_facts_pins(self):
        self.assertEqual(set(NORMALIZED),set(ALLOWED[:2]))
        self.assertTrue(all(len(x)==64 for x in NORMALIZED.values()))

class AdditionalClassifierSourceControls(unittest.TestCase):
    def test_exact_additional_case_source(self):
        from generate_cli_related_rust_tests import CASES_SHA as PIN, harness
        from prepare_cli_related_probe import test_source
        raw=(ROOT/'cli-related-cases.json').read_bytes()
        self.assertEqual(sha(raw),PIN)
        c=json.loads(raw)
        self.assertEqual(harness(c).count(b'assert_eq!'),45)
        self.assertEqual(sha(test_source(c)),'81d854b9728c5422f7ee63b5552f4b0291bbd39713801a3c568f382f9ff811b2')

if __name__=='__main__':unittest.main()
