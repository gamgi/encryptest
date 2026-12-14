#[allow(dead_code)]
mod common;

use std::{fs, path::Path};

use common::{
    ALICE, Fixture, PYTHON, RUST, copy_fixture, encr, encr_ok, encrypt_fixture, git, key,
    read_files, run_captured,
};

fn decrypt_and_encrypt_keep_the_bytes(fixture: &Fixture, name: &str) {
    let dir = copy_fixture(fixture, name);
    git(&dir, &["init", "--quiet"]);
    let encrypted = encrypt_fixture(fixture, &dir);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "--quiet", "-m", "encrypted"]);

    let (success, log) = run_captured(encr(&dir).arg("decrypt").arg("-i").arg(key("alice.key")));
    assert!(success, "{log}");
    assert_ne!(read_files(fixture, &dir), encrypted);
    let (success, log) = run_captured(encr(&dir).arg("encrypt"));
    assert!(success, "{log}");

    assert_eq!(read_files(fixture, &dir), encrypted);
    assert_eq!(git(&dir, &["status", "--porcelain"]), "");
}

/// Gives the git arguments that set the diff driver, with or without the key of a maintainer.
fn with_driver(dir: &Path, identity: &str, args: &[&str]) -> Vec<String> {
    let driver = format!(
        "diff.encryptest.textconv=env -u ENCRYPTEST_IDENTITY HOME={} {} textconv {identity}",
        dir.display(),
        env!("CARGO_BIN_EXE_encr")
    );
    ["-c", &driver]
        .iter()
        .chain(args)
        .map(|s| s.to_string())
        .collect()
}

fn git_with_driver(dir: &Path, identity: &str, args: &[&str]) -> String {
    let args = with_driver(dir, identity, args);
    git(dir, &args.iter().map(String::as_str).collect::<Vec<_>>())
}

#[test]
fn git_diff_shows_the_plaintext_of_encrypted_files() {
    let dir = copy_fixture(&RUST, "textconv");
    git(&dir, &["init", "--quiet"]);
    encr_ok(&dir, &["init", "--name", "alice", "--key", ALICE]);
    let config = fs::read_to_string(dir.join("encryptest.toml")).unwrap();
    let config = config + "\n[data-files]\ninclude = [\"*.snap\"]\n";
    fs::write(dir.join("encryptest.toml"), config).unwrap();
    fs::write(
        dir.join(".gitattributes"),
        "*.rs diff=encryptest\n*.snap diff=encryptest\n",
    )
    .unwrap();
    fs::write(dir.join("a.snap"), "old snapshot\n").unwrap();
    encr_ok(&dir, &["encrypt", "."]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "--quiet", "-m", "old"]);

    let alice = format!("-i {}", key("alice.key"));
    encr_ok(&dir, &["decrypt", "-i", &key("alice.key")]);
    let lib = fs::read_to_string(dir.join("src/lib.rs")).unwrap();
    fs::write(
        dir.join("src/lib.rs"),
        lib.replace("add(2, 2), 4", "add(2, 3), 5"),
    )
    .unwrap();
    fs::write(dir.join("a.snap"), "new snapshot\n").unwrap();
    let changes = [
        "-        assert_eq!(add(2, 2), 4);\n+        assert_eq!(add(2, 3), 5);\n",
        "-old snapshot\n+new snapshot\n",
    ];
    let diff = git_with_driver(&dir, &alice, &["diff"]);
    assert!(changes.iter().all(|change| diff.contains(change)), "{diff}");
    assert!(!diff.contains("encryptest 1e1"), "{diff}");

    encr_ok(&dir, &["encrypt", "."]);
    git(&dir, &["commit", "--quiet", "-a", "-m", "new"]);
    let log = git_with_driver(&dir, &alice, &["log", "-p"]);
    assert!(changes.iter().all(|change| log.contains(change)), "{log}");
    assert!(!log.contains("encryptest 1e1"), "{log}");

    let log = git_with_driver(&dir, "", &["log", "-p"]);
    assert!(log.contains("+encryptest 1e1"), "{log}");
    assert!(!log.contains("snapshot"), "{log}");
}

#[test]
fn rust_tests_keep_their_bytes_after_decrypt_and_encrypt() {
    decrypt_and_encrypt_keep_the_bytes(&RUST, "cache-rust");
}

#[test]
fn python_tests_keep_their_bytes_after_decrypt_and_encrypt() {
    decrypt_and_encrypt_keep_the_bytes(&PYTHON, "cache-python");
}
