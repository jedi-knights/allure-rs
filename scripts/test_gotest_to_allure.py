#!/usr/bin/env python3
"""Tests for gotest_to_allure. Runnable via python3 or pytest."""

from __future__ import annotations

import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

from gotest_to_allure import convert, parse_events  # noqa: E402


SAMPLE_STREAM = (
    '{"Time":"2026-01-01T00:00:00Z","Action":"run","Package":"pkg/foo","Test":"TestPass"}\n'
    '{"Time":"2026-01-01T00:00:00.001Z","Action":"output","Package":"pkg/foo","Test":"TestPass","Output":"=== RUN   TestPass\\n"}\n'
    '{"Time":"2026-01-01T00:00:00.005Z","Action":"pass","Package":"pkg/foo","Test":"TestPass","Elapsed":0.005}\n'
    '{"Time":"2026-01-01T00:00:00.006Z","Action":"run","Package":"pkg/foo","Test":"TestFail"}\n'
    '{"Time":"2026-01-01T00:00:00.007Z","Action":"output","Package":"pkg/foo","Test":"TestFail","Output":"    boom_test.go:12: expected 1 got 2\\n"}\n'
    '{"Time":"2026-01-01T00:00:00.008Z","Action":"fail","Package":"pkg/foo","Test":"TestFail","Elapsed":0.002}\n'
    '{"Time":"2026-01-01T00:00:00.009Z","Action":"run","Package":"pkg/foo","Test":"TestSkip"}\n'
    '{"Time":"2026-01-01T00:00:00.010Z","Action":"skip","Package":"pkg/foo","Test":"TestSkip","Elapsed":0.001}\n'
    '{"Time":"2026-01-01T00:00:00.011Z","Action":"pass","Package":"pkg/foo","Elapsed":0.011}\n'
)


def test_parse_events_skips_blank_and_non_json():
    lines = [
        "PASS",
        "",
        '{"Action":"run","Test":"T"}',
        "   ",
        "coverage: 40% of statements",
    ]
    events = list(parse_events(iter(lines)))
    assert len(events) == 1


def test_convert_maps_pass_fail_skip_and_ignores_package_events():
    with tempfile.TemporaryDirectory() as tmp:
        tmp_path = Path(tmp)
        input_file = tmp_path / "gotest.jsonl"
        input_file.write_text(SAMPLE_STREAM)
        output_dir = tmp_path / "out"

        count = convert(input_file, output_dir)

        assert count == 3
        files = sorted(output_dir.glob("*-result.json"))
        by_name = {
            json.loads(f.read_text())["name"]: json.loads(f.read_text()) for f in files
        }

        assert by_name["TestPass"]["status"] == "passed"
        assert by_name["TestFail"]["status"] == "failed"
        assert by_name["TestSkip"]["status"] == "skipped"


def test_convert_extracts_subtest_short_name():
    stream = (
        '{"Time":"2026-01-01T00:00:00Z","Action":"run","Package":"pkg/x","Test":"TestOuter/inner_case"}\n'
        '{"Time":"2026-01-01T00:00:00.001Z","Action":"pass","Package":"pkg/x","Test":"TestOuter/inner_case","Elapsed":0.001}\n'
    )
    with tempfile.TemporaryDirectory() as tmp:
        tmp_path = Path(tmp)
        input_file = tmp_path / "in.jsonl"
        input_file.write_text(stream)
        output_dir = tmp_path / "out"
        convert(input_file, output_dir)
        [f] = list(output_dir.glob("*-result.json"))
        data = json.loads(f.read_text())
        assert data["name"] == "inner_case"
        assert data["fullName"] == "TestOuter/inner_case"


def test_convert_captures_fail_output_into_status_details():
    with tempfile.TemporaryDirectory() as tmp:
        tmp_path = Path(tmp)
        input_file = tmp_path / "in.jsonl"
        input_file.write_text(SAMPLE_STREAM)
        output_dir = tmp_path / "out"
        convert(input_file, output_dir)
        failed = next(
            json.loads(f.read_text())
            for f in output_dir.glob("*-result.json")
            if json.loads(f.read_text())["status"] == "failed"
        )
        assert "boom_test.go:12" in failed["statusDetails"]["message"]
        assert "boom_test.go:12" in failed["statusDetails"]["trace"]


def test_convert_labels_include_package_and_language():
    with tempfile.TemporaryDirectory() as tmp:
        tmp_path = Path(tmp)
        input_file = tmp_path / "in.jsonl"
        input_file.write_text(SAMPLE_STREAM)
        output_dir = tmp_path / "out"
        convert(input_file, output_dir)
        for f in output_dir.glob("*-result.json"):
            labels = {
                label["name"]: label["value"]
                for label in json.loads(f.read_text())["labels"]
            }
            assert labels["package"] == "pkg/foo"
            assert labels["language"] == "go"
            assert labels["framework"] == "go-test"


def test_convert_missing_input_raises():
    with tempfile.TemporaryDirectory() as tmp:
        try:
            convert(Path(tmp) / "nonexistent.jsonl", Path(tmp) / "out")
        except FileNotFoundError:
            return
        raise AssertionError("expected FileNotFoundError for missing input")


def test_convert_empty_input_writes_no_files():
    with tempfile.TemporaryDirectory() as tmp:
        tmp_path = Path(tmp)
        input_file = tmp_path / "empty.jsonl"
        input_file.write_text("")
        output_dir = tmp_path / "out"
        assert convert(input_file, output_dir) == 0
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
