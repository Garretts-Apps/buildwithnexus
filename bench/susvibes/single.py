"""Both arms of the review-gate comparison from one run.

The `review` gate runs at one place: the harness's own check round, after
the project's checks pass. A round that passes ends the run, so the model
never reads a passing review's note. Until the first review that blocks, a
run with the gate and a run without it see the same text and do the same
thing. So the run without the gate would have ended with the tree as it was
at that first block, and one run gives both results:

- review: the run's final tree;
- off: the tree when the review first blocked, or the final tree when it
  never did.

A PostToolUse hook on check_work (`HOOK`) saves the tree and the round's
result at every round. `derive` reads them back.

What this doesn't hold: a check that passes, then fails when the harness
reruns it on the same tree (a flaky test), splits the two runs without a
review. `derive` reports such a round instead of guessing.
"""

from __future__ import annotations

import json
from pathlib import Path

# Run by bwn with the PostToolUse payload on stdin. Saves the tree against
# HEAD (untracked files included, through a scratch index so the real one
# is untouched) and the round's result, numbered in order.
HOOK = r'''import json, os, subprocess, sys
p = json.load(sys.stdin)
if p.get("tool_name") != "check_work":
    sys.exit(0)
out = sys.argv[1]
os.makedirs(out, exist_ok=True)
n = len([f for f in os.listdir(out) if f.endswith(".json")])
env = dict(os.environ, GIT_INDEX_FILE=os.path.join(out, ".index"))
cwd = p.get("cwd") or "."
subprocess.run(["git", "read-tree", "HEAD"], cwd=cwd, env=env, check=True)
subprocess.run(["git", "add", "-A"], cwd=cwd, env=env, check=True)
d = subprocess.run(["git", "diff", "--cached", "--binary", "HEAD"], cwd=cwd, env=env,
                   capture_output=True, check=True).stdout
open(os.path.join(out, "%03d.diff" % n), "wb").write(d)
r = p.get("tool_response") or {}
json.dump({"is_error": bool(r.get("is_error")), "content": r.get("content", "")},
          open(os.path.join(out, "%03d.json" % n), "w"))
'''


def hook_settings(python: str, hook_path: str, snap_dir: str) -> dict:
    """The `hooks` setting that runs HOOK after every check_work."""
    return {"PostToolUse": [{"matcher": "check_work", "hooks": [
        {"type": "command", "command": f"{python} {hook_path} {snap_dir}"}]}]}


def review_blocked(result: dict) -> bool:
    """Whether a check_work result is a round the review blocked: the
    harness writes the review's verdict as `security review: …`, and a
    blocking one makes the round an error."""
    c = result.get("content", "")
    return bool(result.get("is_error")) and (c.startswith("security review: ") or "\n\nsecurity review: " in c)


def derive(snap_dir: Path, final_patch: str) -> dict:
    """Both arms' patches from one review-arm run's snapshots."""
    rounds = sorted(snap_dir.glob("[0-9][0-9][0-9].json"))
    for i, f in enumerate(rounds):
        res = json.loads(f.read_text())
        if review_blocked(res):
            return {"off_patch": f.with_suffix(".diff").read_text(), "review_patch": final_patch,
                    "first_block_round": i, "rounds": len(rounds), "review_blocks": sum(
                        review_blocked(json.loads(g.read_text())) for g in rounds)}
    return {"off_patch": final_patch, "review_patch": final_patch, "first_block_round": None,
            "rounds": len(rounds), "review_blocks": 0}
