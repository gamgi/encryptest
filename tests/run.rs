mod common;

use std::{
    os::unix::process::{CommandExt, ExitStatusExt},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use common::{PYTEST, PYTHON, RUST, alice_key, encr, encrypted_fixture, read_files, run_captured};

#[test]
fn run_cargo_test_restores_the_files() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "run");
    let (success, log) = run_captured(
        encr(&dir)
            .arg("run")
            .arg("-i")
            .arg(alice_key())
            .args(["--", "cargo", "test", "--quiet"]),
    );
    assert!(success, "{log}");
    assert_eq!(read_files(&RUST, &dir), encrypted);
    assert!(!dir.join(".encryptest/run/backup").exists());
}

#[test]
fn run_in_ci_gives_an_error() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "run-ci");
    let (success, log) = run_captured(
        encr(&dir)
            .env("CI", "true")
            .arg("run")
            .arg("-i")
            .arg(alice_key())
            .args(["--", "true"]),
    );
    assert!(!success, "{log}");
    assert!(log.contains("use encr ci"), "{log}");
    assert_eq!(read_files(&RUST, &dir), encrypted);
}

#[test]
fn run_pytest_restores_the_files() {
    let (dir, encrypted) = encrypted_fixture(&PYTHON, "run-pytest");
    let (success, log) = run_captured(
        encr(&dir)
            .arg("run")
            .arg("-i")
            .arg(alice_key())
            .arg("--")
            .args(PYTEST)
            .arg("-q"),
    );
    assert!(success, "{log}");
    assert!(log.contains("decrypted 9 tests"), "{log}");
    assert_eq!(read_files(&PYTHON, &dir), encrypted);
    assert!(!dir.join(".encryptest/run/backup").exists());
}

#[test]
fn encrypted_pytest_tests_pass_without_decryption() {
    let (dir, encrypted) = encrypted_fixture(&PYTHON, "plain-pytest");
    let tests = String::from_utf8_lossy(&encrypted[2]);
    assert!(
        tests.contains("\"\"\"encryptest 1e1 - encrypted test\n"),
        "{tests}"
    );
    let (success, log) = run_captured(
        Command::new(PYTEST[0])
            .args(&PYTEST[1..])
            .arg("-q")
            .current_dir(&dir),
    );
    assert!(success, "{log}");
}

#[test]
fn encrypted_tests_pass_without_decryption() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "plain-run");
    let lib = String::from_utf8_lossy(&encrypted[1]);
    assert!(
        lib.contains("/* encryptest 1e1 - encrypted test\n"),
        "{lib}"
    );
    let (success, log) = run_captured(
        Command::new("cargo")
            .args(["test", "--quiet"])
            .current_dir(&dir),
    );
    assert!(success, "{log}");
}

#[test]
fn ctrl_c_restores_the_files() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "ctrl-c");
    let mut child = encr(&dir)
        .arg("run")
        .arg("-i")
        .arg(alice_key())
        .args(["--", "sleep", "10"])
        .process_group(0)
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    while read_files(&RUST, &dir) == encrypted {
        thread::sleep(Duration::from_millis(10));
    }
    thread::sleep(Duration::from_millis(200));
    // The terminal sends SIGINT to all the processes in the foreground process group.
    let group = format!("-{}", child.id());
    assert!(
        Command::new("kill")
            .args(["-INT", "--", &group])
            .status()
            .unwrap()
            .success()
    );
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(128 + 2), "{:?}", status.signal());
    assert_eq!(read_files(&RUST, &dir), encrypted);
    assert!(!dir.join(".encryptest/run/backup").exists());
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// Sends the signal only to encr, and not to the command that encr runs.
fn signal_restores_the_files(name: &str, signal: &str, number: i32) {
    let (dir, encrypted) = encrypted_fixture(&RUST, name);
    git(&dir, &["init", "--quiet"]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "--quiet", "-m", "encrypted"]);
    let start = Instant::now();
    let mut child = encr(&dir)
        .arg("run")
        .arg("-i")
        .arg(alice_key())
        .args(["--", "sleep", "10"])
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    while read_files(&RUST, &dir) == encrypted {
        thread::sleep(Duration::from_millis(10));
    }
    thread::sleep(Duration::from_millis(200));
    let pid = child.id().to_string();
    assert!(
        Command::new("kill")
            .args([signal, &pid])
            .status()
            .unwrap()
            .success()
    );
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(128 + number), "{:?}", status.signal());
    assert!(start.elapsed() < Duration::from_secs(10));
    assert_eq!(read_files(&RUST, &dir), encrypted);
    assert_eq!(git(&dir, &["status", "--porcelain"]), "");
    assert!(!dir.join(".git/encryptest/%2F/backup").exists());
}

#[test]
fn sigterm_restores_the_files() {
    signal_restores_the_files("sigterm", "-TERM", 15);
}

#[test]
fn sighup_restores_the_files() {
    signal_restores_the_files("sighup", "-HUP", 1);
}

#[test]
fn next_command_restores_the_files_after_sigkill() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "sigkill");
    let mut child = encr(&dir)
        .arg("run")
        .arg("-i")
        .arg(alice_key())
        .args(["--", "sleep", "10"])
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    while read_files(&RUST, &dir) == encrypted {
        thread::sleep(Duration::from_millis(10));
    }
    thread::sleep(Duration::from_millis(200));
    child.kill().unwrap();
    child.wait().unwrap();
    assert_ne!(read_files(&RUST, &dir), encrypted);
    assert!(dir.join(".encryptest/run/backup").exists());
    let (success, log) = run_captured(encr(&dir).arg("status"));
    assert!(success, "{log}");
    assert!(
        log.contains("restored 2 files from .encryptest/run/backup"),
        "{log}"
    );
    assert_eq!(read_files(&RUST, &dir), encrypted);
    assert!(!dir.join(".encryptest/run/backup").exists());
}
