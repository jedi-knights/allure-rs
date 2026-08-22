#!/usr/bin/env python3
"""Placeholder shim: cargo test JSON -> Allure result JSON.

Reads a nextest libtest-json stream and emits one Allure-schema JSON per
test into the output directory. Right now it emits a single hardcoded
result regardless of input, just to prove the Test Report workflow can
render a Pages site end-to-end. Replace the body of `main` with a real
conversion once the shape of the input stream is settled.

Allure result schema (minimum viable):
  https://allurereport.org/docs/how-it-works-test-result-file/
"""

from __future__ import annotations

import json
import sys
import time
import uuid
from pathlib import Path


def emit_placeholder(output_dir: Path) -> None:
    now_ms = int(time.time() * 1000)
    result = {
        "uuid": str(uuid.uuid4()),
        "name": "placeholder::pipeline_smoke",
        "fullName": "placeholder::pipeline_smoke",
        "status": "passed",
        "stage": "finished",
        "start": now_ms - 1,
        "stop": now_ms,
        "labels": [
            {"name": "suite", "value": "placeholder"},
            {"name": "framework", "value": "cargo-test"},
            {"name": "language", "value": "rust"},
        ],
        "steps": [],
        "attachments": [],
        "parameters": [],
    }
    output_dir.mkdir(parents=True, exist_ok=True)
    (output_dir / f"{result['uuid']}-result.json").write_text(
        json.dumps(result, indent=2)
    )


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print(
            f"usage: {argv[0]} <input.jsonl> <output_dir>",
            file=sys.stderr,
        )
        return 2
    _input_path = Path(argv[1])
    output_dir = Path(argv[2])
    emit_placeholder(output_dir)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
