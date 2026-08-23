//! Converts test-runner output into Allure result JSON files.
//!
//! Handles two runners today: cargo-nextest (via `libtest-json`) and
//! `go test -json`. Both feed the same downstream Allure schema:
//! <https://allurereport.org/docs/how-it-works-test-result-file/>.

pub mod cargo;
pub mod go;
pub mod model;
pub mod writer;
