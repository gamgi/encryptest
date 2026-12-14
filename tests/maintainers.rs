#[allow(dead_code)]
mod common;

use std::{
    fs,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
};

use common::{
    ALICE, Fixture, copy_dir, copy_fixture, encr, encr_ok, key, read_files, run_captured, temp_dir,
};

const TESTS: Fixture = Fixture {
    dir: "rust",
    files: &["src/lib.rs", "tests/integration.rs"],
};
const BOB: &str = "age18xhlkzcsg5m8nvmqq07ffmej3nnr8mr280em2x39fy5up9dguszs2g97lh";
const ADDED_TEST: &str = "#[test]\nfn added() {\n    assert_eq!(1 + 1, 2);\n}\n";

/// Copies the test files of the Rust fixture and makes alice the first maintainer.
fn project_of_alice(name: &str) -> PathBuf {
    let dir = copy_fixture(&TESTS, name);
    encr_ok(&dir, &["init", "--name", "alice", "--key", ALICE]);
    dir
}

fn sync_keys_as_alice(dir: &Path) -> String {
    let log = encr_ok(dir, &["keys", "sync", "-i", &key("alice.key")]);
    encr_ok(dir, &["status", "--check"]);
    log
}

#[test]
fn maintainers_with_different_key_types_decrypt_the_same_tests() {
    let dir = project_of_alice("key-types");
    let plaintext = read_files(&TESTS, &dir);
    encr_ok(
        &dir,
        &[
            "maintainer",
            "add",
            "carol",
            "--key-file",
            &key("carol.key.pub"),
        ],
    );
    encr_ok(
        &dir,
        &[
            "maintainer",
            "add",
            "dave",
            "--key-file",
            &key("dave.key.pub"),
        ],
    );
    encr_ok(&dir, &["encrypt"]);
    sync_keys_as_alice(&dir);
    assert!(
        read_files(&TESTS, &dir)
            .iter()
            .zip(&plaintext)
            .all(|(a, b)| a != b)
    );
    for name in ["alice", "carol", "dave"] {
        let copy = temp_dir(&format!("key-types-{name}"));
        copy_dir(&dir, &copy);
        encr_ok(&copy, &["decrypt", "-i", &key(&format!("{name}.key")), "."]);
        assert_eq!(read_files(&TESTS, &copy), plaintext, "{name}");
    }
}

#[test]
fn each_maintainer_decrypts_all_epochs_after_rotate() {
    let dir = project_of_alice("rotate");
    encr_ok(
        &dir,
        &[
            "maintainer",
            "add",
            "carol",
            "--key-file",
            &key("carol.key.pub"),
        ],
    );
    let plaintext = read_files(&TESTS, &dir);
    encr_ok(&dir, &["encrypt"]);
    sync_keys_as_alice(&dir);

    let log = encr_ok(&dir, &["keys", "rotate"]);
    assert!(log.contains("rotated the project key to e2"), "{log}");
    encr_ok(&dir, &["status", "--check"]);
    fs::write(dir.join("tests/added.rs"), ADDED_TEST).unwrap();
    encr_ok(&dir, &["encrypt", "tests/added.rs"]);
    let encrypted = fs::read_to_string(dir.join("tests/added.rs")).unwrap();
    assert!(
        encrypted.contains("/* encryptest 1e2 - encrypted test\n"),
        "{encrypted}"
    );

    for name in ["alice", "carol"] {
        let copy = temp_dir(&format!("rotate-{name}"));
        copy_dir(&dir, &copy);
        encr_ok(&copy, &["decrypt", "-i", &key(&format!("{name}.key")), "."]);
        assert_eq!(read_files(&TESTS, &copy), plaintext, "{name}");
        let added = fs::read_to_string(copy.join("tests/added.rs")).unwrap();
        assert_eq!(added, ADDED_TEST, "{name}");
    }
}

