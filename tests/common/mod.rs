use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub const ALICE: &str = "age10zvlwpuft3s9ak5ftzkymsspcgl3pzusmn8xhal4s7sfq60gtcvq2ls8e8";
pub const PYTEST: [&str; 6] = ["uv", "run", "--no-project", "--with", "pytest", "pytest"];

pub struct Fixture {
    pub dir: &'static str,
    pub files: &'static [&'static str],
}

pub const RUST: Fixture = Fixture {
    dir: "rust",
    files: &[
        "Cargo.toml",
        "src/lib.rs",
        "tests/integration.rs",
        "data/text.txt",
        "data/binary.bin",
    ],
};

pub const PYTHON: Fixture = Fixture {
    dir: "python",
    files: &[
        "pyproject.toml",
        "calc.py",
        "tests/test_calc.py",
        "data/text.txt",
        "data/binary.bin",
    ],
};

pub fn key(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/keys");
    path.join(name).to_str().unwrap().to_owned()
}

pub fn encr(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_encr"));
    command
        .current_dir(dir)
        .env_remove("CI")
        .env_remove("GITHUB_EVENT_NAME");
    command
}

/// Gives `encr ci` with the key of alice in `ENCRYPTEST_KEY`.
pub fn ci(dir: &Path, args: &[&str]) -> Command {
    let mut command = encr(dir);
    command
        .env(
            "ENCRYPTEST_KEY",
            fs::read_to_string(key("alice.key")).unwrap(),
        )
        .env_remove("ENCRYPTEST_OUTPUT")
        .arg("ci")
        .args(args);
    command
}

/// Gives the exit code of the command and its stdout and stderr.
pub fn exit_code_and_log(command: &mut Command) -> (Option<i32>, String) {
    let output = command.output().unwrap();
    let log = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    eprintln!("{log}");
    (output.status.code(), log.into_owned())
}

/// Copies the fixture project, encrypts it for alice and gives the bytes of the files.
pub fn encrypted_fixture(fixture: &Fixture, name: &str) -> (PathBuf, Vec<Vec<u8>>) {
    let dir = copy_fixture(fixture, name);
    let encrypted = encrypt_fixture(fixture, &dir);
    (dir, encrypted)
}

pub fn encr_ok(dir: &Path, args: &[&str]) -> String {
    let (success, log) = run_captured(encr(dir).args(args));
    assert!(success, "encr {args:?}: {log}");
    log
}

pub fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("encryptest-{}-{name}", std::process::id()));
    fs::remove_dir_all(&dir).ok();
    dir
}

pub fn copy_dir(from: &Path, to: &Path) {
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

/// Gives the path of the original fixture project.
pub fn fixture_dir(fixture: &Fixture) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fixture.dir)
}

pub fn copy_fixture(fixture: &Fixture, name: &str) -> PathBuf {
    let dir = temp_dir(name);
    let source = fixture_dir(fixture);
    for file in fixture.files {
        fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        fs::copy(source.join(file), dir.join(file)).unwrap();
    }
    dir
}

/// Encrypts the tests and the data files of the copy of the fixture project for alice, and gives the bytes of the files.
pub fn encrypt_fixture(fixture: &Fixture, dir: &Path) -> Vec<Vec<u8>> {
    encr_ok(dir, &["init", "--name", "alice", "--key", ALICE]);
    let config = dir.join("encryptest.toml");
    let text = fs::read_to_string(&config).unwrap() + "\n[data-files]\ninclude = [\"data/\"]\n";
    fs::write(&config, text).unwrap();
    encr_ok(dir, &["encrypt", "."]);
    let encrypted = read_files(fixture, dir);
    for (file, content) in fixture.files.iter().zip(&encrypted) {
        assert_eq!(
            file.starts_with("data/"),
            content.starts_with(b"encryptest ")
        );
    }
    encrypted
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

pub fn commit_all(dir: &Path) {
    git(dir, &["init", "--quiet"]);
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "--quiet", "-m", "encrypted"]);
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
