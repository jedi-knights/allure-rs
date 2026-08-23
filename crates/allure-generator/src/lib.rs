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
    write_json(&widgets.join("behaviors.json"), &behaviors_widget(results))?;
    write_json(&widgets.join("packages.json"), &packages_widget(results))?;
    write_json(
        &widgets.join("categories.json"),
        &categories_widget(results),
    )?;
    write_json(
        &widgets.join("status-chart.json"),
        &per_test_widget(results),
    )?;
    write_json(&widgets.join("severity.json"), &per_test_widget(results))?;
    write_json(&widgets.join("duration.json"), &per_test_widget(results))?;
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

/// Grouped-widget builder used by suites/behaviors/packages/categories.
/// `key` picks the group name from a result (returning None to skip the
/// test entirely); `uid_prefix` scopes generated UIDs so the same group
/// name in two different widgets doesn't collide.
fn grouped_widget<F>(results: &[TestResult], uid_prefix: &str, mut key: F) -> GroupedWidget
where
    F: FnMut(&TestResult) -> Option<String>,
{
    let mut groups: BTreeMap<String, Vec<&TestResult>> = BTreeMap::new();
    for r in results {
        if let Some(name) = key(r) {
            groups.entry(name).or_default().push(r);
        }
    }
    GroupedWidget {
        total: groups.len(),
        items: groups
            .into_iter()
            .map(|(name, tests)| GroupItem {
                uid: uid(&format!("{uid_prefix}:{name}")),
                statistic: statistic_of_refs(&tests),
                name,
            })
            .collect(),
    }
}

fn suites_widget(results: &[TestResult]) -> GroupedWidget {
    grouped_widget(results, "suite", |r| {
        Some(r.label("suite").unwrap_or("unnamed").to_string())
    })
}

fn behaviors_widget(results: &[TestResult]) -> GroupedWidget {
    // Only tests carrying a `feature` label appear in the Behaviors view.
    grouped_widget(results, "feature", |r| {
        r.label("feature").map(str::to_string)
    })
}

fn packages_widget(results: &[TestResult]) -> GroupedWidget {
    grouped_widget(results, "package", |r| {
        Some(r.label("package").unwrap_or("unnamed").to_string())
    })
}

fn categories_widget(results: &[TestResult]) -> GroupedWidget {
    grouped_widget(results, "category", |r| {
        default_category(&r.status).map(str::to_string)
    })
}

