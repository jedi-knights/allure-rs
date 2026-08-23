#!/usr/bin/env python3
"""Tests for cargo_to_allure. Runnable via python3 or pytest."""

from __future__ import annotations

import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

from cargo_to_allure import convert, parse_events, to_allure_result  # noqa: E402


def test_parse_events_skips_blank_and_non_json():
    lines = [
        "not json at all",
        "",
        '{"type":"test","event":"ok","name":"a"}',
        "   ",
    ]
    events = list(parse_events(iter(lines)))
    assert len(events) == 1
    assert events[0]["event"] == "ok"


def test_to_allure_result_maps_ok_to_passed():
    event = {
        "type": "test",
        "event": "ok",
        "name": "mycrate$my_module::my_test",
        "exec_time": 0.05,
    }
    result = to_allure_result(event, start_ms=1000)
    assert result is not None
    assert result["status"] == "passed"
    assert result["name"] == "my_test"
    assert result["fullName"] == "my_module::my_test"
    assert result["start"] == 1000
    assert result["stop"] == 1050
    labels = {label["name"]: label["value"] for label in result["labels"]}
    assert labels["suite"] == "my_module"
    assert labels["package"] == "mycrate"
    assert labels["framework"] == "cargo-test"
    assert labels["language"] == "rust"


def test_to_allure_result_maps_failed_with_stdout():
    event = {
        "type": "test",
        "event": "failed",
        "name": "test_boom",
        "exec_time": 0.01,
        "stdout": "assertion failed: 1 == 2\n  at line 42\n",
    }
    result = to_allure_result(event, start_ms=1000)
    assert result["status"] == "failed"
    assert result["statusDetails"]["message"] == "assertion failed: 1 == 2"
    assert "at line 42" in result["statusDetails"]["trace"]


def test_to_allure_result_maps_ignored_to_skipped():
    event = {"type": "test", "event": "ignored", "name": "test_skip"}
    result = to_allure_result(event, start_ms=0)
    assert result["status"] == "skipped"


def test_to_allure_result_skips_non_terminal_events():
    for event in [
        {"type": "test", "event": "started", "name": "x"},
        {"type": "suite", "event": "ok", "passed": 5},
        {"type": "suite", "event": "started", "test_count": 5},
        {"type": "bench", "event": "ok", "name": "b"},
    ]:
        assert to_allure_result(event, start_ms=0) is None


def test_to_allure_result_handles_name_without_binary_prefix():
    event = {"type": "test", "event": "ok", "name": "just_a_test", "exec_time": 0.0}
    result = to_allure_result(event, start_ms=0)
    labels = {label["name"]: label["value"] for label in result["labels"]}
    assert "package" not in labels
    assert result["fullName"] == "just_a_test"
    assert result["name"] == "just_a_test"


def test_convert_writes_one_file_per_terminal_event():
    with tempfile.TemporaryDirectory() as tmp:
        tmp_path = Path(tmp)
        input_file = tmp_path / "results.jsonl"
        input_file.write_text(
            '{"type":"suite","event":"started","test_count":2}\n'
            '{"type":"test","event":"started","name":"crate$a"}\n'
            '{"type":"test","event":"ok","name":"crate$a","exec_time":0.01}\n'
            '{"type":"test","event":"failed","name":"crate$b","exec_time":0.02,"stdout":"boom"}\n'
            '{"type":"suite","event":"failed","passed":1,"failed":1}\n'
        )
        output_dir = tmp_path / "out"
        count = convert(input_file, output_dir)
        assert count == 2
        files = sorted(output_dir.glob("*-result.json"))
        assert len(files) == 2
        statuses = sorted(json.loads(f.read_text())["status"] for f in files)
        assert statuses == ["failed", "passed"]


def test_convert_missing_input_raises():
    with tempfile.TemporaryDirectory() as tmp:
        tmp_path = Path(tmp)
        try:
            convert(tmp_path / "nonexistent.jsonl", tmp_path / "out")
        except FileNotFoundError:
            return
        raise AssertionError("expected FileNotFoundError for missing input")


def test_convert_empty_input_writes_no_files():
    with tempfile.TemporaryDirectory() as tmp:
        tmp_path = Path(tmp)
        input_file = tmp_path / "empty.jsonl"
        input_file.write_text("")
        output_dir = tmp_path / "out"
        count = convert(input_file, output_dir)
        assert count == 0
        assert not any(output_dir.glob("*.json"))


def _run_all() -> int:
    failures: list[tuple[str, BaseException]] = []
    tests = [
        (name, obj)
        for name, obj in globals().items()
        if name.startswith("test_") and callable(obj)
    ]
    for name, fn in tests:
        try:
            fn()
        except BaseException as exc:  # noqa: BLE001 — test runner
            failures.append((name, exc))
    for name, exc in failures:
        print(f"FAIL {name}: {exc.__class__.__name__}: {exc}", file=sys.stderr)
    passed = len(tests) - len(failures)
    print(f"{passed}/{len(tests)} passed", file=sys.stderr)
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(_run_all())
