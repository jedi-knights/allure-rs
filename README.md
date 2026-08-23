# allure-rs

> **Rust-powered test result visualizer and static web server for Allure-style reports.**
> Generate, process, and serve test results from `allure-results/` using a fast, modular, and extensible CLI—built for automation, CI pipelines, and local dev workflows.

![CI](https://github.com/jedi-knights/allure-rs/actions/workflows/ci.yaml/badge.svg)
[![Test Report](https://github.com/jedi-knights/allure-rs/actions/workflows/report.yaml/badge.svg)](https://jedi-knights.github.io/allure-rs/)

---

## 🦀 Overview

**`allure-rs`** is a blazing-fast, modular alternative to [Allure2](https://github.com/allure-framework/allure2)—written entirely in Rust. It parses `allure-results` directories, generates clean static HTML reports, and serves them locally with a single command.

This tool is ideal for developers and QA teams who want a lightweight, dependency-free way to inspect and share test execution results.

---

## ✨ Features

* ⚡ Fast CLI for generating and serving reports
* 🦀 Zero-JVM pipeline — no `allure` (Java) CLI required
* 🔗 Compatible with `allure-results/` directories
* 🔌 Built-in `allure-adapt` bridge for `cargo test` and `go test` output
* 🏗 Serve static reports via embedded HTTP server (powered by `axum`)
* 🔹 Plugin architecture for extensibility
* 📊 Ready for CI/CD integration

---

## 💡 Use Cases

* Quickly preview test reports from your local machine
* Publish reports as part of CI/CD pipelines
* Extend reporting functionality via Rust plugins
* Replace Java-based Allure2 CLI with a performant Rust-native CLI

---

## 🚀 Quickstart

### 1. Install (from source)

```bash
cargo install --path .  # or build and run directly
```

### 2. Produce a results directory

`allure-rs generate` consumes any directory of files matching the [Allure result schema](https://allurereport.org/docs/how-it-works-test-result-file/) — one `<uuid>-result.json` per test. You produce that directory by instrumenting your test runner with an Allure adapter:

| Runner | Adapter docs | Example |
|---|---|---|
| pytest | [Allure pytest](https://allurereport.org/docs/pytest/) | `pytest --alluredir=allure-results` |
| Jest | [Allure Jest](https://allurereport.org/docs/jest/) | Configure `allure-jest` as a reporter in `jest.config.js` |
| JUnit 5 | [Allure JUnit 5](https://allurereport.org/docs/junit5/) | Add the Maven/Gradle plugin |
| `cargo test` (via nextest) | This repo's `allure-adapt` binary — see [`crates/allure-adapt`](crates/allure-adapt) | See below |
| `go test` | Same `allure-adapt` binary, `go` subcommand | See below |

Neither `cargo test` nor `go test` has a first-party Allure adapter. This repo ships a Rust binary, `allure-adapt`, that converts either runner's JSON output into `allure-results/`:

```bash
# One-time build
cargo install --path crates/allure-adapt

# cargo test (via nextest)
NEXTEST_EXPERIMENTAL_LIBTEST_JSON=1 cargo nextest run --message-format libtest-json > out.jsonl
allure-adapt cargo out.jsonl allure-results/

# go test
go test -json ./... > out.jsonl
allure-adapt go out.jsonl allure-results/
```

### 3. Generate an HTML report

```bash
allure-rs generate --results ./allure-results --output ./allure-report
```

### 4. Serve the report on localhost

```bash
allure-rs serve --report ./allure-report --port 8080
```

Open `http://localhost:8080` in your browser.

---

## 🏗 Architecture

A workspace of narrowly-scoped crates that share one data model. Nothing outside the standard Rust toolchain is required to build, run, or produce reports — no JVM, no Python, no bundled webapp.

```text
allure-rs/
├── crates/
│   ├── allure-core/       # TestResult, Label, Plugin — the wire schema every crate shares
│   ├── allure-adapt/      # `allure-adapt` binary: nextest & `go test` JSON → allure-results/
│   ├── allure-generator/  # allure-results/ → self-contained index.html
│   ├── allure-server/     # axum static-file server for the generated report
│   └── allure-cli/        # `allure-rs` binary — `generate` + `serve` subcommands
└── plugins/
    └── allure-plugin-api/ # Plugin implementations (ExamplePlugin lives here)
```

Dependency direction is strictly inward: `cli → {generator, server, core}`, `generator → core`, `adapt → core`, `plugin-api → core`. A rename in `allure_core::TestResult` breaks compilation everywhere it's used — the model cannot silently drift between producer and consumer.

### End-to-end pipeline

```text
  test runner              allure-adapt              allure-rs generate         allure-rs serve
──────────────────  ───▶  ──────────────────  ───▶  ──────────────────  ───▶  ──────────────────
  cargo nextest            converts runner            walks results/,           axum + ServeDir
  go test                  JSON stream to             renders one static        over the
  pytest, jest, ...        allure-results/*.json      index.html                allure-report/
```

For `cargo test` and `go test`, `allure-adapt` is the bridge. For pytest, Jest, JUnit 5, etc., use the [first-party Allure adapter for that runner](#2-produce-a-results-directory) — the downstream `allure-rs generate` step is unchanged.

---

## 📁 Plugin Architecture

Plugins hook into the report generation process to enrich, filter, or transform results before they hit HTML. They implement one trait:

```rust
pub trait Plugin: Send + Sync {
    fn process(&self, results: &mut Vec<TestResult>);
}
```

Minimum working example (adds a tag label to every result):

```rust
use allure_core::{Label, Plugin, TestResult};

pub struct TaggerPlugin;

impl Plugin for TaggerPlugin {
    fn process(&self, results: &mut Vec<TestResult>) {
        for result in results {
            result.labels.push(Label::new("tag", "smoke"));
        }
    }
}
```

Labels are an ordered list of `{name, value}` pairs, not a map — duplicate names are permitted (e.g., multiple `tag` labels per test).

---

## 📝 License

This project is licensed under the [MIT License](./LICENSE).

---

## 🤝 Contributing

We welcome contributions! Feel free to open issues, submit PRs, or suggest improvements. To get started:

```bash
git clone https://github.com/your-org/allure-rs
cd allure-rs
cargo build
```

---

## 📊 Roadmap

* [ ] Dynamic plugin loading
* [ ] Improved HTML templating (Tera, Handlebars)
* [ ] Framework adapters (e.g., Rust, Python, JS)
* [ ] Dockerized CLI and web app

---

## 🚨 Disclaimer

`allure-rs` is not affiliated with the official [Allure](https://github.com/allure-framework/allure2) project. It aims to provide a Rust-native alternative for report generation based on the `allure-results/` structure.

---

## 📅 Maintainers

* [Omar Crosby](https://github.com/ocrosby) — creator & maintainer

---

## 🌍 Links

* Allure2 Reference: [https://github.com/allure-framework/allure2](https://github.com/allure-framework/allure2)
* Rust Lang: [https://www.rust-lang.org](https://www.rust-lang.org)
* Axum Web Framework: [https://github.com/tokio-rs/axum](https://github.com/tokio-rs/axum)
