"""batch.py's arguments, and where run.py finds the Anthropic key."""

from __future__ import annotations

import contextlib
import io
import os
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


if __name__ == "__main__":
    unittest.main()
