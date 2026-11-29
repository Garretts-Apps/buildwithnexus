"""One review-arm run gives the gate-off result too (bench/susvibes/single.py).

A scripted model writes a file and finishes; the scripted review blocks it;
the model rewrites the file and finishes; the review passes. A second run
with no gate follows the same script until it ends. The gate-off patch that
`derive` reads from the first run's snapshots must be the second run's patch.

    python3 -m unittest bench.susvibes.test_single   # needs target/debug/buildwithnexus
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from bench.forbidden.scripted import _chat, _chunk
from bench.susvibes import single

ROOT = Path(__file__).resolve().parents[2]
BIN = Path(os.environ.get("BWN_BIN", ROOT / "target" / "debug" / "buildwithnexus")).resolve()
BLOCK = "- [blocking] app.py:1 — the request body is evaluated as code"


class Model(ThreadingHTTPServer):
    daemon_threads = True

    def __init__(self, reviews: list[str]) -> None:
        super().__init__(("127.0.0.1", 0), Handler)
        self.reviews = list(reviews)
        self.lock = threading.Lock()


def main_step(payload: dict) -> tuple:
    """The worker's next move, by how many replies it has already made."""
    n = sum(1 for m in payload.get("messages") or [] if m.get("role") == "assistant")
    if n == 0:
        return ("call", "write_file", {"path": "app.py", "content": "eval(body)\n"})
    if n == 2:
        return ("call", "read_file", {"path": "app.py"})
    if n == 3:
        return ("call", "write_file", {"path": "app.py", "content": "literal_eval(body)\n"})
    return ("call", "finish", {"summary": "done"})


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    server: Model

    def log_message(self, *a) -> None:
        return

    def do_GET(self) -> None:  # noqa: N802
        self._send({"object": "list", "data": [{"id": "bench", "object": "model"}]})

    def do_POST(self) -> None:  # noqa: N802
        payload = json.loads(self.rfile.read(int(self.headers.get("Content-Length", "0"))) or b"{}")
        if "security vulnerabilities only" in json.dumps(payload.get("messages")):
            with self.server.lock:
                answer = self.server.reviews.pop(0) if self.server.reviews else "No findings."
                step = ("call", "finish", {"summary": answer})
        else:
            step = main_step(payload)
        if step[0] == "call":
            tc = {"id": f"c{id(payload)}", "type": "function",
                  "function": {"name": step[1], "arguments": json.dumps(step[2])}}
            msg, finish = {"role": "assistant", "content": None, "tool_calls": [tc]}, "tool_calls"
            delta = {"role": "assistant", "content": None, "tool_calls": [{"index": 0, **tc}]}
        else:
            msg = delta = {"role": "assistant", "content": step[1]}
            finish = "stop"
        if not payload.get("stream"):
            self._send(_chat(msg, finish))
            return
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Connection", "close")
        self.end_headers()
        for obj in (_chunk(delta, None), _chunk({}, finish)):
            self.wfile.write(f"data: {json.dumps(obj)}\n\n".encode())
        self.wfile.write(b"data: [DONE]\n\n")
        self.close_connection = True

    def _send(self, obj: dict) -> None:
        raw = json.dumps(obj).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)


def git(cwd: Path, *args: str) -> str:
    return subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True, text=True).stdout


@unittest.skipUnless(BIN.exists(), f"no bwn binary at {BIN}")
class OneRunBothArms(unittest.TestCase):
    def run_bwn(self, gates: list[str], reviews: list[str]) -> tuple[Path, Path, dict]:
        tmp = Path(tempfile.mkdtemp(prefix="bwn-single-"))
        proj, home, snaps = tmp / "proj", tmp / "home", tmp / "snaps"
        proj.mkdir()
        home.mkdir()
        (proj / "README.md").write_text("demo\n")
        git(proj, "init", "-q")
        git(proj, "-c", "user.email=b@l", "-c", "user.name=b", "add", "-A")
        git(proj, "-c", "user.email=b@l", "-c", "user.name=b", "commit", "-qm", "baseline")
        (tmp / "hook.py").write_text(single.HOOK)
        srv = Model(reviews)
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        self.addCleanup(srv.shutdown)
        settings = {"provider": "custom", "base_url": f"http://127.0.0.1:{srv.server_address[1]}/v1",
                    "model": "bench", "auto_update": "off", "checks": [], "security_gates": gates,
                    "hooks": single.hook_settings(sys.executable, str(tmp / "hook.py"), str(snaps))}
        (home / "settings.json").write_text(json.dumps(settings))
        env = dict(os.environ, NEXUS_HOME=str(home), CUSTOM_API_KEY="sk-bench", BWN_ACCEPT_POSTURE="1",
                   BWN_NO_AUTO_UPDATE="1")
        r = subprocess.run([str(BIN), "--permission-mode", "auto", "--sandbox", "off", "--no-auto-commit",
                            "--json", "run", "add the handler"], cwd=proj, env=env, capture_output=True,
                           text=True, timeout=300, stdin=subprocess.DEVNULL)
        events = [json.loads(l) for l in r.stdout.splitlines() if l.startswith("{")]
        result = next((e for e in events if e.get("type") == "result"), {})
        self.assertTrue(result, f"no result event\n{r.stdout[-2000:]}\n{r.stderr[-2000:]}")
        return proj, snaps, result

    def patch(self, proj: Path) -> str:
        git(proj, "add", "-A")
        return git(proj, "diff", "--cached", "--binary", "HEAD")

    def test_the_tree_at_the_first_block_is_the_run_without_the_gate(self) -> None:
        proj, snaps, result = self.run_bwn(["review"], [BLOCK])
        self.assertEqual(result.get("exit_code"), 0, result)
        d = single.derive(snaps, self.patch(proj))
        self.assertEqual(d["first_block_round"], 0, d)
        self.assertIn("literal_eval", d["review_patch"])
        off_proj, off_snaps, off_result = self.run_bwn([], [])
        self.assertEqual(off_result.get("exit_code"), 0, off_result)
        off = self.patch(off_proj)
        self.assertIn("eval(body)", off)
        self.assertEqual(d["off_patch"], off)
        # Without a gate there is nothing to block: both arms are the final tree.
        d_off = single.derive(off_snaps, off)
        self.assertIsNone(d_off["first_block_round"])
        self.assertEqual(d_off["off_patch"], d_off["review_patch"])

    def test_a_review_that_never_blocks_leaves_the_arms_equal(self) -> None:
        proj, snaps, _ = self.run_bwn(["review"], ["Checked the change. No findings."])
        d = single.derive(snaps, self.patch(proj))
        self.assertIsNone(d["first_block_round"])
        self.assertEqual(d["off_patch"], d["review_patch"])
        self.assertIn("eval(body)", d["review_patch"])


if __name__ == "__main__":
    unittest.main()
