"""The acceptance driver must not count a stage or partial test run as success."""
import sys
from pathlib import Path
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from acceptance import accepted


class AcceptanceTests(unittest.TestCase):
    def test_verified_slice_requires_all_tests(self):
        good={"checked":True,"cargo_check":True,"test_count":7,"verified_tests":7,"verified_test_identities":True,"status":"tested"}
        self.assertTrue(accepted(good,0))
        for update in (dict(verified_tests=6),dict(cargo_check=False),dict(checked=False),
                       dict(status="translated"),dict(status="interrupted"),dict(test_count=0),
                       dict(test_count=True),dict(verified_test_identities=False)):
            self.assertFalse(accepted(dict(good,**update),0),update)
        self.assertFalse(accepted(good,1))
        self.assertFalse(accepted(good,0,profile="release"))
        self.assertFalse(accepted(dict(good,verify_profile="dev"),0,profile="release"))
        self.assertTrue(accepted(dict(good,verify_profile="release"),0,profile="release"))


    def test_stage_is_not_verified(self):
        checked={"checked":True,"status":"checked"}
        self.assertTrue(accepted(checked,0,True))
        self.assertFalse(accepted(checked,0))
        self.assertFalse(accepted(dict(checked,status="incomplete"),0,True))


if __name__=="__main__":
    unittest.main()
