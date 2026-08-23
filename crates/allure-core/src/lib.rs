use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Parameter {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StatusDetails {
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub trace: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct TestResult {
    pub uuid: String,
    pub name: String,
    #[serde(rename = "fullName", default)]
    pub full_name: String,
    pub status: String,
    #[serde(default)]
    pub stage: String,
    #[serde(default)]
    pub start: u64,
    #[serde(default)]
    pub stop: u64,
    #[serde(default)]
    pub labels: Vec<Label>,
    #[serde(default)]
    pub steps: Vec<TestStep>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    #[serde(default)]
    pub parameters: Vec<Parameter>,
    #[serde(
        rename = "statusDetails",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub status_details: Option<StatusDetails>,
}

impl TestResult {
    /// Look up the value of the first label with the given name, if any.
    pub fn label(&self, name: &str) -> Option<&str> {
        self.labels
            .iter()
            .find(|l| l.name == name)
            .map(|l| l.value.as_str())
    }

    /// Attach status details (used on failed/broken results). Chainable.
    pub fn with_status_details(
        mut self,
        message: impl Into<String>,
        trace: impl Into<String>,
    ) -> Self {
        self.status_details = Some(StatusDetails {
            message: message.into(),
            trace: trace.into(),
        });
        self
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TestStep {
    pub name: String,
    pub status: String,
    pub start: u64,
    pub stop: u64,
    #[serde(default)]
    pub steps: Vec<TestStep>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Attachment {
    pub name: String,
    pub source: String,
    #[serde(rename = "type")]
    pub kind: String,
}

pub trait Plugin: Send + Sync {
    fn process(&self, results: &mut Vec<TestResult>);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_result_survives_json_round_trip() {
        let original = TestResult {
            uuid: "abc-123".to_string(),
            name: "smoke".to_string(),
            full_name: "suite::smoke".to_string(),
            status: "passed".to_string(),
            stage: "finished".to_string(),
            start: 100,
            stop: 150,
            labels: vec![Label::new("suite", "smoke")],
            steps: vec![],
            attachments: vec![],
            parameters: vec![],
            status_details: None,
        };

        let json = serde_json::to_string(&original).expect("serialize");
        let round_tripped: TestResult = serde_json::from_str(&json).expect("deserialize");

        assert_eq!(round_tripped.uuid, "abc-123");
        assert_eq!(round_tripped.name, "smoke");
        assert_eq!(round_tripped.full_name, "suite::smoke");
        assert_eq!(round_tripped.status, "passed");
        assert_eq!(round_tripped.label("suite"), Some("smoke"));
    }

    #[test]
    fn test_result_deserializes_missing_optional_fields() {
        let json = r#"{"uuid":"u","name":"n","status":"passed"}"#;
        let result: TestResult = serde_json::from_str(json).expect("deserialize");
        assert_eq!(result.labels.len(), 0);
        assert_eq!(result.start, 0);
        assert!(result.status_details.is_none());
    }

    #[test]
    fn label_returns_first_matching_value() {
        let result = TestResult {
            uuid: "u".to_string(),
            name: "n".to_string(),
            full_name: String::new(),
            status: "passed".to_string(),
            stage: String::new(),
            start: 0,
            stop: 0,
            labels: vec![
                Label::new("suite", "primary"),
                Label::new("tag", "fast"),
                Label::new("tag", "unit"),
            ],
            steps: vec![],
            attachments: vec![],
            parameters: vec![],
            status_details: None,
        };
        assert_eq!(result.label("suite"), Some("primary"));
        assert_eq!(result.label("tag"), Some("fast"));
        assert_eq!(result.label("missing"), None);
    }
}
