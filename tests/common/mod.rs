use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const ALICE: &str = "age10zvlwpuft3s9ak5ftzkymsspcgl3pzusmn8xhal4s7sfq60gtcvq2ls8e8";
pub const PYTEST: [&str; 6] = ["uv", "run", "--no-project", "--with", "pytest", "pytest"];

pub struct Fixture {
    dir: &'static str,
    files: &'static [&'static str],
}

pub const RUST: Fixture = Fixture {
    dir: "rust",
    files: &["Cargo.toml", "src/lib.rs", "tests/integration.rs"],
};

pub const PYTHON: Fixture = Fixture {
    dir: "python",
    files: &["pyproject.toml", "calc.py", "tests/test_calc.py"],
};

pub fn alice_key() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/keys/alice.key")
}

pub fn encr(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_encr"));
    command
        .current_dir(dir)
        .env_remove("CI")
        .env_remove("GITHUB_EVENT_NAME");
    command
}

/// Copies the fixture project, encrypts it for alice and gives the bytes of the files.
pub fn encrypted_fixture(fixture: &Fixture, name: &str) -> (PathBuf, Vec<Vec<u8>>) {
    let dir = copy_fixture(fixture, name);
    let encrypted = encrypt_fixture(fixture, &dir);
    (dir, encrypted)
}

pub fn copy_fixture(fixture: &Fixture, name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("encryptest-{}-{name}", std::process::id()));
    fs::remove_dir_all(&dir).ok();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fixture.dir);
    for file in fixture.files {
        fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        fs::copy(source.join(file), dir.join(file)).unwrap();
    }
    dir
}

/// Encrypts the copy of the fixture project for alice and gives the bytes of the files.
pub fn encrypt_fixture(fixture: &Fixture, dir: &Path) -> Vec<Vec<u8>> {
    let init = ["init", "--name", "alice", "--key", ALICE];
    let (success, log) = run_captured(encr(dir).args(init));
    assert!(success, "{log}");
    let (success, log) = run_captured(encr(dir).args(["encrypt", "."]));
    assert!(success, "{log}");
    read_files(fixture, dir)
}

/// Gives the success of the command and its stdout and stderr.
pub fn run_captured(command: &mut Command) -> (bool, String) {
    let output = command.output().unwrap();
    let log = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    (output.status.success(), log.into_owned())
}

pub fn read_files(fixture: &Fixture, dir: &Path) -> Vec<Vec<u8>> {
    fixture
        .files
        .iter()
        .map(|file| fs::read(dir.join(file)).unwrap())
        .collect()
}

pub fn git(dir: &Path, args: &[&str]) -> String {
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
