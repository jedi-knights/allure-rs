//! Converts test-runner output into Allure result JSON files.
//!
//! Handles two runners today: cargo-nextest (via `libtest-json`) and
//! `go test -json`. Both feed the same downstream Allure schema; the
//! `TestResult` type comes from `allure_core` — this crate defines only
//! the parser and writer.

pub mod cargo;
pub mod go;
pub mod writer;
