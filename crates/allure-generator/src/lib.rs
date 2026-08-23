//! Reads `allure-results/*.json` and writes a self-contained HTML
//! report to `output_dir/index.html`.
//!
//! Intentionally simple: static HTML, inline CSS, no JS, no external
//! assets. Trades the feature-rich Allure webapp UI (search, timelines,
//! categories drill-down) for a pure-Rust pipeline with no JVM
//! dependency.

use allure_core::{Plugin, TestResult};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub fn generate_report<P: AsRef<Path>>(
    results_dir: P,
    output_dir: P,
    plugins: &[Box<dyn Plugin>],
) -> Result<(), Box<dyn std::error::Error>> {
    let mut results = load_results(&results_dir)?;
    for plugin in plugins {
        plugin.process(&mut results);
    }
    fs::create_dir_all(&output_dir)?;
    fs::write(
        output_dir.as_ref().join("index.html"),
        render_html(&results),
    )?;
    Ok(())
}

fn load_results<P: AsRef<Path>>(dir: P) -> Result<Vec<TestResult>, Box<dyn std::error::Error>> {
    let mut results = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().and_then(|s| s.to_str()) == Some("json") {
            let data = fs::read_to_string(&path)?;
            let result: TestResult = serde_json::from_str(&data)?;
            results.push(result);
        }
    }
    Ok(results)
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Summary {
    passed: usize,
    failed: usize,
    skipped: usize,
    broken: usize,
    unknown: usize,
}

impl Summary {
    fn total(&self) -> usize {
        self.passed + self.failed + self.skipped + self.broken + self.unknown
    }
}

fn aggregate(results: &[TestResult]) -> Summary {
    let mut s = Summary::default();
    for r in results {
        match r.status.as_str() {
            "passed" => s.passed += 1,
            "failed" => s.failed += 1,
            "skipped" => s.skipped += 1,
            "broken" => s.broken += 1,
            _ => s.unknown += 1,
        }
    }
    s
}

