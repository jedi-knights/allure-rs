//! Reads `allure-results/*.json` and emits a full Allure 2 report:
//! vendored SPA + widgets + data trees + per-test detail files.
//!
//! The vendored web application is bundled at compile time via
//! `include_dir`; at generate time it is extracted into `output_dir`
//! alongside the JSON files the SPA fetches at load time.

use allure_core::{Plugin, TestResult};
use include_dir::{include_dir, Dir};
use md5::{Digest, Md5};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

static WEBAPP: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/vendor/allure2");

pub fn generate_report<P: AsRef<Path>>(
    results_dir: P,
    output_dir: P,
    plugins: &[Box<dyn Plugin>],
) -> Result<(), Box<dyn std::error::Error>> {
    let mut results = load_results(&results_dir)?;
    for plugin in plugins {
        plugin.process(&mut results);
    }
    let output = output_dir.as_ref();
    fs::create_dir_all(output)?;
    extract_webapp(output)?;
    write_index_html(output)?;
    write_widgets(&results, output)?;
    write_data_trees(&results, output)?;
    write_test_cases(&results, output)?;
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

/// Copy every file under `vendor/allure2/` into `output`, preserving
/// the subdirectory layout the SPA expects (e.g. `plugin/behaviors/`).
fn extract_webapp(output: &Path) -> std::io::Result<()> {
    WEBAPP.extract(output)
}

/// Deterministic 16-char hex UID from a stable input (usually
/// `fullName`). The SPA uses UIDs for tree parent/child linkage and
/// test-case file names; only intra-report uniqueness matters, but
/// hashing keeps them stable across runs so history can wire up later.
fn uid(input: &str) -> String {
    let digest = Md5::digest(input.as_bytes());
    digest
        .iter()
        .take(8)
        .fold(String::with_capacity(16), |mut acc, b| {
            use std::fmt::Write;
            write!(&mut acc, "{b:02x}").expect("write to string");
            acc
        })
}

#[derive(Debug, Default, Serialize)]
struct Statistic {
    failed: usize,
    broken: usize,
    skipped: usize,
    passed: usize,
    unknown: usize,
    total: usize,
}

impl Statistic {
    fn accumulate(&mut self, status: &str) {
        match status {
            "passed" => self.passed += 1,
            "failed" => self.failed += 1,
            "skipped" => self.skipped += 1,
            "broken" => self.broken += 1,
            _ => self.unknown += 1,
        }
        self.total += 1;
    }

    fn of(results: &[TestResult]) -> Self {
        let mut s = Self::default();
        for r in results {
            s.accumulate(&r.status);
        }
        s
    }
}

#[derive(Debug, Serialize)]
struct Time {
    start: u64,
    stop: u64,
    duration: u64,
}

impl Time {
    fn from(start: u64, stop: u64) -> Self {
        Self {
            start,
            stop,
            duration: stop.saturating_sub(start),
        }
    }
}

fn write_index_html(output: &Path) -> std::io::Result<()> {
    // Hand-authored equivalent of Allure's Freemarker template. Loads
    // the same JS/CSS the SPA needs; drops Allure's Google Analytics.
    let html = r#"<!DOCTYPE html>
<html dir="ltr" lang="en">
<head>
    <meta charset="utf-8">
    <title>Test Report</title>
    <link rel="icon" href="favicon.ico">
    <link rel="stylesheet" type="text/css" href="styles.css">
    <link rel="stylesheet" type="text/css" href="plugin/screen-diff/styles.css">
</head>
<body>
    <div id="alert"></div>
    <div id="content">
        <span class="spinner"><span class="spinner__circle"></span></span>
    </div>
    <div id="popup"></div>
    <script src="app.js"></script>
    <script src="plugin/behaviors/index.js"></script>
    <script src="plugin/packages/index.js"></script>
    <script src="plugin/screen-diff/index.js"></script>
</body>
</html>
"#;
    fs::write(output.join("index.html"), html)
}

// ---------- Widgets (widgets/*.json) ----------

fn write_widgets(results: &[TestResult], output: &Path) -> std::io::Result<()> {
    let widgets = output.join("widgets");
    fs::create_dir_all(&widgets)?;
    write_json(&widgets.join("summary.json"), &summary_widget(results))?;
    write_json(&widgets.join("suites.json"), &suites_widget(results))?;
    write_json(
        &widgets.join("status-chart.json"),
        &per_test_widget(results),
    )?;
    write_json(&widgets.join("severity.json"), &per_test_widget(results))?;
    write_json(&widgets.join("duration.json"), &per_test_widget(results))?;
    write_json(&widgets.join("behaviors.json"), &empty_grouped())?;
    write_json(&widgets.join("categories.json"), &empty_grouped())?;
    write_json(&widgets.join("environment.json"), &Vec::<()>::new())?;
    write_json(&widgets.join("executors.json"), &Vec::<()>::new())?;
    write_json(&widgets.join("launch.json"), &Vec::<()>::new())?;
    write_json(&widgets.join("history-trend.json"), &Vec::<()>::new())?;
    write_json(&widgets.join("retry-trend.json"), &Vec::<()>::new())?;
    write_json(&widgets.join("duration-trend.json"), &Vec::<()>::new())?;
    write_json(&widgets.join("categories-trend.json"), &Vec::<()>::new())?;
    Ok(())
}

#[derive(Serialize)]
struct SummaryWidget {
    #[serde(rename = "reportName")]
    report_name: String,
    #[serde(rename = "testRuns")]
    test_runs: Vec<()>,
    statistic: Statistic,
    time: Time,
}

fn summary_widget(results: &[TestResult]) -> SummaryWidget {
    let stat = Statistic::of(results);
    let (start, stop) = results.iter().fold((u64::MAX, 0u64), |(s, e), r| {
        (s.min(r.start), e.max(r.stop))
    });
    let start = if start == u64::MAX { 0 } else { start };
    SummaryWidget {
        report_name: "Test Report".to_string(),
        test_runs: Vec::new(),
        statistic: stat,
        time: Time::from(start, stop),
    }
}

#[derive(Serialize)]
struct GroupedWidget {
    total: usize,
    items: Vec<GroupItem>,
}

#[derive(Serialize)]
struct GroupItem {
    uid: String,
    name: String,
    statistic: Statistic,
}

fn empty_grouped() -> GroupedWidget {
    GroupedWidget {
        total: 0,
        items: Vec::new(),
    }
}

fn suites_widget(results: &[TestResult]) -> GroupedWidget {
    let mut groups: BTreeMap<String, Vec<&TestResult>> = BTreeMap::new();
    for r in results {
        let suite = r.label("suite").unwrap_or("unnamed").to_string();
        groups.entry(suite).or_default().push(r);
    }
    GroupedWidget {
        total: groups.len(),
        items: groups
            .into_iter()
            .map(|(name, tests)| GroupItem {
                uid: uid(&format!("suite:{name}")),
                statistic: statistic_of_refs(&tests),
                name,
            })
            .collect(),
    }
}

fn statistic_of_refs(results: &[&TestResult]) -> Statistic {
    let mut s = Statistic::default();
    for r in results {
        s.accumulate(&r.status);
    }
    s
}

#[derive(Serialize)]
struct PerTestEntry {
    uid: String,
    name: String,
    time: Time,
    status: String,
    severity: String,
}

fn per_test_widget(results: &[TestResult]) -> Vec<PerTestEntry> {
    results
        .iter()
        .map(|r| PerTestEntry {
            uid: uid(&r.full_name),
            name: r.name.clone(),
            time: Time::from(r.start, r.stop),
            status: r.status.clone(),
            severity: "normal".to_string(),
        })
        .collect()
}

// ---------- Data trees (data/*.json) ----------

fn write_data_trees(results: &[TestResult], output: &Path) -> std::io::Result<()> {
    let data = output.join("data");
    fs::create_dir_all(&data)?;
    write_json(&data.join("suites.json"), &suites_tree(results))?;
    write_json(&data.join("behaviors.json"), &empty_tree("behaviors"))?;
    write_json(&data.join("packages.json"), &empty_tree("packages"))?;
    write_json(&data.join("timeline.json"), &empty_tree("timeline"))?;
    write_json(&data.join("categories.json"), &empty_tree("categories"))?;
    Ok(())
}

#[derive(Serialize)]
struct Tree {
    uid: String,
    name: String,
    children: Vec<TreeNode>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum TreeNode {
    Group {
        name: String,
        uid: String,
        children: Vec<TreeNode>,
    },
    Leaf {
        name: String,
        uid: String,
        #[serde(rename = "parentUid")]
        parent_uid: String,
        status: String,
        time: Time,
        flaky: bool,
        #[serde(rename = "newFailed")]
        new_failed: bool,
        #[serde(rename = "newPassed")]
        new_passed: bool,
        #[serde(rename = "newBroken")]
        new_broken: bool,
        #[serde(rename = "retriesCount")]
        retries_count: usize,
        #[serde(rename = "retriesStatusChange")]
        retries_status_change: bool,
        parameters: Vec<()>,
        tags: Vec<()>,
    },
}

fn empty_tree(name: &str) -> Tree {
    Tree {
        uid: uid(&format!("tree:{name}")),
        name: name.to_string(),
        children: Vec::new(),
    }
}

fn suites_tree(results: &[TestResult]) -> Tree {
    let root_uid = uid("tree:suites");
    let mut groups: BTreeMap<String, Vec<&TestResult>> = BTreeMap::new();
    for r in results {
        let suite = r.label("suite").unwrap_or("unnamed").to_string();
        groups.entry(suite).or_default().push(r);
    }
    let children = groups
        .into_iter()
        .map(|(suite, tests)| {
            let group_uid = uid(&format!("suite:{suite}"));
            let leaf_children = tests
                .iter()
                .map(|t| TreeNode::Leaf {
                    name: t.name.clone(),
                    uid: uid(&t.full_name),
                    parent_uid: group_uid.clone(),
                    status: t.status.clone(),
                    time: Time::from(t.start, t.stop),
                    flaky: false,
                    new_failed: false,
                    new_passed: false,
                    new_broken: false,
                    retries_count: 0,
                    retries_status_change: false,
                    parameters: Vec::new(),
                    tags: Vec::new(),
                })
                .collect();
            TreeNode::Group {
                name: suite,
                uid: group_uid,
                children: leaf_children,
            }
        })
        .collect();
    Tree {
        uid: root_uid,
        name: "suites".to_string(),
        children,
    }
}

// ---------- Per-test detail (data/test-cases/{uid}.json) ----------

fn write_test_cases(results: &[TestResult], output: &Path) -> std::io::Result<()> {
    let dir = output.join("data").join("test-cases");
    fs::create_dir_all(&dir)?;
    for r in results {
        let case_uid = uid(&r.full_name);
        let file = dir.join(format!("{case_uid}.json"));
        write_json(&file, &test_case_detail(r, &case_uid))?;
    }
    Ok(())
}

#[derive(Serialize)]
struct TestCaseDetail<'a> {
    uid: String,
    name: &'a str,
    #[serde(rename = "fullName")]
    full_name: &'a str,
    time: Time,
    status: &'a str,
    flaky: bool,
    #[serde(rename = "newFailed")]
    new_failed: bool,
    #[serde(rename = "newBroken")]
    new_broken: bool,
    #[serde(rename = "newPassed")]
    new_passed: bool,
    #[serde(rename = "retriesCount")]
    retries_count: usize,
    #[serde(rename = "retriesStatusChange")]
    retries_status_change: bool,
    #[serde(rename = "beforeStages")]
    before_stages: Vec<()>,
    #[serde(rename = "afterStages")]
    after_stages: Vec<()>,
    labels: &'a Vec<allure_core::Label>,
    parameters: &'a Vec<allure_core::Parameter>,
    links: Vec<()>,
    hidden: bool,
    retry: bool,
    extra: TestCaseExtra,
    source: String,
    #[serde(rename = "statusMessage", skip_serializing_if = "Option::is_none")]
    status_message: Option<String>,
    #[serde(rename = "statusTrace", skip_serializing_if = "Option::is_none")]
    status_trace: Option<String>,
}

#[derive(Serialize)]
struct TestCaseExtra {
    severity: String,
    categories: Vec<()>,
    tags: Vec<()>,
}

fn test_case_detail<'a>(r: &'a TestResult, case_uid: &str) -> TestCaseDetail<'a> {
    TestCaseDetail {
        uid: case_uid.to_string(),
        name: &r.name,
        full_name: &r.full_name,
        time: Time::from(r.start, r.stop),
        status: &r.status,
        flaky: false,
        new_failed: false,
        new_broken: false,
        new_passed: false,
        retries_count: 0,
        retries_status_change: false,
        before_stages: Vec::new(),
        after_stages: Vec::new(),
        labels: &r.labels,
        parameters: &r.parameters,
        links: Vec::new(),
        hidden: false,
        retry: false,
        extra: TestCaseExtra {
            severity: "normal".to_string(),
            categories: Vec::new(),
            tags: Vec::new(),
        },
        source: format!("{case_uid}.json"),
        status_message: r.status_details.as_ref().map(|d| d.message.clone()),
        status_trace: r.status_details.as_ref().map(|d| d.trace.clone()),
    }
}