/// Default Allure categorization: failed → product defect, broken →
/// test defect. Everything else is uncategorized.
fn default_category(status: &str) -> Option<&'static str> {
    match status {
        "failed" => Some("Product defects"),
        "broken" => Some("Test defects"),
        _ => None,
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
    write_json(&data.join("behaviors.json"), &behaviors_tree(results))?;
    write_json(&data.join("packages.json"), &packages_tree(results))?;
    write_json(&data.join("timeline.json"), &timeline_tree(results))?;
    write_json(&data.join("categories.json"), &categories_tree(results))?;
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

fn make_leaf(t: &TestResult, parent_uid: &str) -> TreeNode {
    TreeNode::Leaf {
        name: t.name.clone(),
        uid: uid(&t.full_name),
        parent_uid: parent_uid.to_string(),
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
    }
}

/// Build a flat one-level tree: root -> Group per key -> Leaf per test.
/// `key` returns None to skip a test entirely.
fn flat_tree<F>(tree_name: &str, uid_prefix: &str, results: &[TestResult], mut key: F) -> Tree
where
    F: FnMut(&TestResult) -> Option<String>,
{
    let mut groups: BTreeMap<String, Vec<&TestResult>> = BTreeMap::new();
    for r in results {
        if let Some(name) = key(r) {
            groups.entry(name).or_default().push(r);
        }
    }
    let children = groups
        .into_iter()
        .map(|(name, tests)| {
            let group_uid = uid(&format!("{uid_prefix}:{name}"));
            let leaves = tests.iter().map(|t| make_leaf(t, &group_uid)).collect();
            TreeNode::Group {
                name,
                uid: group_uid,
                children: leaves,
            }
        })
        .collect();
    Tree {
        uid: uid(&format!("tree:{tree_name}")),
        name: tree_name.to_string(),
        children,
    }
}

fn suites_tree(results: &[TestResult]) -> Tree {
    flat_tree("suites", "suite", results, |r| {
        Some(r.label("suite").unwrap_or("unnamed").to_string())
    })
}

fn packages_tree(results: &[TestResult]) -> Tree {
    flat_tree("packages", "package", results, |r| {
        Some(r.label("package").unwrap_or("unnamed").to_string())
    })
}

fn categories_tree(results: &[TestResult]) -> Tree {
    flat_tree("categories", "category", results, |r| {
        default_category(&r.status).map(str::to_string)
    })
}

/// Behaviors: feature → (optional story) → test. Tests without a
/// `feature` label are omitted (matches Java Allure's behavior).
fn behaviors_tree(results: &[TestResult]) -> Tree {
    let mut features: BTreeMap<String, BTreeMap<Option<String>, Vec<&TestResult>>> =
        BTreeMap::new();
    for r in results {
        let Some(feature) = r.label("feature") else {
            continue;
        };
        let story = r.label("story").map(str::to_string);
        features
            .entry(feature.to_string())
            .or_default()
            .entry(story)
            .or_default()
            .push(r);
    }

    let children = features
        .into_iter()
        .map(|(feature, stories)| {
            let feature_uid = uid(&format!("feature:{feature}"));
            let mut feature_children: Vec<TreeNode> = Vec::new();
            for (story, tests) in stories {
                match story {
                    Some(story_name) => {
                        let story_uid = uid(&format!("feature:{feature}/story:{story_name}"));
                        let leaves = tests.iter().map(|t| make_leaf(t, &story_uid)).collect();
                        feature_children.push(TreeNode::Group {
                            name: story_name,
                            uid: story_uid,
                            children: leaves,
                        });
                    }
                    None => {
                        for t in &tests {
                            feature_children.push(make_leaf(t, &feature_uid));
                        }
                    }
                }
            }
            TreeNode::Group {
                name: feature,
                uid: feature_uid,
                children: feature_children,
            }
        })
        .collect();

    Tree {
        uid: uid("tree:behaviors"),
        name: "behaviors".to_string(),
        children,
    }
}

/// Timeline: single Default host → single Default thread → tests
/// ordered by start time. Host/thread bucketing requires labels we do
/// not collect today; this is the shape Allure's UI expects.
fn timeline_tree(results: &[TestResult]) -> Tree {
    let host_uid = uid("host:Default");
    let thread_uid = uid("host:Default/thread:Default");
    let mut ordered: Vec<&TestResult> = results.iter().collect();
    ordered.sort_by_key(|r| r.start);
    let thread_leaves: Vec<TreeNode> = ordered.iter().map(|t| make_leaf(t, &thread_uid)).collect();
    let thread_group = TreeNode::Group {
        name: "Default".to_string(),
        uid: thread_uid,
        children: thread_leaves,
    };
    let host_group = TreeNode::Group {
        name: "Default".to_string(),
        uid: host_uid,
        children: vec![thread_group],
    };
    Tree {
        uid: uid("tree:timeline"),
        name: "timeline".to_string(),
        children: vec![host_group],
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

    fn with_labels(name: &str, status: &str, labels: Vec<Label>) -> TestResult {
        TestResult {
            uuid: format!("uuid-{name}"),
            name: name.to_string(),
            full_name: format!("full::{name}"),
            status: status.to_string(),
            stage: "finished".to_string(),
            start: 0,
            stop: 10,
            labels,
            steps: vec![],
            attachments: vec![],
            parameters: vec![],
            status_details: None,
        }
    }

    #[test]
    fn behaviors_widget_only_counts_tests_with_a_feature_label() {
        let results = vec![
            with_labels("a", "passed", vec![Label::new("feature", "F1")]),
            with_labels("b", "passed", vec![Label::new("feature", "F2")]),
            with_labels("c", "passed", vec![Label::new("suite", "S")]), // no feature
        ];
        let w = behaviors_widget(&results);
        assert_eq!(w.total, 2);
        let names: Vec<&str> = w.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, vec!["F1", "F2"]);
    }

    #[test]
    fn behaviors_tree_nests_story_under_feature_when_present() {
        let results = vec![
            with_labels(
                "a",
                "passed",
                vec![
                    Label::new("feature", "checkout"),
                    Label::new("story", "cart"),
                ],
            ),
            with_labels(
                "b",
                "passed",
                vec![
                    Label::new("feature", "checkout"),
                    Label::new("story", "cart"),
                ],
            ),
            with_labels("c", "passed", vec![Label::new("feature", "checkout")]),
        ];
        let tree = behaviors_tree(&results);
        assert_eq!(tree.children.len(), 1);
        let TreeNode::Group { name, children, .. } = &tree.children[0] else {
            panic!("expected Group under root");
        };
        assert_eq!(name, "checkout");
        let (groups, leaves): (Vec<_>, Vec<_>) = children
            .iter()
            .partition(|n| matches!(n, TreeNode::Group { .. }));
        assert_eq!(groups.len(), 1); // "cart" story group
        assert_eq!(leaves.len(), 1); // direct leaf for "c"
    }

    #[test]
    fn packages_widget_groups_by_package_label_with_unnamed_fallback() {
        let results = vec![
            with_labels("a", "passed", vec![Label::new("package", "crate_a")]),
            with_labels("b", "passed", vec![Label::new("package", "crate_a")]),
            with_labels("c", "passed", vec![Label::new("package", "crate_b")]),
            with_labels("d", "passed", vec![]), // no package label -> unnamed
        ];
        let w = packages_widget(&results);
        assert_eq!(w.total, 3);
        let counts: BTreeMap<&str, usize> = w
            .items
            .iter()
            .map(|i| (i.name.as_str(), i.statistic.total))
            .collect();
        assert_eq!(counts["crate_a"], 2);
        assert_eq!(counts["crate_b"], 1);
        assert_eq!(counts["unnamed"], 1);
    }

    #[test]
    fn categories_widget_bins_failed_as_product_broken_as_test_defect() {
        let results = vec![
            make("a", "passed", "s", 0, 1),
            make("b", "failed", "s", 0, 1),
            make("c", "failed", "s", 0, 1),
            make("d", "broken", "s", 0, 1),
        ];
        let w = categories_widget(&results);
        let counts: BTreeMap<&str, usize> = w
            .items
            .iter()
            .map(|i| (i.name.as_str(), i.statistic.total))
            .collect();
        assert_eq!(counts.get("Product defects").copied(), Some(2));
        assert_eq!(counts.get("Test defects").copied(), Some(1));
        assert!(!counts.contains_key("passed")); // passed tests are not categorized
    }

    #[test]
    fn timeline_tree_orders_leaves_by_start_time_under_default_host_thread() {
        let results = vec![
            make("late", "passed", "s", 500, 600),
            make("early", "passed", "s", 100, 200),
            make("middle", "passed", "s", 300, 400),
        ];
        let tree = timeline_tree(&results);
        assert_eq!(tree.children.len(), 1);
        let host = &tree.children[0];
        let TreeNode::Group {
            children: hosts, ..
        } = host
        else {
            panic!("expected host Group");
        };
        assert_eq!(hosts.len(), 1);
        let TreeNode::Group {
            children: leaves, ..
        } = &hosts[0]
        else {
            panic!("expected thread Group");
        };
        let ordered_names: Vec<&str> = leaves
            .iter()
            .map(|n| match n {
                TreeNode::Leaf { name, .. } => name.as_str(),
                _ => panic!("expected Leaf"),
            })
            .collect();
        assert_eq!(ordered_names, vec!["early", "middle", "late"]);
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
            "packages.json",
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