#[test]
fn removed_maintainer_cannot_decrypt_after_rotation() {
    let dir = project_of_alice("rotation");
    encr_ok(
        &dir,
        &[
            "maintainer",
            "add",
            "carol",
            "--key-file",
            &key("carol.key.pub"),
        ],
    );
    encr_ok(&dir, &["encrypt", "."]);
    sync_keys_as_alice(&dir);

    encr_ok(&dir, &["maintainer", "remove", "carol"]);
    let log = sync_keys_as_alice(&dir);
    assert!(log.contains("rotated the project key to e2"), "{log}");
    let config = fs::read_to_string(dir.join("encryptest.toml")).unwrap();
    assert!(config.contains("epoch = 2"), "{config}");

    fs::write(dir.join("tests/added.rs"), ADDED_TEST).unwrap();
    encr_ok(&dir, &["encrypt", "tests/added.rs"]);
    let encrypted = fs::read_to_string(dir.join("tests/added.rs")).unwrap();
    assert!(
        encrypted.contains("/* encryptest 1e2 - encrypted test\n"),
        "{encrypted}"
    );

    let carol = ["decrypt", "-i", &key("carol.key"), "tests/added.rs"];
    let (success, log) = run_captured(encr(&dir).args(carol));
    assert!(!success, "{log}");
    assert_eq!(
        fs::read_to_string(dir.join("tests/added.rs")).unwrap(),
        encrypted
    );
    encr_ok(
        &dir,
        &["decrypt", "-i", &key("alice.key"), "tests/added.rs"],
    );
    assert_eq!(
        fs::read_to_string(dir.join("tests/added.rs")).unwrap(),
        ADDED_TEST
    );
}

#[test]
fn passphrase_key_without_terminal_gives_an_error() {
    let dir = project_of_alice("no-terminal");
    encr_ok(
        &dir,
        &[
            "maintainer",
            "add",
            "erin",
            "--key-file",
            &key("erin.key.pub"),
        ],
    );
    encr_ok(&dir, &["encrypt", "."]);
    sync_keys_as_alice(&dir);
    let encrypted = read_files(&TESTS, &dir);

    let mut decrypt = encr(&dir);
    decrypt
        .args(["decrypt", "."])
        .env("ENCRYPTEST_IDENTITY", key("erin.key"));
    // A new session has no controlling terminal, so /dev/tty cannot be opened.
    unsafe {
        decrypt.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let (success, log) = run_captured(&mut decrypt);
    assert!(!success, "{log}");
    let error = format!(
        "cannot read the passphrase of key file {}: run the command in a terminal",
        key("erin.key")
    );
    assert!(log.contains(&error), "{log}");
    assert_eq!(read_files(&TESTS, &dir), encrypted);
}

#[test]
fn identity_file_with_two_keys_decrypts_two_projects() {
    let home = temp_dir("two-keys-home");
    let identity = home.join(".config/encryptest/identity");
    fs::create_dir_all(identity.parent().unwrap()).unwrap();
    let alice = fs::read_to_string(key("alice.key")).unwrap();
    let bob = fs::read_to_string(key("bob.key")).unwrap();
    fs::write(&identity, alice + "\n" + &bob).unwrap();
    for (name, public_key) in [("alice", ALICE), ("bob", BOB)] {
        let dir = copy_fixture(&TESTS, &format!("two-keys-{name}"));
        let plaintext = read_files(&TESTS, &dir);
        encr_ok(&dir, &["init", "--name", name, "--key", public_key]);
        encr_ok(&dir, &["encrypt", "."]);
        assert_ne!(read_files(&TESTS, &dir), plaintext);

        let mut decrypt = encr(&dir);
        decrypt
            .args(["decrypt", "."])
            .env("HOME", &home)
            .env_remove("ENCRYPTEST_IDENTITY");
        let (success, log) = run_captured(&mut decrypt);
        assert!(success, "{log}");
        let message = format!("using key file {} ({name})", identity.display());
        assert!(log.contains(&message), "{log}");
        assert_eq!(read_files(&TESTS, &dir), plaintext, "{name}");
    }
}
