//! Write `TestResult`s to `<uuid>-result.json` files.

use allure_core::{Label, TestResult};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Write each result to `<uuid>-result.json` inside `output_dir`.
///
/// Creates `output_dir` if it does not exist. Returns the count of files
/// written.
pub fn write_all(results: &[TestResult], output_dir: &Path) -> std::io::Result<usize> {
    std::fs::create_dir_all(output_dir)?;
    for r in results {
        let path = output_dir.join(format!("{}-result.json", r.uuid));
        let json = serde_json::to_string_pretty(r).expect("serialize result");
        std::fs::write(path, json)?;
    }
    Ok(results.len())
}

/// Write a single "no tests reported" skipped marker so downstream
/// tooling (like the Allure CLI) always sees at least one result.
pub fn write_empty_marker(
    output_dir: &Path,
    framework: &str,
    language: &str,
) -> std::io::Result<()> {
    std::fs::create_dir_all(output_dir)?;
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let message = format!("The test run produced no {framework} events.");
    let marker = TestResult {
        uuid: uuid::Uuid::new_v4().to_string(),
        name: "no_tests_reported".to_string(),
        full_name: "no_tests_reported".to_string(),
        status: "skipped".to_string(),
        stage: "finished".to_string(),
        start: now_ms,
        stop: now_ms,
        labels: vec![
            Label::new("suite", "meta"),
            Label::new("framework", framework),
            Label::new("language", language),
        ],
        ..Default::default()
    }
    .with_status_details(message, String::new());
    let path = output_dir.join(format!("{}-result.json", marker.uuid));
    let json = serde_json::to_string_pretty(&marker).expect("serialize marker");
    std::fs::write(path, json)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn make(name: &str, status: &str) -> TestResult {
        TestResult {
            uuid: uuid::Uuid::new_v4().to_string(),
            name: name.to_string(),
            full_name: name.to_string(),
            status: status.to_string(),
            stage: "finished".to_string(),
            start: 0,
            stop: 1,
            ..Default::default()
        }
    }

    #[test]
    fn write_all_creates_one_file_per_result() {
        let dir = TempDir::new().expect("tmp");
        let results = vec![make("a", "passed"), make("b", "failed")];
        assert_eq!(write_all(&results, dir.path()).expect("write"), 2);
        let files: Vec<_> = std::fs::read_dir(dir.path())
            .expect("read")
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(files.len(), 2);
    }

    #[test]
    fn write_empty_marker_writes_one_skipped_file() {
        let dir = TempDir::new().expect("tmp");
        write_empty_marker(dir.path(), "cargo-test", "rust").expect("marker");
        let files: Vec<_> = std::fs::read_dir(dir.path())
            .expect("read")
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(files.len(), 1);
        let content = std::fs::read_to_string(files[0].path()).expect("read");
        assert!(content.contains("\"status\": \"skipped\""));
        assert!(content.contains("no_tests_reported"));
    }
}
