#[allow(dead_code)]
mod common;

use std::{
    fs,
    os::unix::process::{CommandExt, ExitStatusExt},
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use common::{
    PYTEST, PYTHON, RUST, encr, encrypted_fixture, fixture_dir, git, key, read_files, run_captured,
};

#[test]
fn run_cargo_test_restores_the_files() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "run");
    commit_all(&dir);
    let (success, log) = run_captured(
        encr(&dir)
            .arg("run")
            .arg("-i")
            .arg(key("alice.key"))
            .args(["--", "cargo", "test", "--quiet"]),
    );
    assert!(success, "{log}");
    assert_eq!(read_files(&RUST, &dir), encrypted);
    // Cargo makes the untracked files Cargo.lock and target/.
    let status = git(&dir, &["status", "--porcelain", "--untracked-files=no"]);
    assert_eq!(status, "");
    assert!(!dir.join(".git/encryptest/%2F/backup").exists());
}

#[test]
fn run_decrypts_the_data_files() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "run-data");
    let plain = fixture_dir(&RUST).join("data");
    let script = format!(
        "cat data/text.txt && cmp data/binary.bin {}/binary.bin",
        plain.display()
    );
    let (success, log) = run_captured(
        encr(&dir)
            .arg("run")
            .arg("-i")
            .arg(key("alice.key"))
            .args(["--", "sh", "-c", &script]),
    );
    assert!(success, "{log}");
    assert!(log.contains("secret text"), "{log}");
    assert!(log.contains("decrypted ./data/binary.bin"), "{log}");
    assert_eq!(read_files(&RUST, &dir), encrypted);
}

#[test]
fn run_gives_the_files_that_changed_during_the_run() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "run-changed");
    let (success, log) =
        run_captured(encr(&dir).arg("run").arg("-i").arg(key("alice.key")).args([
            "--",
            "sh",
            "-c",
            "echo '// changed' >> src/lib.rs",
        ]));
    assert!(success, "{log}");
    assert!(log.contains("./src/lib.rs changed during the run"), "{log}");
    assert!(!log.contains("integration.rs changed"), "{log}");
    assert_eq!(read_files(&RUST, &dir), encrypted);
}

#[test]
fn run_in_ci_gives_an_error() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "run-ci");
    let (success, log) = run_captured(
        encr(&dir)
            .env("CI", "true")
            .arg("run")
            .arg("-i")
            .arg(key("alice.key"))
            .args(["--", "true"]),
    );
    assert!(!success, "{log}");
    assert!(log.contains("use encr ci"), "{log}");
    assert_eq!(read_files(&RUST, &dir), encrypted);
}

#[cfg(not(target_os = "linux"))]
#[test]
fn run_hardened_gives_an_error_before_it_reads_the_key() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "run-hardened");
    let (success, log) = run_captured(
        encr(&dir)
            .arg("run")
            .arg("--hardened")
            .arg("-i")
            .arg(dir.join("no-such-key"))
            .args(["--", "true"]),
    );
    assert!(!success, "{log}");
    assert!(log.contains("only on Linux"), "{log}");
    assert_eq!(read_files(&RUST, &dir), encrypted);
}

#[test]
fn run_pytest_restores_the_files() {
    let (dir, encrypted) = encrypted_fixture(&PYTHON, "run-pytest");
    let (success, log) = run_captured(
        encr(&dir)
            .arg("run")
            .arg("-i")
            .arg(key("alice.key"))
            .arg("--")
            .args(PYTEST)
            .arg("-q"),
    );
    assert!(success, "{log}");
    assert!(log.contains("decrypted 9 tests"), "{log}");
    assert_eq!(read_files(&PYTHON, &dir), encrypted);
    assert!(!dir.join(".encryptest/run/backup").exists());
}

