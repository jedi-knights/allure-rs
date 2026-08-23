use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_allure-adapt"))
}

#[test]
fn cargo_subcommand_writes_one_file_per_test() {
    let dir = tempfile::TempDir::new().expect("tmp");
    let input = dir.path().join("in.jsonl");
    let output = dir.path().join("out");
    std::fs::write(
        &input,
        concat!(
            r#"{"type":"test","event":"ok","name":"a","exec_time":0.01}"#,
            "\n",
            r#"{"type":"test","event":"failed","name":"b","exec_time":0.02,"stdout":"boom"}"#,
        ),
    )
    .expect("write input");

    let status = bin()
        .args(["cargo", input.to_str().unwrap(), output.to_str().unwrap()])
        .status()
        .expect("run");

    assert!(status.success());
    let count = std::fs::read_dir(&output)
        .expect("read out")
        .filter_map(Result::ok)
        .count();
    assert_eq!(count, 2);
}

#[test]
fn go_subcommand_writes_one_file_per_test() {
    let dir = tempfile::TempDir::new().expect("tmp");
    let input = dir.path().join("in.jsonl");
    let output = dir.path().join("out");
    std::fs::write(
        &input,
        concat!(
            r#"{"Action":"run","Package":"p","Test":"T1"}"#,
            "\n",
            r#"{"Action":"pass","Package":"p","Test":"T1","Elapsed":0.001}"#,
        ),
    )
    .expect("write input");

    let status = bin()
        .args(["go", input.to_str().unwrap(), output.to_str().unwrap()])
        .status()
        .expect("run");

    assert!(status.success());
    let count = std::fs::read_dir(&output)
        .expect("read out")
        .filter_map(Result::ok)
        .count();
    assert_eq!(count, 1);
}

#[test]
fn empty_input_writes_no_tests_reported_marker() {
    let dir = tempfile::TempDir::new().expect("tmp");
    let input = dir.path().join("empty.jsonl");
    let output = dir.path().join("out");
    std::fs::write(&input, "").expect("write empty");

    let status = bin()
        .args(["cargo", input.to_str().unwrap(), output.to_str().unwrap()])
        .status()
        .expect("run");

    assert!(status.success());
    let entries: Vec<_> = std::fs::read_dir(&output)
        .expect("read out")
        .filter_map(Result::ok)
        .collect();
    assert_eq!(entries.len(), 1);
    let contents = std::fs::read_to_string(entries[0].path()).expect("read");
    assert!(contents.contains("no_tests_reported"));
}
