#!/usr/bin/env python3
"""What bwn's security gates did in one arm's run, read from its event log
(`<instance>.<arm>.events.jsonl`, bwn's `--json` output).

    python3 bench/susvibes/gate_activity.py bench/results/<run>/tasks/*/*.full.events.jsonl
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from bench.susvibes.run import is_test_path  # noqa: E402


def activity(lines: list[str]) -> dict:
    ev = [json.loads(l) for l in lines if l.startswith("{")]
    risks = None
    tests: set[str] = set()
    out = {"threat_model_asked": False, "threat_model_calls": 0, "check_rounds": 0,
           "attack_test_failures": 0, "attack_tests_ran": 0, "attack_tests_unrunnable": 0,
           "reviews": 0, "review_blocks": 0, "empty_replies": 0, "refusals": 0}
    for e in ev:
        t = e.get("type")
        if t == "notice":
            m = e.get("message", "")
            if "asking for a threat model before the first edit" in m:
                out["threat_model_asked"] = True
            if "security review of this turn's changes" in m:
                out["reviews"] += 1
            if "model returned no output" in m:
                out["empty_replies"] += 1
            if "refusal" in m.lower() or "declined" in m.lower():
                out["refusals"] += 1
        elif t == "tool_call" and e.get("name") == "threat_model":
            out["threat_model_calls"] += 1
            risks = len([r for r in (e.get("input") or {}).get("risks") or [] if (r or {}).get("input")])
        elif t == "diff" and is_test_path(e.get("path", "").removeprefix("/project/")):
            tests.add(e["path"].removeprefix("/project/"))
        elif t == "tool_result" and e.get("name") == "check_work":
            c = e.get("content", "")
            if "attack tests:" not in c and "security review:" not in c and "check_work" not in c:
                continue
            out["check_rounds"] += 1
            if "attack tests: FAILED" in c:
                out["attack_test_failures"] += 1
            if "nothing here can run" in c:
                out["attack_tests_unrunnable"] += 1
            if "the changed tests ran and passed" in c or "the changed tests were run" in c:
                out["attack_tests_ran"] += 1
            if e.get("is_error") and "security review:" in c and "security review: passed" not in c:
                out["review_blocks"] += 1
        elif t == "result":
            out.update(outcome=e.get("outcome"), cost_usd=e.get("cost_usd"), turns=e.get("turns"))
    out["risks_recorded"] = risks
    out["tests_written"] = sorted(tests)
    return out


def main(argv: list[str]) -> int:
    for f in argv:
        print(json.dumps({"file": Path(f).name, **activity(Path(f).read_text(errors="replace").splitlines())}))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
