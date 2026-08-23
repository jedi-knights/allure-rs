use allure_core::{Label, Plugin, TestResult};

pub struct ExamplePlugin;

impl Plugin for ExamplePlugin {
    fn process(&self, results: &mut Vec<TestResult>) {
        for result in results {
            result
                .labels
                .push(Label::new("processed_by", "ExamplePlugin"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_result(name: &str) -> TestResult {
        TestResult {
            uuid: format!("uuid-{name}"),
            name: name.to_string(),
            full_name: name.to_string(),
            status: "passed".to_string(),
            stage: "finished".to_string(),
            start: 0,
            stop: 0,
            labels: vec![],
            steps: vec![],
            attachments: vec![],
            parameters: vec![],
            status_details: None,
        }
    }

    #[test]
    fn example_plugin_labels_every_result() {
        let mut results = vec![empty_result("a"), empty_result("b")];
        ExamplePlugin.process(&mut results);
        for r in &results {
            assert_eq!(r.label("processed_by"), Some("ExamplePlugin"));
        }
    }
}
