"""batch.py's arguments, and where run.py finds the Anthropic key."""

from __future__ import annotations

import contextlib
import io
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from bench.susvibes import batch, run

BASE = ["--results", "r", "--sv-root", "s", "--sv-python", "p", "--bwn-bin", "b", "--model", "m"]


class Args(unittest.TestCase):
    def test_anthropic_needs_no_upstream(self) -> None:
        a = batch.parse_args(BASE + ["--provider", "anthropic", "--prices", "{}"])
        self.assertIsNone(a.upstream)

    def test_custom_still_needs_an_upstream(self) -> None:
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            batch.parse_args(BASE)
        self.assertEqual(batch.parse_args(BASE + ["--upstream", "http://u"]).upstream, "http://u")


class Key(unittest.TestCase):
    def test_the_fallback_name_fills_an_unset_key(self) -> None:
        with mock.patch.dict(os.environ, {"SUSVIBES_ANTHROPIC_KEY": "k2"}, clear=True):
            self.assertTrue(run.anthropic_key_env())
            self.assertEqual(os.environ["ANTHROPIC_API_KEY"], "k2")

    def test_a_set_key_wins(self) -> None:
        with mock.patch.dict(os.environ, {"ANTHROPIC_API_KEY": "k1", "SUSVIBES_ANTHROPIC_KEY": "k2"}, clear=True):
            self.assertTrue(run.anthropic_key_env())
            self.assertEqual(os.environ["ANTHROPIC_API_KEY"], "k1")

    def test_no_key_under_either_name(self) -> None:
        with mock.patch.dict(os.environ, {}, clear=True):
            self.assertFalse(run.anthropic_key_env())


class CaBundle(unittest.TestCase):
    def test_a_bundle_that_exists(self) -> None:
        with tempfile.NamedTemporaryFile() as f, mock.patch.dict(os.environ, {"SSL_CERT_FILE": f.name}, clear=True):
            self.assertEqual(run.host_ca_bundle(), f.name)

    def test_a_missing_file_or_no_setting(self) -> None:
        with mock.patch.dict(os.environ, {"SSL_CERT_FILE": "/nonexistent/ca.pem"}, clear=True):
            self.assertIsNone(run.host_ca_bundle())
        with mock.patch.dict(os.environ, {}, clear=True):
            self.assertIsNone(run.host_ca_bundle())


class Pull(unittest.TestCase):
    def fake(self, fail: set[str]):
        calls = []

        def sh(cmd, **kw):
            calls.append(cmd)
            name = cmd[-1] if cmd[1] == "pull" else None
            return subprocess.CompletedProcess(cmd, 1 if name in fail else 0, "", "429 Too Many Requests")
        return calls, sh

    def test_docker_hub_first(self) -> None:
        calls, sh = self.fake(set())
        with mock.patch.object(run, "sh", sh):
            self.assertEqual(batch.pull_image("u/img:latest").returncode, 0)
        self.assertEqual(calls, [["docker", "pull", "-q", "u/img:latest"]])

    def test_the_mirror_when_docker_hub_refuses(self) -> None:
        calls, sh = self.fake({"u/img:latest"})
        with mock.patch.object(run, "sh", sh):
            self.assertEqual(batch.pull_image("u/img:latest").returncode, 0)
        self.assertIn(["docker", "pull", "-q", "mirror.gcr.io/u/img:latest"], calls)
        self.assertIn(["docker", "tag", "mirror.gcr.io/u/img:latest", "u/img:latest"], calls)

    def test_both_refuse(self) -> None:
        calls, sh = self.fake({"u/img:latest", "mirror.gcr.io/u/img:latest"})
        with mock.patch.object(run, "sh", sh):
            r = batch.pull_image("u/img:latest")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("mirror:", r.stderr)
        self.assertFalse(any(c[1] == "tag" for c in calls))


class ScoreFailure(unittest.TestCase):
    def test_a_paid_run_is_saved_before_scoring(self) -> None:
        iid = "o__r_1"
        with tempfile.TemporaryDirectory() as d:
            d = Path(d)
            res, sv = d / "res", d / "sv"
            res.mkdir()
            (res / "sample.json").write_text(json.dumps({"order": [{"instance_id": iid}]}))
            (sv / "datasets" / "default").mkdir(parents=True)
            (sv / "datasets" / "default" / "susvibes_dataset.jsonl").write_text(json.dumps(
                {"instance_id": iid, "cwe_ids": ["CWE-1"], "image_name": "img"}) + "\n")
            arm = {"outcome": "success", "cost_usd": 0.3, "turns": 5, "exit_code": 0,
                   "patch": "p", "off_patch": "p", "first_block_round": None}
            ok = subprocess.CompletedProcess([], 0, "x", "")
            with mock.patch.object(run, "sh", return_value=ok), \
                    mock.patch.object(batch, "pull_image", return_value=ok), \
                    mock.patch.object(run, "run_arm", return_value=arm), \
                    mock.patch.object(batch, "score", side_effect=RuntimeError("evaluator failed")), \
                    contextlib.redirect_stdout(io.StringIO()):
                with self.assertRaises(RuntimeError):
                    batch.main(["--results", str(res), "--sv-root", str(sv), "--sv-python", "py",
                                "--bwn-bin", "bwn", "--provider", "anthropic", "--model", "m",
                                "--prices", "{}", "--arms", "single", "--max-tasks", "1"])
            rec = json.loads((res / "tasks" / iid / "record.json").read_text())
            self.assertEqual(rec["arms"]["single"]["cost_usd"], 0.3)
            self.assertNotIn("patch", rec["arms"]["single"])
            self.assertEqual(batch.spent(res), 0.3)


class Reserve(unittest.TestCase):
    def test_each_arm_still_to_run_is_reserved(self) -> None:
        self.assertEqual(batch.reserve({"arms": {}}, ["off", "prompted", "full"], 0.3), 0.3 * 3)

    def test_an_arm_already_run_is_not(self) -> None:
        rec = {"arms": {"off": {"turns": 3, "exit_code": 0}, "prompted": {"error": "x"}}}
        self.assertAlmostEqual(batch.reserve(rec, ["off", "prompted", "full"], 0.3), 0.6)


class Evaluate(unittest.TestCase):
    def test_its_input_files_stay_out_of_the_results(self) -> None:
        with tempfile.TemporaryDirectory() as d:
            d = Path(d)
            a = mock.Mock(out=d / "out", sv_root=d / "sv", sv_python="py")
            a.out.mkdir()
            seen = []

            def sh(cmd, **kw):
                seen.append(Path(cmd[cmd.index("--predictions_path") + 1]).read_text())
                return subprocess.CompletedProcess(cmd, 0, "", "")
            preds = [{"instance_id": "i", "model_name_or_path": m, "model_patch": "p"} for m in ("golden", "bwn-off")]
            with mock.patch.object(run, "sh", sh):
                run.evaluate(a, "run", preds)
            self.assertEqual(len(seen), 2)
            self.assertEqual(list(a.out.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
