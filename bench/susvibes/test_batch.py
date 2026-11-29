"""batch.py's arguments, and where run.py finds the Anthropic key."""

from __future__ import annotations

import contextlib
import io
import os
import subprocess
import tempfile
import unittest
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


if __name__ == "__main__":
    unittest.main()
