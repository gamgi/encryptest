#[allow(dead_code)]
mod common;

use std::{path::Path, process::Command};

use common::{
    Fixture, PYTHON, RUST, alice_key, copy_fixture, encr, encrypt_fixture, read_files, run_captured,
};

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

fn decrypt_and_encrypt_keep_the_bytes(fixture: &Fixture, name: &str) {
    let dir = copy_fixture(fixture, name);
    git(&dir, &["init", "--quiet"]);
    let encrypted = encrypt_fixture(fixture, &dir);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "--quiet", "-m", "encrypted"]);

    let (success, log) = run_captured(encr(&dir).arg("decrypt").arg("-i").arg(alice_key()));
    assert!(success, "{log}");
    assert_ne!(read_files(fixture, &dir), encrypted);
    let (success, log) = run_captured(encr(&dir).arg("encrypt"));
    assert!(success, "{log}");

    assert_eq!(read_files(fixture, &dir), encrypted);
    assert_eq!(git(&dir, &["status", "--porcelain"]), "");
}

#[test]
fn rust_tests_keep_their_bytes_after_decrypt_and_encrypt() {
    decrypt_and_encrypt_keep_the_bytes(&RUST, "cache-rust");
}

#[test]
fn python_tests_keep_their_bytes_after_decrypt_and_encrypt() {
    decrypt_and_encrypt_keep_the_bytes(&PYTHON, "cache-python");
}
