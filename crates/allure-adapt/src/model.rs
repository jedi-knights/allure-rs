//! Allure result JSON schema — the output shape written to disk.
//!
//! We do not reuse `allure_core::TestResult` because that type models
//! labels as `HashMap<String, String>`, whereas the on-wire Allure
//! schema requires an ordered array of `{name, value}` pairs (with
//! duplicate names permitted). Aligning the domain model with the
//! wire format is a separate concern from this crate.

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Label {
    pub name: String,
    pub value: String,
}

impl Label {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct StatusDetails {
    pub message: String,
    pub trace: String,
}

#[derive(Debug, Serialize)]
pub struct TestResult {
    pub uuid: String,
    pub name: String,
    #[serde(rename = "fullName")]
    pub full_name: String,
    pub status: String,
    pub stage: String,
    pub start: u64,
    pub stop: u64,
    pub labels: Vec<Label>,
    #[serde(rename = "statusDetails", skip_serializing_if = "Option::is_none")]
    pub status_details: Option<StatusDetails>,
    pub steps: Vec<serde_json::Value>,
    pub attachments: Vec<serde_json::Value>,
    pub parameters: Vec<serde_json::Value>,
}

impl TestResult {
    pub fn new(
        name: impl Into<String>,
        full_name: impl Into<String>,
        status: impl Into<String>,
        start: u64,
        stop: u64,
        labels: Vec<Label>,
    ) -> Self {
        Self {
            uuid: uuid::Uuid::new_v4().to_string(),
            name: name.into(),
            full_name: full_name.into(),
            status: status.into(),
            stage: "finished".to_string(),
            start,
            stop,
            labels,
            status_details: None,
            steps: Vec::new(),
            attachments: Vec::new(),
            parameters: Vec::new(),
        }
    }

    pub fn with_status_details(mut self, message: String, trace: String) -> Self {
        self.status_details = Some(StatusDetails { message, trace });
        self
    }
}
