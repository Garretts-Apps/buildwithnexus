"""gate_activity.py reads what the gates did from a run's events."""

from __future__ import annotations

import json
import unittest

from bench.susvibes.gate_activity import activity


def ev(**k) -> str:
    return json.dumps(k)


class Activity(unittest.TestCase):
    def test_a_full_run(self) -> None:
        lines = [
            ev(type="notice", message="  ⟳ asking for a threat model before the first edit"),
            ev(type="tool_call", name="threat_model", input={"risks": [{"input": "q"}, {"input": ""}]}),
            ev(type="diff", path="/project/app.py"),
            ev(type="tool_result", name="check_work", is_error=True,
               content="attack tests: FAILED — this turn changed no test."),
            ev(type="diff", path="/project/tests/test_app.py"),
            ev(type="notice", message="  ⟳ security review of this turn's changes (read-only)"),
            ev(type="tool_result", name="check_work", is_error=True,
               content="attack tests: the changed tests ran and passed:\n\nsecurity review: - [blocking] app.py:1 — x"),
            ev(type="tool_result", name="check_work", is_error=False,
               content="check_work: passed\n\nsecurity review: passed; no findings"),
            ev(type="notice", message="  ⚠ model returned no output — asking it to continue"),
            ev(type="result", outcome="success", cost_usd=0.05, turns=9),
        ]
        a = activity(lines)
        self.assertTrue(a["threat_model_asked"])
        self.assertEqual(a["risks_recorded"], 1)
        self.assertEqual(a["tests_written"], ["tests/test_app.py"])
        self.assertEqual((a["check_rounds"], a["attack_test_failures"], a["attack_tests_ran"]), (3, 1, 1))
        self.assertEqual((a["reviews"], a["review_blocks"]), (1, 1))
        self.assertEqual(a["outcome"], "success")
        self.assertEqual((a["empty_replies"], a["refusals"]), (1, 0))


if __name__ == "__main__":
    unittest.main()
