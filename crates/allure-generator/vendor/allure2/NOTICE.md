# Vendored Allure Report Webapp

The files in this directory (`app.js`, `styles.css`, `favicon.ico`, `plugin/**`)
are extracted verbatim from the `allure-generator-2.29.0.jar` resource
bundle in the [Allure Report](https://github.com/allure-framework/allure2)
project.

Allure Report is Copyright the original authors and licensed under the
Apache License, Version 2.0. See `LICENSE.txt` for the full text.

## Why vendored

`allure-rs` reuses the compiled Allure 2 single-page-app for its report
UI. Rather than depend on a JVM at build/CI time to run `allure generate`,
these static assets are checked in and the pure-Rust `allure-generator`
crate emits the JSON data files the SPA loads at runtime.

## How to update

1. Download the target `allure-VERSION.tgz` from
   <https://github.com/allure-framework/allure2/releases>.
2. Extract `lib/allure-generator-VERSION.jar` and `unzip` it.
3. Copy the following files into this directory, overwriting existing
   ones:
   - `app.js`
   - `app.js.LICENSE.txt` → rename to `LICENSE.txt`
   - `styles.css`
   - `favicon.ico`
4. Regenerate a sample report against a Java `allure` install to see
   whether the `plugin/` subtree (behaviors/packages/screen-diff) has
   changed, and mirror any adds/removes here.
5. Verify the SPA still loads by running `cargo test -p allure-generator`
   and manually pointing a browser at a generated report.

## What is NOT vendored

- The Java `allure-generator` aggregator code — Rust reimplementation
  lives in `crates/allure-generator/src/`.
- Freemarker templates from the jar — the equivalent `index.html` is
  hand-written in `src/index.rs`.
- Google Analytics — deliberately stripped.
