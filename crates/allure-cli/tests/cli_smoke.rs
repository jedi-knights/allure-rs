use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_allure-rs"))
}

#[test]
fn help_exits_successfully_and_lists_subcommands() {
    let output = bin().arg("--help").output().expect("run allure-rs --help");
    assert!(
        output.status.success(),
        "expected exit 0, got {:?}\nstderr: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
    );
    let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
    assert!(
        stdout.contains("generate"),
        "missing subcommand in help: {stdout}"
    );
    assert!(
        stdout.contains("serve"),
        "missing subcommand in help: {stdout}"
    );
}

#[test]
fn missing_subcommand_exits_nonzero() {
    let output = bin().output().expect("run allure-rs with no args");
    assert!(
        !output.status.success(),
        "expected non-zero exit with no args"
    );
}
