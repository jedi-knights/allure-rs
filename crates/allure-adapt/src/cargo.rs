//! Parse nextest `libtest-json` output into `TestResult`s.

use allure_core::{Label, TestResult};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct RawEvent {
    #[serde(rename = "type")]
    kind: String,
    event: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    exec_time: Option<f64>,
    #[serde(default)]
    stdout: Option<String>,
}

/// Convert a JSONL string into a list of results.
///
/// Non-JSON lines and non-terminal events (`started`, `suite`, `bench`)
/// are silently ignored — libtest may interleave human output on the
/// same stream depending on runner settings.
pub fn parse(jsonl: &str, base_ms: u64) -> Vec<TestResult> {
    let mut results = Vec::new();
    let mut cursor_ms = base_ms;

    for line in jsonl.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(event) = serde_json::from_str::<RawEvent>(trimmed) else {
            continue;
        };
        let Some(result) = to_result(event, cursor_ms) else {
            continue;
        };
        cursor_ms = result.stop;
        results.push(result);
    }

    results
}

fn to_result(event: RawEvent, start_ms: u64) -> Option<TestResult> {
    if event.kind != "test" {
        return None;
    }
    let status = match event.event.as_str() {
        "ok" => "passed",
        "failed" => "failed",
        "ignored" => "skipped",
        _ => return None,
    };

    let raw_name = event.name.unwrap_or_default();
    let (binary, test_path) = split_name(&raw_name);
    let parts: Vec<&str> = test_path.split("::").collect();
    let short_name = parts.last().copied().unwrap_or(test_path);
    let suite = if parts.len() > 1 {
        parts[..parts.len() - 1].join("::")
    } else {
        binary.unwrap_or("root").to_string()
    };

    let exec_ms = (event.exec_time.unwrap_or(0.0) * 1000.0) as u64;

    let mut labels = vec![
        Label::new("suite", suite),
        Label::new("framework", "cargo-test"),
        Label::new("language", "rust"),
    ];
    if let Some(binary) = binary {
        labels.push(Label::new("package", binary));
    }

    let mut result = TestResult {
        uuid: uuid::Uuid::new_v4().to_string(),
        name: short_name.to_string(),
        full_name: test_path.to_string(),
        status: status.to_string(),
        stage: "finished".to_string(),
        start: start_ms,
        stop: start_ms + exec_ms,
        labels,
        ..Default::default()
    };

    if status == "failed" {
        let stdout = event.stdout.unwrap_or_default();
        let message = stdout
            .lines()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("test failed")
            .to_string();
        result = result.with_status_details(message, stdout);
    }

    Some(result)
}

fn split_name(name: &str) -> (Option<&str>, &str) {
    match name.split_once('$') {
        Some((binary, test_path)) => (Some(binary), test_path),
        None => (None, name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels_of(result: &TestResult) -> std::collections::HashMap<&str, &str> {
        result
            .labels
            .iter()
            .map(|l| (l.name.as_str(), l.value.as_str()))
            .collect()
    }

    #[test]
    fn parse_maps_ok_to_passed_and_splits_name() {
        let jsonl =
            r#"{"type":"test","event":"ok","name":"mycrate$my_module::my_test","exec_time":0.05}"#;
        let results = parse(jsonl, 1000);
        assert_eq!(results.len(), 1);
        let r = &results[0];
        assert_eq!(r.status, "passed");
        assert_eq!(r.name, "my_test");
        assert_eq!(r.full_name, "my_module::my_test");
        assert_eq!(r.start, 1000);
        assert_eq!(r.stop, 1050);
        let labels = labels_of(r);
        assert_eq!(labels.get("suite"), Some(&"my_module"));
        assert_eq!(labels.get("package"), Some(&"mycrate"));
        assert_eq!(labels.get("framework"), Some(&"cargo-test"));
        assert_eq!(labels.get("language"), Some(&"rust"));
    }

    #[test]
    fn parse_captures_failure_stdout() {
        let jsonl = r#"{"type":"test","event":"failed","name":"t","exec_time":0.01,"stdout":"assertion failed: 1==2\n  at line 42"}"#;
        let results = parse(jsonl, 0);
        let details = results[0].status_details.as_ref().expect("has details");
        assert_eq!(details.message, "assertion failed: 1==2");
        assert!(details.trace.contains("line 42"));
    }

    #[test]
    fn parse_maps_ignored_to_skipped() {
        let jsonl = r#"{"type":"test","event":"ignored","name":"t"}"#;
        let results = parse(jsonl, 0);
        assert_eq!(results[0].status, "skipped");
    }

    #[test]
    fn parse_skips_non_test_and_non_terminal_events() {
        let jsonl = concat!(
            r#"{"type":"suite","event":"started","test_count":1}"#,
            "\n",
            r#"{"type":"test","event":"started","name":"t"}"#,
            "\n",
            r#"{"type":"bench","event":"ok","name":"b"}"#,
            "\n",
            r#"{"type":"test","event":"ok","name":"t","exec_time":0.001}"#,
        );
        let results = parse(jsonl, 0);
        assert_eq!(results.len(), 1);
    }

    #[test]
    fn parse_skips_blank_and_non_json_lines() {
        let jsonl = concat!(
            "not json\n",
            "\n",
            r#"{"type":"test","event":"ok","name":"a","exec_time":0.001}"#,
        );
        assert_eq!(parse(jsonl, 0).len(), 1);
    }

    #[test]
    fn parse_handles_name_without_binary_prefix() {
        let jsonl = r#"{"type":"test","event":"ok","name":"just_a_test","exec_time":0.0}"#;
        let results = parse(jsonl, 0);
        let labels = labels_of(&results[0]);
        assert!(!labels.contains_key("package"));
        assert_eq!(results[0].full_name, "just_a_test");
    }
}
