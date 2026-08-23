// crates/allure-core/src/lib.rs
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Serialize, Deserialize)]
pub struct TestResult {
    pub uuid: String,
    pub name: String,
    pub status: String,
    pub steps: Vec<TestStep>,
    pub attachments: Vec<Attachment>,
    pub labels: HashMap<String, String>,
    pub parameters: HashMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TestStep {
    pub name: String,
    pub status: String,
    pub start: u64,
    pub stop: u64,
    pub steps: Vec<TestStep>,
    pub attachments: Vec<Attachment>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Attachment {
    pub name: String,
    pub source: String,
    pub r#type: String,
}

pub trait Plugin: Send + Sync {
    fn process(&self, results: &mut Vec<TestResult>);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_result_survives_json_round_trip() {
        let mut labels = HashMap::new();
        labels.insert("suite".to_string(), "smoke".to_string());

        let original = TestResult {
            uuid: "abc-123".to_string(),
            name: "smoke".to_string(),
            status: "passed".to_string(),
            steps: vec![],
            attachments: vec![],
            labels,
            parameters: HashMap::new(),
        };

        let json = serde_json::to_string(&original).expect("serialize");
        let round_tripped: TestResult = serde_json::from_str(&json).expect("deserialize");

        assert_eq!(round_tripped.uuid, "abc-123");
        assert_eq!(round_tripped.name, "smoke");
        assert_eq!(round_tripped.status, "passed");
        assert_eq!(
            round_tripped.labels.get("suite"),
            Some(&"smoke".to_string())
        );
    }
}
