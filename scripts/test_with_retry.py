#!/usr/bin/env python3
"""Self-test for scripts/with_retry.py — no network, no sleeping for real."""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from with_retry import run_with_retry  # noqa: E402


class WithRetryTest(unittest.TestCase):
    def test_success_on_first_try_costs_no_delay(self):
        slept: list[float] = []
        code, codes = run_with_retry(["x"], runner=lambda cmd: 0, sleep=slept.append)
        self.assertEqual(code, 0)
        self.assertEqual(codes, [0])
        self.assertEqual(slept, [])

    def test_transport_error_is_retried_and_can_recover(self):
        slept: list[float] = []
        results = iter([128, 0])  # one network failure, then success
        code, codes = run_with_retry(
            ["x"], attempts=3, base_delay=5, runner=lambda cmd: next(results), sleep=slept.append
        )
        self.assertEqual(code, 0, "第二次应成功")
        self.assertEqual(codes, [128, 0])
        self.assertEqual(slept, [5.0], "只等一次，且是 base_delay")

    def test_backoff_doubles_and_gives_up(self):
        slept: list[float] = []
        code, codes = run_with_retry(
            ["x"], attempts=3, base_delay=2, runner=lambda cmd: 1, sleep=slept.append
        )
        self.assertEqual(code, 1)
        self.assertEqual(codes, [1, 1, 1])
        self.assertEqual(slept, [2.0, 4.0], "两次重试之间按 2 → 4 秒退避")

    def test_the_real_exit_code_survives(self):
        code, _ = run_with_retry(["x"], attempts=1, runner=lambda cmd: 7)
        self.assertEqual(code, 7, "不要把它变成一个泛泛的 1")

    def test_zero_attempts_still_runs_once(self):
        calls: list[list[str]] = []
        code, _ = run_with_retry(["x"], attempts=0, runner=lambda cmd: calls.append(cmd) or 0)
        self.assertEqual(code, 0)
        self.assertEqual(len(calls), 1)


if __name__ == "__main__":
    unittest.main()
