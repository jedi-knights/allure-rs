#!/usr/bin/env python3
"""Convert ``go test -json`` output into Allure result JSON files.

Reads a JSONL stream produced by ``go test -json`` (or
``gotestsum --jsonfile`` etc.) and writes one ``<uuid>-result.json``
per test into the output directory, matching the Allure result schema:
https://allurereport.org/docs/how-it-works-test-result-file/

The ``go test -json`` schema is documented at
https://pkg.go.dev/cmd/test2json — each event has ``Action``,
``Package``, ``Test``, ``Time``, ``Elapsed``, and (for output events)
``Output``. Package-level events (empty ``Test``) are ignored.
"""

from __future__ import annotations

import json
import sys
import time
import uuid
from datetime import datetime
from pathlib import Path
from typing import Any, Iterable, Iterator

STATUS_MAP = {
    "pass": "passed",
    "fail": "failed",
    "skip": "skipped",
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


def _parse_time_ms(ts: str | None) -> int | None:
    if not ts:
        return None
    try:
        return int(datetime.fromisoformat(ts.replace("Z", "+00:00")).timestamp() * 1000)
    except ValueError:
        return None


def _build_result(
    *,
    package: str,
    test: str,
    status: str,
    start_ms: int | None,
    stop_ms: int | None,
    elapsed_s: float,
    output: str,
) -> dict[str, Any]:
    short_name = test.rsplit("/", 1)[-1]

    if start_ms is None and stop_ms is None:
        stop_ms = int(time.time() * 1000)
        start_ms = stop_ms - int(elapsed_s * 1000)
    elif start_ms is None:
        assert stop_ms is not None
        start_ms = stop_ms - int(elapsed_s * 1000)
    elif stop_ms is None:
        stop_ms = start_ms + int(elapsed_s * 1000)

    result: dict[str, Any] = {
        "uuid": str(uuid.uuid4()),
        "name": short_name,
        "fullName": test,
        "status": status,
        "stage": "finished",
        "start": start_ms,
        "stop": stop_ms,
        "labels": [
            {"name": "suite", "value": package},
            {"name": "package", "value": package},
            {"name": "framework", "value": "go-test"},
            {"name": "language", "value": "go"},
        ],
        "steps": [],
        "attachments": [],
        "parameters": [],
    }

    if status == "failed":
        first_line = next(
            (line for line in output.splitlines() if line.strip()),
            "test failed",
        )
        result["statusDetails"] = {"message": first_line, "trace": output}

    return result


def convert(input_path: Path, output_dir: Path) -> int:
    """Convert one JSONL file to Allure result files. Returns the count."""
    if not input_path.exists():
        raise FileNotFoundError(input_path)
    output_dir.mkdir(parents=True, exist_ok=True)

    state: dict[tuple[str, str], dict[str, Any]] = {}
    count = 0

    with input_path.open() as fp:
        for event in parse_events(fp):
            test = event.get("Test") or ""
            package = event.get("Package") or ""
            action = event.get("Action") or ""

            if not test:
                continue

            key = (package, test)

            if action == "run":
                state[key] = {
                    "start": _parse_time_ms(event.get("Time")),
                    "output": [],
                }
            elif action == "output":
                entry = state.setdefault(key, {"start": None, "output": []})
                entry["output"].append(event.get("Output", ""))
            elif action in STATUS_MAP:
                entry = state.pop(key, {"start": None, "output": []})
                stop_ms = _parse_time_ms(event.get("Time"))
                elapsed_s = float(event.get("Elapsed") or 0)
                result = _build_result(
                    package=package,
                    test=test,
                    status=STATUS_MAP[action],
                    start_ms=entry.get("start"),
                    stop_ms=stop_ms,
                    elapsed_s=elapsed_s,
                    output="".join(entry.get("output", [])),
                )
                (output_dir / f"{result['uuid']}-result.json").write_text(
                    json.dumps(result, indent=2)
                )
                count += 1

    return count


def _write_empty_marker(output_dir: Path) -> None:
    now_ms = int(time.time() * 1000)
    marker = {
        "uuid": str(uuid.uuid4()),
        "name": "no_tests_reported",
        "fullName": "no_tests_reported",
        "status": "skipped",
        "statusDetails": {
            "message": "The test run produced no go-test-json events.",
            "trace": "",
        },
        "stage": "finished",
        "start": now_ms,
        "stop": now_ms,
        "labels": [
            {"name": "suite", "value": "meta"},
            {"name": "framework", "value": "go-test"},
            {"name": "language", "value": "go"},
        ],
        "steps": [],
        "attachments": [],
        "parameters": [],
    }
    (output_dir / f"{marker['uuid']}-result.json").write_text(
        json.dumps(marker, indent=2)
    )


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


if __name__ == "__main__":
    sys.exit(main(sys.argv))
