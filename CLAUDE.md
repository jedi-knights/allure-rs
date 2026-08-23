# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

Build, test, and lint mirror what CI enforces — run them locally before pushing:

```bash
cargo build --workspace --all-targets --release
cargo test --workspace --all-targets
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
```

Run the CLI in-place:

```bash
cargo run -p allure-cli -- generate --results ./allure-results --output ./allure-report
cargo run -p allure-cli -- serve --report ./allure-report --port 8080
```

Single-test invocations:

```bash
cargo test -p <crate-name> <test-name>          # scoped to a crate
cargo test --workspace <substring>              # by name across workspace
```

## Workspace layout

Cargo workspace with `resolver = "2"`; members declared in root `Cargo.toml`. All shared deps (axum, clap, serde, tokio, tower-http, and the internal crates) are pinned in `[workspace.dependencies]` — per-crate `Cargo.toml` files reference them with `{ workspace = true }` rather than repeating versions.

- `crates/allure-core` — data model (`TestResult`, `TestStep`, `Attachment`) and the `Plugin` trait. Depended on by everything else; has no crate dependencies of its own.
- `crates/allure-generator` — reads `allure-results/*.json` and writes HTML. Consumes `Plugin` implementations.
- `crates/allure-server` — axum-based static file server (`ServeDir` under `Router::nest_service`).
- `crates/allure-cli` — the `allure-rs` binary. Wires clap subcommands to the generator and server.
- `crates/allure-adapt` — the `allure-adapt` binary. Converts nextest `libtest-json` and `go test -json` streams into `<uuid>-result.json` files matching the Allure schema. Standalone crate — does not depend on `allure-core` (see the schema-mismatch note under Non-obvious constraints).
- `plugins/allure-plugin-api` — plugin implementations (currently `ExamplePlugin`). Despite the name, this is where plugin code lives, not just interfaces.

Dependency direction is strictly inward: `cli → {generator, server, core}`, `generator → core`, `plugin-api → core`. `allure-adapt` is a leaf crate on the write path — nothing depends on it. Do not add edges that reverse this.

## Non-obvious constraints

- **`axum` is pinned to `0.6`** in the workspace root. `crates/allure-server/src/lib.rs` calls `axum::Server::bind()`, which was removed in `0.7`. Bumping axum requires rewriting the server to use `axum::serve` + `tokio::net::TcpListener`.
- **`plugins/allure-plugin-example/` is intentionally excluded from the workspace members list.** The directory exists but contains no `src/`; adding it back requires creating a manifest and source.
- **The generator currently writes a placeholder** (`<html><body>Report</body></html>`) rather than real HTML. This is scaffolding, not a bug — replacing it means either vendoring the Allure webapp assets and implementing the widget/data aggregation the SPA reads, or shipping a simpler pure-Rust report.
- **`allure-adapt` deliberately does not depend on `allure_core::TestResult`.** The core model represents `labels` as `HashMap<String, String>`; the on-wire Allure schema requires `Vec<{name, value}>` with duplicate names permitted. Aligning the core model with the wire format is a separate future concern — until then, `allure-adapt` defines its own output structs in `src/model.rs`.

## CI workflows

Two workflows in `.github/workflows/`:

- `ci.yaml` — build/test/fmt/clippy on every push to `main` and any `feature/**`, `hotfix/**`, `bugfix/**` branch, and on PRs to `main`. Uses `dtolnay/rust-toolchain@stable` and `Swatinem/rust-cache@v2`.
- `report.yaml` — runs on `main` push only. Executes `cargo nextest run --message-format libtest-json`, converts output to Allure JSON via `cargo run --release -p allure-adapt -- cargo`, generates HTML via the reference Allure CLI (Java, still required for HTML aggregation), and deploys to GitHub Pages at https://jedi-knights.github.io/allure-rs/.

Both workflows must pass with **zero annotation warnings**. When adding or bumping actions, verify no Node 20 deprecation banner appears in the run summary.

## Publishing to Pages

Pages source is set to **GitHub Actions** in repo settings. The `report.yaml` workflow owns the deploy. Do not push to a `gh-pages` branch — nothing consumes it.
