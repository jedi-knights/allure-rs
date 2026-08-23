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

- `crates/allure-core` — data model (`TestResult`, `Label`, `Parameter`, `StatusDetails`, `TestStep`, `Attachment`) and the `Plugin` trait. Model matches the on-wire Allure schema — `labels: Vec<Label>`, not `HashMap`. Depended on by everything else; has no crate dependencies of its own.
- `crates/allure-generator` — reads `allure-results/*.json` and renders a self-contained HTML report to `output/index.html` (static markup, inline CSS, no JS). Consumes `Plugin` implementations.
- `crates/allure-server` — axum-based static file server (`ServeDir` under `Router::nest_service`).
- `crates/allure-cli` — the `allure-rs` binary. Wires clap subcommands to the generator and server.
- `crates/allure-adapt` — the `allure-adapt` binary. Converts nextest `libtest-json` and `go test -json` streams into `<uuid>-result.json` files matching the Allure schema. Still defines its own output structs in `src/model.rs`; migrating to `allure_core::TestResult` is a straightforward follow-up now that the core schema aligns with the wire format.
- `plugins/allure-plugin-api` — plugin implementations (currently `ExamplePlugin`). Despite the name, this is where plugin code lives, not just interfaces.

Dependency direction is strictly inward: `cli → {generator, server, core}`, `generator → core`, `plugin-api → core`. `allure-adapt` is a leaf crate on the write path — nothing depends on it. Do not add edges that reverse this.

## Non-obvious constraints

- **`axum` is pinned to `0.6`** in the workspace root. `crates/allure-server/src/lib.rs` calls `axum::Server::bind()`, which was removed in `0.7`. Bumping axum requires rewriting the server to use `axum::serve` + `tokio::net::TcpListener`.
- **`plugins/allure-plugin-example/` is intentionally excluded from the workspace members list.** The directory exists but contains no `src/`; adding it back requires creating a manifest and source.
- **The generator's HTML is intentionally minimal** — one static page, no JS, no external assets, no runtime search or timeline. This is a conscious tradeoff to keep the pipeline pure-Rust and JVM-free; matching Allure2's UI would require vendoring its webapp assets and implementing the widget/data aggregation shape it reads at runtime.

## CI workflows

Two workflows in `.github/workflows/`:

- `ci.yaml` — build/test/fmt/clippy on every push to `main` and any `feature/**`, `hotfix/**`, `bugfix/**` branch, and on PRs to `main`. Uses `dtolnay/rust-toolchain@stable` and `Swatinem/rust-cache@v2`.
- `report.yaml` — runs on `main` push only. Fully pure-Rust pipeline: `cargo nextest run --message-format libtest-json` → `allure-adapt cargo` → `allure-rs generate` → GitHub Pages at https://jedi-knights.github.io/allure-rs/. No JVM, no external `allure` CLI.

Both workflows must pass with **zero annotation warnings**. When adding or bumping actions, verify no Node 20 deprecation banner appears in the run summary.

## Publishing to Pages

Pages source is set to **GitHub Actions** in repo settings. The `report.yaml` workflow owns the deploy. Do not push to a `gh-pages` branch — nothing consumes it.
