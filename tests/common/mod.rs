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
    files: &["Cargo.toml", "src/lib.rs", "tests/integration.rs"],
};

pub const PYTHON: Fixture = Fixture {
    dir: "python",
    files: &["pyproject.toml", "calc.py", "tests/test_calc.py"],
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

/// Copies the fixture project, encrypts it for alice and gives the bytes of the files.
pub fn encrypted_fixture(fixture: &Fixture, name: &str) -> (PathBuf, Vec<Vec<u8>>) {
    let dir = copy_fixture(fixture, name);
    let encrypted = encrypt_fixture(fixture, &dir);
    (dir, encrypted)
}

pub const DATA_FILES: [(&str, &[u8]); 2] = [
    ("data/text.txt", b"secret text\n"),
    ("data/binary.bin", &[0, 159, 146, 150, 255]),
];

/// Copies the fixture project, adds the data files, encrypts it for alice and gives the bytes of the data files.
pub fn encrypted_fixture_with_data(fixture: &Fixture, name: &str) -> (PathBuf, Vec<Vec<u8>>) {
    let dir = copy_fixture(fixture, name);
    fs::create_dir(dir.join("data")).unwrap();
    for (file, content) in DATA_FILES {
        fs::write(dir.join(file), content).unwrap();
    }
    encr_ok(&dir, &["init", "--name", "alice", "--key", ALICE]);
    let config = dir.join("encryptest.toml");
    let text = fs::read_to_string(&config).unwrap() + "\n[data-files]\ninclude = [\"data/**\"]\n";
    fs::write(&config, text).unwrap();
    encr_ok(&dir, &["encrypt", "."]);
    let encrypted = read_data_files(&dir);
    assert!(
        encrypted
            .iter()
            .all(|content| content.starts_with(b"encryptest "))
    );
    (dir, encrypted)
}

pub fn read_data_files(dir: &Path) -> Vec<Vec<u8>> {
    DATA_FILES
        .iter()
        .map(|(file, _)| fs::read(dir.join(file)).unwrap())
        .collect()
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

pub fn copy_fixture(fixture: &Fixture, name: &str) -> PathBuf {
    let dir = temp_dir(name);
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
    encr_ok(dir, &["init", "--name", "alice", "--key", ALICE]);
    encr_ok(dir, &["encrypt", "."]);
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
