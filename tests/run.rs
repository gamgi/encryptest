use std::{
    fs,
    os::unix::process::{CommandExt, ExitStatusExt},
    path::{Path, PathBuf},
    process::Command,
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
    assert!(encr(&dir).args(init).status().unwrap().success());
    assert!(
        encr(&dir)
            .args(["encrypt", "."])
            .status()
            .unwrap()
            .success()
    );
    (dir.clone(), read_files(&dir))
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
    let status = encr(&dir)
        .arg("run")
        .arg("-i")
        .arg(alice_key())
        .args(["--", "cargo", "test", "--quiet"])
        .status()
        .unwrap();
    // The encrypted test with `#[should_panic]` passes only after decryption.
    assert!(status.success());
    assert_eq!(read_files(&dir), encrypted);
    assert!(!dir.join(".encryptest/backup").exists());
    let mut without_encr = Command::new("cargo");
    without_encr.args(["test", "--quiet"]).current_dir(&dir);
    assert!(!without_encr.status().unwrap().success());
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