#[test]
fn encrypted_pytest_tests_pass_without_decryption() {
    let (dir, encrypted) = encrypted_fixture(&PYTHON, "plain-pytest");
    let tests = String::from_utf8_lossy(&encrypted[2]);
    assert!(
        tests.contains("\"\"\"encryptest 1e1 - encrypted test\n"),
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
    assert!(
        lib.contains("/* encryptest 1e1 - encrypted test\n"),
        "{lib}"
    );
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
        .arg(key("alice.key"))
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
    assert!(!dir.join(".encryptest/run/backup").exists());
}

/// Sends the signal only to encr, and not to the command that encr runs.
fn signal_restores_the_files(name: &str, signal: &str, number: i32) {
    let (dir, encrypted) = encrypted_fixture(&RUST, name);
    commit_all(&dir);
    let start = Instant::now();
    let mut child = encr(&dir)
        .arg("run")
        .arg("-i")
        .arg(key("alice.key"))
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
    assert!(!dir.join(".git/encryptest/%2F/backup").exists());
}

#[test]
fn sigterm_restores_the_files() {
    signal_restores_the_files("sigterm", "-TERM", 15);
}

#[test]
fn sighup_restores_the_files() {
    signal_restores_the_files("sighup", "-HUP", 1);
}

fn commit_all(dir: &Path) {
    git(dir, &["init", "--quiet"]);
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "--quiet", "-m", "encrypted"]);
}

/// Runs `git status` with `encr run` and checks that git shows only the decrypted test files and data files.
fn assert_run_shows_only_the_decrypted_files(project_dir: &Path, lock: &Path) {
    let output = encr(project_dir)
        .arg("run")
        .arg("-i")
        .arg(key("alice.key"))
        .args([
            "--",
            "git",
            "status",
            "--porcelain",
            "--untracked-files=all",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let status = String::from_utf8(output.stdout).unwrap();
    let modified = status.lines().filter(|line| line.starts_with(" M "));
    assert_eq!(modified.count(), 4, "{status}");
    assert_eq!(status.lines().count(), 4, "{status}");
    assert!(lock.exists());
    assert_eq!(git(project_dir, &["status", "--porcelain"]), "");
}

#[test]
fn run_in_a_git_worktree_changes_only_the_decrypted_files() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "worktree-main");
    commit_all(&dir);
    let tree = dir.with_file_name(format!("encryptest-{}-worktree", std::process::id()));
    fs::remove_dir_all(&tree).ok();
    git(
        &dir,
        &["worktree", "add", "--quiet", tree.to_str().unwrap()],
    );
    let tree_git_dir = dir.join(".git/worktrees").join(tree.file_name().unwrap());
    assert_run_shows_only_the_decrypted_files(&tree, &tree_git_dir.join("encryptest/%2F/lock"));
    assert_eq!(read_files(&RUST, &tree), encrypted);
}

#[test]
fn run_in_a_subdirectory_of_a_git_repository_changes_only_the_decrypted_files() {
    let (project, encrypted) = encrypted_fixture(&RUST, "subdirectory-project");
    let repo = project.with_file_name(format!("encryptest-{}-repo", std::process::id()));
    fs::remove_dir_all(&repo).ok();
    fs::create_dir(&repo).unwrap();
    let dir = repo.join("a/b");
    fs::create_dir(repo.join("a")).unwrap();
    fs::rename(&project, &dir).unwrap();
    commit_all(&repo);
    assert_run_shows_only_the_decrypted_files(&dir, &repo.join(".git/encryptest/%2Fa%2Fb/lock"));
    assert_eq!(read_files(&RUST, &dir), encrypted);
}

#[test]
fn next_command_restores_the_files_after_sigkill() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "sigkill");
    commit_all(&dir);
    let mut child = encr(&dir)
        .arg("run")
        .arg("-i")
        .arg(key("alice.key"))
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
    let backup = dir.join(".git/encryptest/%2F/backup");
    assert!(backup.exists());
    let (success, log) = run_captured(encr(&dir).arg("status"));
    assert!(success, "{log}");
    assert!(log.contains("restored 4 files from"), "{log}");
    assert_eq!(read_files(&RUST, &dir), encrypted);
    assert_eq!(git(&dir, &["status", "--porcelain"]), "");
    assert!(!backup.exists());
}
