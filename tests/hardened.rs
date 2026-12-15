#![cfg(target_os = "linux")]

#[allow(dead_code)]
mod common;

use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

use common::{
    RUST, ci, commit_all, encr, encrypted_fixture, exit_code_and_log, fixture_dir, git, key,
    read_files,
};

const DECRYPTED: &str = "decrypted 10 tests and 2 files\n";

/// Checks that git shows no changes and that the run directory does not exist.
fn assert_no_changes(dir: &Path) {
    assert_eq!(git(dir, &["status", "--porcelain"]), "");
    assert!(!dir.join(".git/encryptest").exists());
}

/// Gives a script that fails if a decrypted file in the sandbox is not the plaintext.
fn compare_plaintext() -> String {
    format!(
        "cmp src/lib.rs {0}/src/lib.rs && cmp data/binary.bin {0}/data/binary.bin",
        fixture_dir(&RUST).display()
    )
}

/// Starts `encr run --hardened` with the script, and waits for the first line of its output.
fn start_run(dir: &Path, script: &str) -> (Child, String) {
    let mut child = encr(dir)
        .args(["run", "--hardened", "-i", &key("alice.key"), "--"])
        .args(["sh", "-c", script])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.as_mut().unwrap())
        .read_line(&mut line)
        .unwrap();
    (child, line)
}

#[test]
fn cargo_test_shows_only_the_summary() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "hardened-cargo");
    commit_all(&dir);
    for event in ["push", "pull_request_target"] {
        let mut command = ci(&dir, &["--hardened", "--", "cargo", "test"]);
        let result = exit_code_and_log(command.env("GITHUB_EVENT_NAME", event));
        let log = format!("{DECRYPTED}tests passed: 0 failed, 9 passed\n");
        assert_eq!(result, (Some(0), log));
        assert_eq!(read_files(&RUST, &dir), encrypted);
        assert_no_changes(&dir);
    }
}

#[test]
fn output_result_shows_only_the_result() {
    let (dir, _) = encrypted_fixture(&RUST, "hardened-result");
    let script = "echo '9 passed in 0.01s'";
    let mut command = ci(&dir, &["--hardened", "--output", "result", "--"]);
    let result = exit_code_and_log(command.args(["sh", "-c", script]));
    assert_eq!(result, (Some(0), format!("{DECRYPTED}tests passed\n")));
}

#[test]
fn files_on_disk_keep_the_ciphertext_during_the_run() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "hardened-disk");
    commit_all(&dir);
    let script = format!("{} && echo decrypted && read line", compare_plaintext());
    let (mut child, line) = start_run(&dir, &script);
    assert_eq!(line, "decrypted\n");
    assert_eq!(read_files(&RUST, &dir), encrypted);
    writeln!(child.stdin.as_mut().unwrap()).unwrap();
    assert!(child.wait().unwrap().success());
    assert_no_changes(&dir);
}

#[test]
fn run_shows_all_the_output_and_gives_the_exit_code() {
    let (dir, _) = encrypted_fixture(&RUST, "hardened-output");
    let mut command = encr(&dir);
    command.args(["run", "--hardened", "-i", &key("alice.key"), "--"]);
    let (code, log) =
        exit_code_and_log(command.args(["sh", "-c", "echo out; echo err >&2; exit 3"]));
    assert_eq!(code, Some(3));
    assert!(log.contains("out\n") && log.contains("err\n"), "{log}");
}

#[test]
fn sigterm_stops_the_sandbox() {
    let (dir, _) = encrypted_fixture(&RUST, "hardened-sigterm");
    let start = Instant::now();
    let (mut child, line) = start_run(&dir, "echo started && sleep 10");
    assert_eq!(line, "started\n");
    let pid = child.id().to_string();
    assert!(
        Command::new("kill")
            .args(["-TERM", &pid])
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(child.wait().unwrap().code(), Some(128 + 15));
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn home_can_be_a_parent_of_the_project_directory() {
    let (dir, _) = encrypted_fixture(&RUST, "hardened-home");
    let script = format!("{} && echo '1 passed in 0.01s'", compare_plaintext());
    let mut command = ci(&dir, &["--hardened", "--", "sh", "-c", &script]);
    let result = exit_code_and_log(command.env("HOME", dir.parent().unwrap()));
    let log = format!("{DECRYPTED}tests passed: 0 failed, 1 passed\n");
    assert_eq!(result, (Some(0), log));
}
