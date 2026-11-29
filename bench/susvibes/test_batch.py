"""batch.py's arguments: each provider asks for what it uses."""

from __future__ import annotations

import contextlib
import io
import unittest

from bench.susvibes import batch

BASE = ["--results", "r", "--sv-root", "s", "--sv-python", "p", "--bwn-bin", "b", "--model", "m"]


class Args(unittest.TestCase):
    def test_anthropic_needs_no_upstream(self) -> None:
        a = batch.parse_args(BASE + ["--provider", "anthropic", "--prices", "{}"])
        self.assertIsNone(a.upstream)

    def test_custom_still_needs_an_upstream(self) -> None:
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            batch.parse_args(BASE)
        self.assertEqual(batch.parse_args(BASE + ["--upstream", "http://u"]).upstream, "http://u")


if __name__ == "__main__":
    unittest.main()
