#[allow(dead_code)]
mod common;

use std::{fs, path::Path, process::Command};

use common::{
    DATA_FILES, PYTEST, PYTHON, RUST, copy_fixture, encr, encrypt_fixture, encrypted_fixture,
    encrypted_fixture_with_data, key, read_data_files, read_files,
};

/// Gives `encr ci` with the key of alice in `ENCRYPTEST_KEY`.
fn ci(dir: &Path, args: &[&str]) -> Command {
    let mut command = encr(dir);
    command
        .env(
            "ENCRYPTEST_KEY",
            fs::read_to_string(key("alice.key")).unwrap(),
        )
        .env_remove("ENCRYPTEST_OUTPUT")
        .arg("ci")
        .args(args);
    command
}

/// Gives the exit code of the command and its stdout and stderr.
fn exit_code_and_log(command: &mut Command) -> (Option<i32>, String) {
    let output = command.output().unwrap();
    let log = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    eprintln!("{log}");
    (output.status.code(), log.into_owned())
}

#[test]
fn cargo_test_shows_only_the_summary() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "ci-cargo");
    let result = exit_code_and_log(&mut ci(&dir, &["--trusted", "--", "cargo", "test"]));
    let log = "decrypted 10 tests and 0 files\ntests passed: 0 failed, 9 passed\n";
    assert_eq!(result, (Some(0), log.into()));
    assert_eq!(read_files(&RUST, &dir), encrypted);
}

#[test]
fn pytest_shows_only_the_summary() {
    let (dir, encrypted) = encrypted_fixture(&PYTHON, "ci-pytest");
    let mut command = ci(&dir, &["--trusted", "--"]);
    let result = exit_code_and_log(command.args(PYTEST));
    // The parametrized test gives two passed tests.
    let log = "decrypted 9 tests and 0 files\ntests passed: 0 failed, 10 passed\n";
    assert_eq!(result, (Some(0), log.into()));
    assert_eq!(read_files(&PYTHON, &dir), encrypted);
}

#[test]
fn summary_gives_the_number_of_data_files() {
    let (dir, encrypted) = encrypted_fixture_with_data(&PYTHON, "ci-data");
    let [(text, _), (binary, plain_binary)] = DATA_FILES;
    fs::write(dir.join("expected.bin"), plain_binary).unwrap();
    let script = format!(
        "grep -qx 'secret text' {text} && cmp -s {binary} expected.bin && echo '1 passed in 0.01s'"
    );
    let result = exit_code_and_log(&mut ci(&dir, &["--trusted", "--", "sh", "-c", &script]));
    let log = "decrypted 9 tests and 2 files\ntests passed: 0 failed, 1 passed\n";
    assert_eq!(result, (Some(0), log.into()));
    assert_eq!(read_data_files(&dir), encrypted);
}

#[test]
fn failed_test_shows_only_the_summary() {
    let dir = copy_fixture(&RUST, "ci-failed");
    let lib = dir.join("src/lib.rs");
    let source = fs::read_to_string(&lib).unwrap();
    let changed = source.replace("assert_eq!(add(2, 2), 4);", "assert_eq!(add(2, 2), 5);");
    assert_ne!(changed, source);
    fs::write(&lib, changed).unwrap();
    let encrypted = encrypt_fixture(&RUST, &dir);
    let result = exit_code_and_log(&mut ci(&dir, &["--trusted", "--", "cargo", "test"]));
    // Cargo does not run the integration tests after a failure in the unit tests.
    let log = "decrypted 10 tests and 0 files\ntests failed: 1 failed, 5 passed\n";
    assert_eq!(result, (Some(1), log.into()));
    assert_eq!(read_files(&RUST, &dir), encrypted);
}

#[test]
fn output_result_shows_only_the_result() {
    let (dir, _) = encrypted_fixture(&PYTHON, "ci-result");
    let summary = ["--", "sh", "-c", "echo '9 passed in 0.01s'"];
    let mut option = ci(&dir, &["--trusted", "--output", "result"]);
    let mut env = ci(&dir, &["--trusted"]);
    env.env("ENCRYPTEST_OUTPUT", "result");
    for command in [&mut option, &mut env] {
        let result = exit_code_and_log(command.args(summary));
        assert_eq!(
            result,
            (
                Some(0),
                "decrypted 9 tests and 0 files\ntests passed\n".into()
            )
        );
    }
}

#[test]
fn two_summaries_give_unknown_result() {
    let (dir, _) = encrypted_fixture(&PYTHON, "ci-unknown");
    let script = "echo '1 passed in 0.01s'; echo '1 passed in 0.01s'";
    let result = exit_code_and_log(&mut ci(&dir, &["--trusted", "--", "sh", "-c", script]));
    assert_eq!(
        result,
        (
            Some(1),
            "decrypted 9 tests and 0 files\nunknown result\n".into()
        )
    );
}

#[test]
fn test_command_gets_no_encryptest_variables() {
    let (dir, _) = encrypted_fixture(&PYTHON, "ci-env");
    let script = "env | grep -q '^ENCRYPTEST_' || echo '1 passed in 0.01s'";
    let mut command = ci(&dir, &["--trusted", "--", "sh", "-c", script]);
    command
        .env("ENCRYPTEST_IDENTITY", key("alice.key"))
        .env("ENCRYPTEST_OUTPUT", "aggregated");
    let result = exit_code_and_log(&mut command);
    assert_eq!(
        result,
        (
            Some(0),
            "decrypted 9 tests and 0 files\ntests passed: 0 failed, 1 passed\n".into()
        )
    );
}

#[test]
fn no_key_gives_an_error() {
    let (dir, encrypted) = encrypted_fixture(&PYTHON, "ci-no-key");
    let mut command = ci(&dir, &["--trusted", "--", "true"]);
    let (code, log) = exit_code_and_log(command.env_remove("ENCRYPTEST_KEY"));
    assert_eq!(code, Some(1));
    assert!(log.contains("ENCRYPTEST_KEY is not set"), "{log}");
    assert_eq!(read_files(&PYTHON, &dir), encrypted);
}

#[test]
fn trusted_in_pull_request_target_gives_an_error() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "ci-pull-request-target");
    let mut command = ci(&dir, &["--trusted", "--", "true"]);
    let (code, log) = exit_code_and_log(command.env("GITHUB_EVENT_NAME", "pull_request_target"));
    assert_eq!(code, Some(1));
    assert!(log.contains("pull_request_target"), "{log}");
    assert_eq!(read_files(&RUST, &dir), encrypted);
}

#[test]
fn no_mode_gives_an_error() {
    let (code, log) = exit_code_and_log(&mut ci(Path::new("."), &["--", "true"]));
    assert_eq!(code, Some(1));
    assert!(log.contains("hardened mode is not available yet"), "{log}");
}
