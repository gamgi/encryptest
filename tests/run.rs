use std::{
    fs,
    os::unix::process::{CommandExt, ExitStatusExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const ALICE: &str = "age10zvlwpuft3s9ak5ftzkymsspcgl3pzusmn8xhal4s7sfq60gtcvq2ls8e8";
const PYTEST: [&str; 6] = ["uv", "run", "--no-project", "--with", "pytest", "pytest"];

struct Fixture {
    dir: &'static str,
    files: &'static [&'static str],
}

const RUST: Fixture = Fixture {
    dir: "rust",
    files: &["Cargo.toml", "src/lib.rs", "tests/integration.rs"],
};

const PYTHON: Fixture = Fixture {
    dir: "python",
    files: &["pyproject.toml", "calc.py", "tests/test_calc.py"],
};

fn alice_key() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/keys/alice.key")
}

fn encr(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_encr"));
    command.current_dir(dir);
    command
}

/// Copies the fixture project, encrypts it for alice and gives the bytes of the files.
fn encrypted_fixture(fixture: &Fixture, name: &str) -> (PathBuf, Vec<Vec<u8>>) {
    let dir = std::env::temp_dir().join(format!("encryptest-{}-{name}", std::process::id()));
    fs::remove_dir_all(&dir).ok();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fixture.dir);
    for file in fixture.files {
        fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        fs::copy(source.join(file), dir.join(file)).unwrap();
    }
    let init = ["init", "--name", "alice", "--key", ALICE];
    let (success, log) = run_captured(encr(&dir).args(init));
    assert!(success, "{log}");
    let (success, log) = run_captured(encr(&dir).args(["encrypt", "."]));
    assert!(success, "{log}");
    (dir.clone(), read_files(fixture, &dir))
}

/// Gives the success of the command and its stdout and stderr.
fn run_captured(command: &mut Command) -> (bool, String) {
    let output = command.output().unwrap();
    let log = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    (output.status.success(), log.into_owned())
}

fn read_files(fixture: &Fixture, dir: &Path) -> Vec<Vec<u8>> {
    fixture
        .files
        .iter()
        .map(|file| fs::read(dir.join(file)).unwrap())
        .collect()
}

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
    assert!(!dir.join(".encryptest/backup").exists());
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
    assert!(!dir.join(".encryptest/backup").exists());
}

#[test]
fn encrypted_pytest_tests_pass_without_decryption() {
    let (dir, encrypted) = encrypted_fixture(&PYTHON, "plain-pytest");
    let tests = String::from_utf8_lossy(&encrypted[2]);
    assert!(
        tests.contains("\"\"\"encrv0.1e1 - encrypted test\n"),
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
    assert!(!dir.join(".encryptest/backup").exists());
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
    assert!(!dir.join(".git/encryptest/backup").exists());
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
    assert!(dir.join(".encryptest/backup").exists());
    let (success, log) = run_captured(encr(&dir).arg("status"));
    assert!(success, "{log}");
    assert!(
        log.contains("restored 2 files from .encryptest/backup"),
        "{log}"
    );
    assert_eq!(read_files(&RUST, &dir), encrypted);
    assert!(!dir.join(".encryptest/backup").exists());
}
