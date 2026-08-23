#!/usr/bin/env python3
"""Convert nextest libtest-json output into Allure result JSON files.

Reads a JSONL stream produced by
``cargo nextest run --message-format libtest-json`` and writes one
``<uuid>-result.json`` per test into the output directory, following the
Allure result schema:
https://allurereport.org/docs/how-it-works-test-result-file/

Only the terminal ``test`` events (``ok``, ``failed``, ``ignored``) are
turned into results. ``suite``, ``bench``, and non-terminal ``test``
events are ignored. Timestamps are synthesized from ``exec_time`` since
libtest-json does not emit real wall-clock times.
"""

from __future__ import annotations

import json
import sys
import time
import uuid
from pathlib import Path
from typing import Any, Iterable, Iterator

STATUS_MAP = {
    "ok": "passed",
    "failed": "failed",
    "ignored": "skipped",
}


def parse_events(lines: Iterable[str]) -> Iterator[dict[str, Any]]:
    """Yield JSON objects from ``lines``, skipping blanks and non-JSON."""
    for line in lines:
        stripped = line.strip()
        if not stripped:
            continue
        try:
            yield json.loads(stripped)
        except json.JSONDecodeError:
            continue


def _split_name(name: str) -> tuple[str | None, str]:
    """Split a nextest test name into (binary, test_path).

    nextest formats names as ``binary_name$module::test_name``. When the
    ``$`` separator is absent, the whole string is the test path.
    """
    if "$" in name:
        binary, test_path = name.split("$", 1)
        return binary, test_path
    return None, name


def to_allure_result(event: dict[str, Any], start_ms: int) -> dict[str, Any] | None:
    """Build one Allure result dict from a libtest-json event.

    Returns None for suite events, bench events, and non-terminal test
    events (e.g. ``started``).
    """
    if event.get("type") != "test":
        return None
    ev = event.get("event")
    status = STATUS_MAP.get(ev)
    if status is None:
        return None

    binary, test_path = _split_name(event.get("name", ""))
    parts = test_path.split("::")
    short_name = parts[-1] if parts else test_path
    suite = "::".join(parts[:-1]) if len(parts) > 1 else (binary or "root")

    exec_time_ms = int(float(event.get("exec_time", 0)) * 1000)

    labels = [
        {"name": "suite", "value": suite},
        {"name": "framework", "value": "cargo-test"},
        {"name": "language", "value": "rust"},
    ]
    if binary:
        labels.append({"name": "package", "value": binary})

    result: dict[str, Any] = {
        "uuid": str(uuid.uuid4()),
        "name": short_name,
        "fullName": test_path,
        "status": status,
        "stage": "finished",
        "start": start_ms,
        "stop": start_ms + exec_time_ms,
        "labels": labels,
        "steps": [],
        "attachments": [],
        "parameters": [],
    }

    if ev == "failed":
        stdout = event.get("stdout", "") or ""
        first_line = stdout.splitlines()[0] if stdout else "test failed"
        result["statusDetails"] = {"message": first_line, "trace": stdout}

    return result


def convert(input_path: Path, output_dir: Path) -> int:
    """Convert one JSONL file to Allure result files. Returns the count."""
    if not input_path.exists():
        raise FileNotFoundError(input_path)
    output_dir.mkdir(parents=True, exist_ok=True)

    cursor_ms = int(input_path.stat().st_mtime * 1000)
    count = 0
    with input_path.open() as fp:
        for event in parse_events(fp):
            result = to_allure_result(event, start_ms=cursor_ms)
            if result is None:
                continue
            cursor_ms = result["stop"]
            (output_dir / f"{result['uuid']}-result.json").write_text(
                json.dumps(result, indent=2)
            )
            count += 1
    return count


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print(f"usage: {argv[0]} <input.jsonl> <output_dir>", file=sys.stderr)
        return 2
    input_path = Path(argv[1])
    output_dir = Path(argv[2])
    try:
        count = convert(input_path, output_dir)
    except FileNotFoundError as exc:
        print(f"input file not found: {exc}", file=sys.stderr)
        return 1
    print(f"wrote {count} allure result(s) to {output_dir}", file=sys.stderr)
    if count == 0:
        _write_empty_marker(output_dir)
    return 0


def _write_empty_marker(output_dir: Path) -> None:
    """Emit a single skipped result so Allure renders a non-empty report."""
    now_ms = int(time.time() * 1000)
    marker = {
        "uuid": str(uuid.uuid4()),
        "name": "no_tests_reported",
        "fullName": "no_tests_reported",
        "status": "skipped",
        "statusDetails": {
            "message": "The test run produced no libtest-json events.",
            "trace": "",
        },
        "stage": "finished",
        "start": now_ms,
        "stop": now_ms,
        "labels": [
            {"name": "suite", "value": "meta"},
            {"name": "framework", "value": "cargo-test"},
            {"name": "language", "value": "rust"},
        ],
        "steps": [],
        "attachments": [],
        "parameters": [],
    }
    (output_dir / f"{marker['uuid']}-result.json").write_text(
        json.dumps(marker, indent=2)
    )


if __name__ == "__main__":
    sys.exit(main(sys.argv))
