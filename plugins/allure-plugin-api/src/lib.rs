// plugins/allure-plugin-api/src/lib.rs
use allure_core::{Plugin, TestResult};

pub struct ExamplePlugin;

impl Plugin for ExamplePlugin {
    fn process(&self, results: &mut Vec<TestResult>) {
        for result in results {
            result
                .labels
                .insert("processed_by".to_string(), "ExamplePlugin".to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn empty_result(name: &str) -> TestResult {
        TestResult {
            uuid: format!("uuid-{name}"),
            name: name.to_string(),
            status: "passed".to_string(),
            steps: vec![],
            attachments: vec![],
            labels: HashMap::new(),
            parameters: HashMap::new(),
        }
    }

    #[test]
    fn example_plugin_labels_every_result() {
        let mut results = vec![empty_result("a"), empty_result("b")];
        ExamplePlugin.process(&mut results);
        for r in &results {
            assert_eq!(
                r.labels.get("processed_by"),
                Some(&"ExamplePlugin".to_string()),
            );
        }
    }
}
