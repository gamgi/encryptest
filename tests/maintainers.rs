use std::{
    fs,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};

const ALICE: &str = "age10zvlwpuft3s9ak5ftzkymsspcgl3pzusmn8xhal4s7sfq60gtcvq2ls8e8";
const FILES: [&str; 2] = ["src/lib.rs", "tests/integration.rs"];
const ADDED_TEST: &str = "#[test]\nfn added() {\n    assert_eq!(1 + 1, 2);\n}\n";

fn key(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/keys");
    path.join(name).to_str().unwrap().to_owned()
}

fn encr(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_encr"));
    command.current_dir(dir);
    command
}

/// Gives the success of the command and its stdout and stderr.
fn run_captured(command: &mut Command) -> (bool, String) {
    let output = command.output().unwrap();
    let log = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    (output.status.success(), log.into_owned())
}

fn encr_ok(dir: &Path, args: &[&str]) -> String {
    let (success, log) = run_captured(encr(dir).args(args));
    assert!(success, "encr {args:?}: {log}");
    log
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("encryptest-{}-{name}", std::process::id()));
    fs::remove_dir_all(&dir).ok();
    dir
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

/// Copies the test files of the Rust fixture and makes alice the first maintainer.
fn project_of_alice(name: &str) -> PathBuf {
    let dir = temp_dir(name);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rust");
    for file in FILES {
        fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        fs::copy(fixture.join(file), dir.join(file)).unwrap();
    }
    encr_ok(&dir, &["init", "--name", "alice", "--key", ALICE]);
    dir
}

fn read_files(dir: &Path) -> Vec<Vec<u8>> {
    FILES.map(|file| fs::read(dir.join(file)).unwrap()).to_vec()
}

fn sync_keys_as_alice(dir: &Path) -> String {
    let log = encr_ok(dir, &["keys", "sync", "-i", &key("alice.key")]);
    encr_ok(dir, &["status", "--check"]);
    log
}

#[test]
fn maintainers_with_different_key_types_decrypt_the_same_tests() {
    let dir = project_of_alice("key-types");
    let plaintext = read_files(&dir);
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
    assert!(read_files(&dir).iter().zip(&plaintext).all(|(a, b)| a != b));
    for name in ["alice", "carol", "dave"] {
        let copy = temp_dir(&format!("key-types-{name}"));
        copy_dir(&dir, &copy);
        encr_ok(&copy, &["decrypt", "-i", &key(&format!("{name}.key")), "."]);
        assert_eq!(read_files(&copy), plaintext, "{name}");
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
    let plaintext = read_files(&dir);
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
        assert_eq!(read_files(&copy), plaintext, "{name}");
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
    let encrypted = read_files(&dir);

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
    assert_eq!(read_files(&dir), encrypted);
}