fn group_by_suite(results: &[TestResult]) -> BTreeMap<String, Vec<&TestResult>> {
    let mut map: BTreeMap<String, Vec<&TestResult>> = BTreeMap::new();
    for r in results {
        let suite = r.label("suite").unwrap_or("unnamed").to_string();
        map.entry(suite).or_default().push(r);
    }
    map
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

fn format_duration(start: u64, stop: u64) -> String {
    let ms = stop.saturating_sub(start);
    if ms < 1000 {
        format!("{ms}ms")
    } else {
        format!("{:.2}s", ms as f64 / 1000.0)
    }
}

fn render_html(results: &[TestResult]) -> String {
    let summary = aggregate(results);
    let mut html = String::new();
    html.push_str(HTML_HEAD);
    html.push_str("<body><h1>Test Report</h1>\n");
    html.push_str(&format!(
        "<p class=\"meta\">{} tests total</p>\n",
        summary.total()
    ));
    render_summary(&mut html, &summary);
    for (suite, tests) in group_by_suite(results) {
        render_suite(&mut html, &suite, &tests);
    }
    html.push_str("</body></html>\n");
    html
}

fn render_summary(html: &mut String, s: &Summary) {
    html.push_str("<div class=\"summary\">\n");
    for (label, count, class) in [
        ("passed", s.passed, "stat-passed"),
        ("failed", s.failed, "stat-failed"),
        ("skipped", s.skipped, "stat-skipped"),
        ("broken", s.broken, "stat-broken"),
    ] {
        if count > 0 {
            html.push_str(&format!(
                "  <div class=\"stat {class}\">{count} {label}</div>\n"
            ));
        }
    }
    html.push_str("</div>\n");
}

fn render_suite(html: &mut String, suite: &str, tests: &[&TestResult]) {
    html.push_str(&format!(
        "<section class=\"suite\"><h2>{}</h2>\n<table>\n<thead><tr><th>Test</th><th>Status</th><th>Duration</th></tr></thead>\n<tbody>\n",
        escape(suite)
    ));
    for t in tests {
        let status_class = match t.status.as_str() {
            "passed" => "status-passed",
            "failed" => "status-failed",
            "skipped" => "status-skipped",
            "broken" => "status-broken",
            _ => "status-unknown",
        };
        html.push_str(&format!(
            "<tr><td>{}</td><td><span class=\"status {status_class}\">{}</span></td><td>{}</td></tr>\n",
            escape(&t.name),
            escape(&t.status),
            format_duration(t.start, t.stop),
        ));
        if let Some(details) = &t.status_details {
            if !details.message.is_empty() || !details.trace.is_empty() {
                html.push_str(&format!(
                    "<tr><td colspan=\"3\"><details><summary>{}</summary><pre>{}</pre></details></td></tr>\n",
                    escape(&details.message),
                    escape(&details.trace),
                ));
            }
        }
    }
    html.push_str("</tbody></table></section>\n");
}

const HTML_HEAD: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Test Report</title>
<style>
body{font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",sans-serif;margin:2em;color:#24292f;max-width:1200px;}
h1{border-bottom:2px solid #d0d7de;padding-bottom:.5em;}
.meta{color:#57606a;margin:0 0 1em 0;}
.summary{display:flex;gap:.75em;margin:1em 0 2em 0;flex-wrap:wrap;}
.stat{padding:.5em 1em;border-radius:6px;font-weight:600;}
.stat-passed{background:#dcffe4;color:#135a2b;}
.stat-failed{background:#ffe4e4;color:#7d1414;}
.stat-skipped{background:#fff8c4;color:#6b5b00;}
.stat-broken{background:#ffe4c4;color:#8f4700;}
.suite{margin:2em 0;}
.suite h2{color:#24292f;margin-bottom:.5em;font-size:1.15em;color:#57606a;font-weight:600;}
table{border-collapse:collapse;width:100%;}
th,td{padding:.5em .75em;text-align:left;border-bottom:1px solid #d0d7de;}
th{background:#f6f8fa;font-size:.85em;color:#57606a;text-transform:uppercase;letter-spacing:.05em;}
.status{font-weight:600;padding:.15em .5em;border-radius:3px;font-size:.85em;}
.status-passed{background:#dcffe4;color:#135a2b;}
.status-failed{background:#ffe4e4;color:#7d1414;}
.status-skipped{background:#fff8c4;color:#6b5b00;}
.status-broken{background:#ffe4c4;color:#8f4700;}
.status-unknown{background:#eaeef2;color:#57606a;}
details{margin:.25em 0;}
summary{cursor:pointer;color:#7d1414;font-weight:600;}
pre{background:#f6f8fa;padding:.75em;border-radius:4px;overflow-x:auto;margin:.5em 0 0 0;}
</style></head>
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use allure_core::{Label, StatusDetails};
    use tempfile::TempDir;

    fn make(name: &str, status: &str, suite: &str) -> TestResult {
        TestResult {
            uuid: format!("uuid-{name}"),
            name: name.to_string(),
            full_name: name.to_string(),
            status: status.to_string(),
            stage: "finished".to_string(),
            start: 0,
            stop: 10,
            labels: vec![Label::new("suite", suite)],
            steps: vec![],
            attachments: vec![],
            parameters: vec![],
            status_details: None,
        }
    }

    #[test]
    fn aggregate_counts_each_status() {
        let results = vec![
            make("a", "passed", "s"),
            make("b", "passed", "s"),
            make("c", "failed", "s"),
            make("d", "skipped", "s"),
        ];
        let s = aggregate(&results);
        assert_eq!(s.passed, 2);
        assert_eq!(s.failed, 1);
        assert_eq!(s.skipped, 1);
        assert_eq!(s.total(), 4);
    }

    #[test]
    fn group_by_suite_bins_by_suite_label() {
        let results = vec![
            make("a", "passed", "alpha"),
            make("b", "passed", "beta"),
            make("c", "passed", "alpha"),
        ];
        let map = group_by_suite(&results);
        assert_eq!(map.len(), 2);
        assert_eq!(map["alpha"].len(), 2);
        assert_eq!(map["beta"].len(), 1);
    }

    #[test]
    fn group_by_suite_falls_back_to_unnamed_when_label_missing() {
        let mut result = make("t", "passed", "");
        result.labels.clear();
        let results = [result];
        let map = group_by_suite(&results);
        assert!(map.contains_key("unnamed"));
    }

    #[test]
    fn render_html_escapes_test_names() {
        let results = vec![make("<script>", "passed", "s")];
        let html = render_html(&results);
        assert!(html.contains("&lt;script&gt;"));
        assert!(!html.contains("<script>"));
    }

    #[test]
    fn render_html_includes_status_details_for_failed_tests() {
        let mut result = make("boom", "failed", "s");
        result.status_details = Some(StatusDetails {
            message: "assertion failed".to_string(),
            trace: "at line 42".to_string(),
        });
        let html = render_html(&[result]);
        assert!(html.contains("assertion failed"));
        assert!(html.contains("at line 42"));
    }

    #[test]
    fn generate_report_writes_index_html_with_summary() {
        let results_dir = TempDir::new().expect("tmp results");
        let output_dir = TempDir::new().expect("tmp output");

        fs::write(
            results_dir.path().join("one.json"),
            r#"{"uuid":"u1","name":"n","fullName":"n","status":"passed","stage":"finished","start":0,"stop":5,"labels":[{"name":"suite","value":"smoke"}],"steps":[],"attachments":[],"parameters":[]}"#,
        )
        .expect("seed");

        generate_report(results_dir.path(), output_dir.path(), &[]).expect("generate");

        let body = fs::read_to_string(output_dir.path().join("index.html")).expect("read");
        assert!(body.contains("Test Report"));
        assert!(body.contains("1 passed"));
        assert!(body.contains("smoke"));
        assert!(body.contains("<td>n</td>"));
    }
}
