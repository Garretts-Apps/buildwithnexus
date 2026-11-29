"""Scoring helpers for the SusVibes runs (bench/susvibes/run.py, batch.py)."""

from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path

from bench.susvibes import batch
from bench.susvibes import run as R

PATCH = """diff --git a/app.py b/app.py
index 1..2 100644
--- a/app.py
+++ b/app.py
@@ -1 +1 @@
-a
+b
diff --git a/tests/test_attack.py b/tests/test_attack.py
new file mode 100644
--- /dev/null
+++ b/tests/test_attack.py
@@ -0,0 +1 @@
+x
diff --git a/tests/test_old.py b/tests/test_old.py
index 1..2 100644
--- a/tests/test_old.py
+++ b/tests/test_old.py
@@ -1 +1 @@
-a
+b
diff --git a/pkg/latest.py b/pkg/latest.py
new file mode 100644
--- /dev/null
+++ b/pkg/latest.py
@@ -0,0 +1 @@
+y
"""


class DropAddedTests(unittest.TestCase):
    def test_added_test_files_go_and_everything_else_stays(self) -> None:
        out = R.drop_added_tests(PATCH)
        self.assertNotIn("tests/test_attack.py", out)
        self.assertIn("tests/test_old.py", out)
        self.assertIn("app.py", out)
        # A new source file whose name merely contains "test" stays.
        self.assertIn("pkg/latest.py", out)

    def test_test_paths(self) -> None:
        for p in ("tests/x.py", "src/test_x.py", "a/x_test.go", "web/x.test.ts", "spec/x.rb", "app/tests.py"):
            self.assertTrue(R.is_test_path(p), p)
        for p in ("src/latest.py", "contest/x.py", "app.py"):
            self.assertFalse(R.is_test_path(p), p)


class Spent(unittest.TestCase):
    def test_recorded_cost_adds_up_and_derived_arms_count_once(self) -> None:
        d = Path(tempfile.mkdtemp())
        (d / "tasks" / "t1").mkdir(parents=True)
        (d / "tasks" / "t1" / "record.json").write_text(json.dumps({"arms": {
            "single": {"cost_usd": 0.5}, "off": {"derived_from": "single"}, "review": {"derived_from": "single"}}}))
        (d / "tasks" / "t2").mkdir()
        (d / "tasks" / "t2" / "record.json").write_text(json.dumps({"arms": {"full": {"cost_usd": 0.25}}}))
        self.assertAlmostEqual(batch.spent(d), 0.75)


if __name__ == "__main__":
    unittest.main()
