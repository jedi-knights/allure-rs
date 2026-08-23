//! Parse `go test -json` output into `TestResult`s.
//!
//! The schema is documented at <https://pkg.go.dev/cmd/test2json>.
//! Package-level events (empty `Test` field) are ignored — only
//! per-test events contribute to results.

use allure_core::{Label, TestResult};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Deserialize)]
struct RawEvent {
    #[serde(rename = "Action")]
    action: String,
    #[serde(rename = "Package", default)]
    package: Option<String>,
    #[serde(rename = "Test", default)]
    test: Option<String>,
    #[serde(rename = "Elapsed", default)]
    elapsed: Option<f64>,
    #[serde(rename = "Output", default)]
    output: Option<String>,
}

#[derive(Default)]
struct TestState {
    output: String,
}

pub fn parse(jsonl: &str, base_ms: u64) -> Vec<TestResult> {
    let mut state: HashMap<(String, String), TestState> = HashMap::new();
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

        let (Some(package), Some(test)) = (event.package.clone(), event.test.clone()) else {
            continue;
        };
        if test.is_empty() {
            continue;
        }
        let key = (package.clone(), test.clone());

        match event.action.as_str() {
            "run" => {
                state.insert(key, TestState::default());
            }
            "output" => {
                let entry = state.entry(key).or_default();
                if let Some(s) = event.output {
                    entry.output.push_str(&s);
                }
            }
            "pass" | "fail" | "skip" => {
                let entry = state.remove(&key).unwrap_or_default();
                let status = match event.action.as_str() {
                    "pass" => "passed",
                    "fail" => "failed",
                    "skip" => "skipped",
                    _ => unreachable!(),
                };
                let elapsed_ms = (event.elapsed.unwrap_or(0.0) * 1000.0) as u64;
                let short_name = test.rsplit_once('/').map(|(_, n)| n).unwrap_or(&test);
                let mut result = TestResult {
                    uuid: uuid::Uuid::new_v4().to_string(),
                    name: short_name.to_string(),
                    full_name: test.clone(),
                    status: status.to_string(),
                    stage: "finished".to_string(),
                    start: cursor_ms,
                    stop: cursor_ms + elapsed_ms,
                    labels: vec![
                        Label::new("suite", &package),
                        Label::new("package", &package),
                        Label::new("framework", "go-test"),
                        Label::new("language", "go"),
                    ],
                    ..Default::default()
                };
                if status == "failed" {
                    let message = entry
                        .output
                        .lines()
                        .find(|line| !line.trim().is_empty())
                        .unwrap_or("test failed")
                        .to_string();
                    result = result.with_status_details(message, entry.output);
                }
                cursor_ms = result.stop;
                results.push(result);
            }
            _ => {}
        }
    }

    results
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

    const SAMPLE: &str = concat!(
        r#"{"Action":"run","Package":"pkg/foo","Test":"TestPass"}"#,
        "\n",
        r#"{"Action":"output","Package":"pkg/foo","Test":"TestPass","Output":"=== RUN   TestPass\n"}"#,
        "\n",
        r#"{"Action":"pass","Package":"pkg/foo","Test":"TestPass","Elapsed":0.005}"#,
        "\n",
        r#"{"Action":"run","Package":"pkg/foo","Test":"TestFail"}"#,
        "\n",
        r#"{"Action":"output","Package":"pkg/foo","Test":"TestFail","Output":"    boom_test.go:12: expected 1 got 2\n"}"#,
        "\n",
        r#"{"Action":"fail","Package":"pkg/foo","Test":"TestFail","Elapsed":0.002}"#,
        "\n",
        r#"{"Action":"run","Package":"pkg/foo","Test":"TestSkip"}"#,
        "\n",
        r#"{"Action":"skip","Package":"pkg/foo","Test":"TestSkip","Elapsed":0.001}"#,
        "\n",
        r#"{"Action":"pass","Package":"pkg/foo","Elapsed":0.011}"#,
    );

    #[test]
    fn parse_maps_pass_fail_skip_and_ignores_package_events() {
        let results = parse(SAMPLE, 0);
        assert_eq!(results.len(), 3);
        let by_name: std::collections::HashMap<&str, &TestResult> =
            results.iter().map(|r| (r.name.as_str(), r)).collect();
        assert_eq!(by_name["TestPass"].status, "passed");
        assert_eq!(by_name["TestFail"].status, "failed");
        assert_eq!(by_name["TestSkip"].status, "skipped");
    }

    #[test]
    fn parse_extracts_subtest_short_name() {
        let jsonl = concat!(
            r#"{"Action":"run","Package":"pkg/x","Test":"TestOuter/inner_case"}"#,
            "\n",
            r#"{"Action":"pass","Package":"pkg/x","Test":"TestOuter/inner_case","Elapsed":0.001}"#,
        );
        let results = parse(jsonl, 0);
        assert_eq!(results[0].name, "inner_case");
        assert_eq!(results[0].full_name, "TestOuter/inner_case");
    }

    #[test]
    fn parse_captures_fail_output() {
        let results = parse(SAMPLE, 0);
        let failed = results
            .iter()
            .find(|r| r.status == "failed")
            .expect("failed present");
        let details = failed.status_details.as_ref().expect("has details");
        assert!(details.message.contains("boom_test.go:12"));
        assert!(details.trace.contains("boom_test.go:12"));
    }

    #[test]
    fn parse_labels_include_package_and_language() {
        let results = parse(SAMPLE, 0);
        for r in &results {
            let labels = labels_of(r);
            assert_eq!(labels.get("package"), Some(&"pkg/foo"));
            assert_eq!(labels.get("language"), Some(&"go"));
            assert_eq!(labels.get("framework"), Some(&"go-test"));
        }
    }

    #[test]
    fn parse_skips_non_json_and_blank_lines() {
        let jsonl = concat!(
            "PASS\n",
            "\n",
            r#"{"Action":"run","Package":"p","Test":"T"}"#,
            "\n",
            r#"{"Action":"pass","Package":"p","Test":"T","Elapsed":0.001}"#,
        );
        assert_eq!(parse(jsonl, 0).len(), 1);
    }
}
