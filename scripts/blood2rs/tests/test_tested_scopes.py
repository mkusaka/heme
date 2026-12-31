from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
from unittest.mock import patch
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import tested_scopes as suite


class TestedScopes(unittest.TestCase):
    def args(self, root):
        return ["tested_scopes.py", "--source", str(root / "source"),
                "--compiler", str(root / "blood"), "--blood", str(root / "checkout"),
                "--out", str(root / "out")]

    def test_default_does_not_create_or_execute(self):
        with TemporaryDirectory() as d, patch("tested_scopes.subprocess.run") as run:
            root = Path(d)
            with patch.object(sys, "argv", self.args(root)), redirect_stdout(StringIO()) as stream:
                suite.main()
            run.assert_not_called()
            self.assertFalse((root / "out").exists())
            jobs = json.loads(stream.getvalue())
            self.assertEqual(list(jobs), ["features", "combined", "graph"])
            self.assertEqual(jobs["features"].count("--slice"), 5)
            self.assertEqual(jobs["combined"].count("--target"), 5)
            self.assertIn("--verify", jobs["combined"])
            self.assertNotIn("--release", jobs["combined"])
            self.assertIn("plugin.host", jobs["graph"])
            self.assertIn("--release", jobs["graph"])
            self.assertIn("--verify", jobs["graph"])

    def test_no_green_summary_for_partial_failure(self):
        with TemporaryDirectory() as d, patch("tested_scopes.subprocess.run") as run:
            root = Path(d)
            run.side_effect = [SimpleNamespace(returncode=0), SimpleNamespace(returncode=1)]
            with (patch.object(sys, "argv", self.args(root) + ["--verify"]),
                  self.assertRaises(SystemExit), redirect_stderr(StringIO())):
                suite.main()
            self.assertEqual(run.call_count, 2)
            summary = json.loads((root / "out/summary.json").read_bytes())
            self.assertEqual(summary["status"], "incomplete")
            self.assertEqual(summary["completed"], ["features"])
            self.assertEqual(summary["current"], "combined")

    def test_only_distinct_real_profiles(self):
        with patch("tested_scopes.summarize") as check:
            runs = [{"profile": "dev"}] * 6 + [{"profile": "release"}]
            valid = dict(repeated_executions=0, paired_executions=7, distinct_original_tests=7, runs=runs)
            check.return_value = valid
            self.assertEqual(suite.collect(Path(".")), valid)
            self.assertEqual(len(check.call_args.args[0]), 7)
            for change in [dict(repeated_executions=1), dict(runs=runs[:-1]),
                           dict(distinct_original_tests=4), dict(runs=runs[::-1])]:
                check.return_value = {**valid, **change}
                with self.assertRaises(suite.TargetError):
                    suite.collect(Path("."))
