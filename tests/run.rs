use std::{
    fs,
    os::unix::process::{CommandExt, ExitStatusExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::Duration,
};

const ALICE: &str = "age10zvlwpuft3s9ak5ftzkymsspcgl3pzusmn8xhal4s7sfq60gtcvq2ls8e8";
const FILES: [&str; 3] = ["Cargo.toml", "src/lib.rs", "tests/integration.rs"];

fn alice_key() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/keys/alice.key")
}

fn encr(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_encr"));
    command.current_dir(dir);
    command
}

/// Copies the fixture crate, encrypts it for alice and gives the bytes of the files.
fn encrypted_fixture(name: &str) -> (PathBuf, Vec<Vec<u8>>) {
    let dir = std::env::temp_dir().join(format!("encryptest-{}-{name}", std::process::id()));
    fs::remove_dir_all(&dir).ok();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rust");
    for file in FILES {
        fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        fs::copy(fixture.join(file), dir.join(file)).unwrap();
    }
    let init = ["init", "--name", "alice", "--key", ALICE];
    let (success, log) = run_captured(encr(&dir).args(init));
    assert!(success, "{log}");
    let (success, log) = run_captured(encr(&dir).args(["encrypt", "."]));
    assert!(success, "{log}");
    (dir.clone(), read_files(&dir))
}

/// Gives the success of the command and its stdout and stderr.
fn run_captured(command: &mut Command) -> (bool, String) {
    let output = command.output().unwrap();
    let log = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    (output.status.success(), log.into_owned())
}

fn read_files(dir: &Path) -> Vec<Vec<u8>> {
    FILES
        .iter()
        .map(|file| fs::read(dir.join(file)).unwrap())
        .collect()
}

#[test]
fn run_cargo_test_restores_the_files() {
    let (dir, encrypted) = encrypted_fixture("run");
    let (success, log) = run_captured(
        encr(&dir)
            .arg("run")
            .arg("-i")
            .arg(alice_key())
            .args(["--", "cargo", "test", "--quiet"]),
    );
    assert!(success, "{log}");
    assert_eq!(read_files(&dir), encrypted);
    assert!(!dir.join(".encryptest/backup").exists());
}

#[test]
fn encrypted_tests_pass_without_decryption() {
    let (dir, encrypted) = encrypted_fixture("plain-run");
    let lib = String::from_utf8_lossy(&encrypted[1]);
    assert!(lib.contains("/* encrv0.1e1 - encrypted test\n"), "{lib}");
    let (success, log) = run_captured(
        Command::new("cargo")
            .args(["test", "--quiet"])
            .current_dir(&dir),
    );
    assert!(success, "{log}");
}

#[test]
fn ctrl_c_restores_the_files() {
    let (dir, encrypted) = encrypted_fixture("ctrl-c");
    let mut child = encr(&dir)
        .arg("run")
        .arg("-i")
        .arg(alice_key())
        .args(["--", "sleep", "10"])
        .process_group(0)
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    while read_files(&dir) == encrypted {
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
    assert_eq!(read_files(&dir), encrypted);
    assert!(!dir.join(".encryptest/backup").exists());
}