// ---------- JSON writer ----------

fn write_json<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    let json = serde_json::to_string(value).expect("serialize");
    fs::write(path, json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use allure_core::{Label, StatusDetails};
    use tempfile::TempDir;

    fn make(name: &str, status: &str, suite: &str, start: u64, stop: u64) -> TestResult {
        TestResult {
            uuid: format!("uuid-{name}"),
            name: name.to_string(),
            full_name: format!("{suite}::{name}"),
            status: status.to_string(),
            stage: "finished".to_string(),
            start,
            stop,
            labels: vec![Label::new("suite", suite)],
            steps: vec![],
            attachments: vec![],
            parameters: vec![],
            status_details: None,
        }
    }

    #[test]
    fn uid_is_16_hex_chars_and_deterministic() {
        let a = uid("suite::test_alpha");
        assert_eq!(a.len(), 16);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(uid("suite::test_alpha"), a);
    }

    #[test]
    fn statistic_counts_each_status() {
        let results = vec![
            make("a", "passed", "s", 0, 10),
            make("b", "failed", "s", 10, 20),
            make("c", "skipped", "s", 20, 30),
        ];
        let s = Statistic::of(&results);
        assert_eq!(s.passed, 1);
        assert_eq!(s.failed, 1);
        assert_eq!(s.skipped, 1);
        assert_eq!(s.total, 3);
    }

    #[test]
    fn summary_widget_captures_time_range() {
        let results = vec![
            make("a", "passed", "s", 100, 200),
            make("b", "passed", "s", 50, 300),
        ];
        let w = summary_widget(&results);
        assert_eq!(w.time.start, 50);
        assert_eq!(w.time.stop, 300);
        assert_eq!(w.statistic.total, 2);
    }

    #[test]
    fn suites_tree_groups_by_suite_label() {
        let results = vec![
            make("a", "passed", "alpha", 0, 10),
            make("b", "passed", "beta", 20, 30),
            make("c", "passed", "alpha", 40, 50),
        ];
        let tree = suites_tree(&results);
        assert_eq!(tree.name, "suites");
        assert_eq!(tree.children.len(), 2);
    }

    #[test]
    fn generate_report_emits_all_required_files() {
        let results_dir = TempDir::new().expect("tmp results");
        let output_dir = TempDir::new().expect("tmp output");
        fs::write(
            results_dir.path().join("t.json"),
            r#"{"uuid":"u1","name":"n","fullName":"s::n","status":"passed","stage":"finished","start":0,"stop":5,"labels":[{"name":"suite","value":"s"}],"steps":[],"attachments":[],"parameters":[]}"#,
        )
        .expect("seed");

        generate_report(results_dir.path(), output_dir.path(), &[]).expect("generate");

        let out = output_dir.path();
        // Vendored assets
        assert!(out.join("index.html").exists());
        assert!(out.join("app.js").exists());
        assert!(out.join("styles.css").exists());
        // Required widgets
        for w in [
            "summary.json",
            "suites.json",
            "status-chart.json",
            "behaviors.json",
            "categories.json",
            "environment.json",
        ] {
            assert!(out.join("widgets").join(w).exists(), "missing widget: {w}");
        }
        // Data trees
        for d in [
            "suites.json",
            "behaviors.json",
            "packages.json",
            "timeline.json",
        ] {
            assert!(out.join("data").join(d).exists(), "missing data tree: {d}");
        }
        // Per-test detail
        assert_eq!(
            fs::read_dir(out.join("data").join("test-cases"))
                .unwrap()
                .count(),
            1
        );
    }

    #[test]
    fn test_case_detail_includes_status_message_when_present() {
        let mut r = make("boom", "failed", "s", 0, 10);
        r.status_details = Some(StatusDetails {
            message: "assertion failed".to_string(),
            trace: "at line 5".to_string(),
        });
        let detail = test_case_detail(&r, "abc123");
        assert_eq!(detail.status_message.as_deref(), Some("assertion failed"));
        assert_eq!(detail.status_trace.as_deref(), Some("at line 5"));
    }
}
