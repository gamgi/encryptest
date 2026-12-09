use std::{
    env,
    fs::{self, File, TryLockError},
    io::{self, Read},
    os::unix::process::ExitStatusExt,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

use age::x25519;
use anyhow::{Context, Result, anyhow, bail};
use ignore::WalkBuilder;
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

use crate::{
    cli::command::Output,
    config::{self, Files},
    crypt, files, keys,
    lang::Language,
    paths,
    summary::{self, Outcome},
};

/// Decrypts the tests on disk, runs the command, restores the files and gives the exit code.
pub fn run(cmd: &[String], identity_path: Option<&Path>) -> Result<i32> {
    if is_ci(env::var("CI").ok().as_deref()) {
        bail!("CI is set: in CI, use encr ci");
    }
    let identity_path = keys::identity_path(identity_path)?;
    let project_keys =
        crypt::project_keys(move |epoch| keys::unlock(Path::new("."), epoch, &identity_path));
    with_decrypted_tests(project_keys, true, |_, received| {
        wait(&mut spawn(&mut test_command(cmd))?, received)
    })
}

/// Decrypts the tests on disk with `ENCRYPTEST_KEY`, runs the command, restores the files, shows only a summary and gives the exit code.
pub fn ci(cmd: &[String], trusted: bool, output: Output) -> Result<i32> {
    if !trusted {
        bail!("hardened mode is not available yet: give --trusted");
    }
    if env::var("GITHUB_EVENT_NAME").is_ok_and(|event| event == "pull_request_target") {
        bail!(
            "--trusted is not safe in pull_request_target: the pull request can read the secrets"
        );
    }
    let key = env::var("ENCRYPTEST_KEY").map_err(|_| anyhow!("ENCRYPTEST_KEY is not set"))?;
    let identity = keys::parse_identity(&key).map_err(|e| anyhow!("ENCRYPTEST_KEY: {e}"))?;
    let project_keys = crypt::project_keys(move |epoch| {
        keys::unlock_with(Path::new("."), epoch, &identity, "ENCRYPTEST_KEY")
    });
    let summary = with_decrypted_tests(project_keys, false, |decrypted, received| {
        eprintln!("decrypted {decrypted} tests");
        let (mut reader, writer) = io::pipe()?;
        // The temporary command closes its copies of the writer, so that the read thread gets the end of the output.
        let mut child = spawn(
            ci_test_command(cmd)
                .stdout(writer.try_clone()?)
                .stderr(writer),
        )?;
        // Read in a thread, so that a full pipe does not stop the command while encr waits for it.
        let read = thread::spawn(move || {
            let mut text = Vec::new();
            reader.read_to_end(&mut text).map(|_| text)
        });
        let exit_code = wait(&mut child, received)?;
        let text = read.join().expect("the read thread panicked")?;
        Ok(summary::summarize(
            &String::from_utf8_lossy(&text),
            exit_code,
        ))
    })?;
    match output {
        Output::Aggregated => eprintln!("{}", summary.aggregated()),
        Output::Result => eprintln!("{}", summary.result()),
    }
    Ok(match summary.outcome {
        Outcome::Passed => 0,
        _ => 1,
    })
}

fn is_ci(value: Option<&str>) -> bool {
    value.is_some_and(|value| !value.is_empty() && value != "false")
}

fn test_command(cmd: &[String]) -> Command {
    let mut command = Command::new(&cmd[0]);
    command.args(&cmd[1..]);
    command
}

fn ci_test_command(cmd: &[String]) -> Command {
    let mut command = test_command(cmd);
    for (name, _) in env::vars_os() {
        if name.to_string_lossy().starts_with(paths::ENV_PREFIX) {
            command.env_remove(name);
        }
    }
    command
}

fn spawn(command: &mut Command) -> Result<Child> {
    command
        .spawn()
        .with_context(|| format!("cannot run {}", command.get_program().display()))
}

/// Decrypts the tests on disk, calls `f` with the number of decrypted tests and the received signal, and restores the files.
fn with_decrypted_tests<T>(
    mut project_keys: impl FnMut(u32) -> Result<x25519::Identity>,
    show_files: bool,
    f: impl FnOnce(usize, &AtomicUsize) -> Result<T>,
) -> Result<T> {
    // Encr continues after these signals, so that it restores the files.
    let received = Arc::new(AtomicUsize::new(0));
    let handlers = [SIGINT, SIGTERM, SIGHUP]
        .into_iter()
        .map(|signal| signal_hook::flag::register_usize(signal, received.clone(), signal as usize))
        .collect::<Result<Vec<_>, _>>()?;
    let config = config::load(Path::new(paths::CONFIG_FILE))?;
    let result = with_changed_files(
        Path::new("."),
        &config.files.unwrap_or_default(),
        show_files,
        |language, source| crypt::decrypt_source(language, source, &mut project_keys),
        |decrypted| {
            if received.load(Ordering::Relaxed) != 0 {
                bail!("interrupted");
            }
            f(decrypted, &received)
        },
    );
    for handler in handlers {
        signal_hook::low_level::unregister(handler);
    }
    result
}

/// Waits for the child, sends it the first SIGTERM or SIGHUP that encr receives, and gives its exit code.
pub fn wait(child: &mut Child, received: &AtomicUsize) -> Result<i32> {
    // Do not send SIGINT: on Ctrl-C, the terminal sends SIGINT to the child also.
    let mut forwarded = false;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status
                .code()
                .unwrap_or_else(|| 128 + status.signal().unwrap_or(0)));
        }
        let signal = received.load(Ordering::Relaxed) as i32;
        if !forwarded && (signal == SIGTERM || signal == SIGHUP) {
            unsafe { libc::kill(child.id() as libc::pid_t, signal) };
            forwarded = true;
        }
        thread::sleep(Duration::from_millis(20));
    }
}

/// The name in the backup directory of a backup file that is not complete.
const PARTIAL_FILE: &str = ".partial";

/// Restores the files that a dead `encr run` left in the backup directory.
pub fn restore(project_dir: &Path) -> Result<()> {
    let backup_dir = backup_dir(project_dir)?;
    if !backup_dir.exists() {
        return Ok(());
    }
    match try_lock(&backup_dir)? {
        Some(_lock) => restore_after_dead_run(project_dir, &backup_dir),
        None => Ok(()),
    }
}

/// Saves and changes each file that `change` changes, calls `f` with the number of changes, and then writes the saved files back.
fn with_changed_files<T>(
    project_dir: &Path,
    settings: &Files,
    show_files: bool,
    mut change: impl FnMut(Language, &str) -> Result<(String, usize)>,
    f: impl FnOnce(usize) -> Result<T>,
) -> Result<T> {
    let backup_dir = backup_dir(project_dir)?;
    // The lock prevents a restore by another command while the files are changed.
    let Some(_lock) = try_lock(&backup_dir)? else {
        bail!("another encr run is running in this project");
    };
    restore_after_dead_run(project_dir, &backup_dir)?;
    fs::create_dir_all(&backup_dir)
        .with_context(|| format!("cannot create {}", backup_dir.display()))?;
    let result =
        change_files(project_dir, settings, &backup_dir, show_files, &mut change).and_then(f);
    write_back(project_dir, &backup_dir)?;
    result
}

fn backup_dir(project_dir: &Path) -> Result<PathBuf> {
    Ok(match paths::find_git_repo(project_dir)? {
        Some(repo) => repo
            .git_dir
            .join(paths::GIT_RUN_DIR)
            .join(project_dir_name(&repo.project_path))
            .join("backup"),
        None => project_dir.join(paths::BACKUP_DIR),
    })
}

/// Gives the path in the work tree as one file name, so that the directory of one project is never in the backup directory of a different project.
fn project_dir_name(project_path: &Path) -> String {
    format!("/{}", project_path.display())
        .replace('%', "%25")
        .replace('/', "%2F")
}

/// Locks the lock file next to the backup directory, or gives `None` if another process holds the lock.
fn try_lock(backup_dir: &Path) -> Result<Option<File>> {
    let path = backup_dir.with_file_name("lock");
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    // Outside a git repository, the lock file stays in the project after the run.
    fs::write(dir.join(".gitignore"), "*\n")?;
    let file = File::create(&path).with_context(|| format!("cannot create {}", path.display()))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => {
            Err(e).with_context(|| format!("cannot lock {}", path.display()))
        }
    }
}

/// Call this function only when you hold the lock.
fn restore_after_dead_run(project_dir: &Path, backup_dir: &Path) -> Result<()> {
    if backup_dir.exists() {
        let count = write_back(project_dir, backup_dir)?;
        let shown = backup_dir.strip_prefix(project_dir).unwrap_or(backup_dir);
        eprintln!("restored {count} files from {}", shown.display());
    }
    Ok(())
}

/// Writes the saved files back, deletes the backup directory and gives the number of files.
fn write_back(project_dir: &Path, backup_dir: &Path) -> Result<usize> {
    let mut count = 0;
    for entry in WalkBuilder::new(backup_dir).standard_filters(false).build() {
        let backup = entry?.into_path();
        let relative = backup.strip_prefix(backup_dir)?;
        if !backup.is_file() || relative == Path::new(PARTIAL_FILE) {
            continue;
        }
        // Write instead of copy: on macOS, a copy keeps the old modification time, and then cargo does not build the restored files again.
        let path = project_dir.join(relative);
        fs::read(&backup)
            .and_then(|bytes| fs::write(&path, bytes))
            .with_context(|| format!("cannot restore {}", path.display()))?;
        count += 1;
    }
    fs::remove_dir_all(backup_dir)
        .with_context(|| format!("cannot delete {}", backup_dir.display()))?;
    Ok(count)
}

fn change_files(
    project_dir: &Path,
    settings: &Files,
    backup_dir: &Path,
    show_files: bool,
    change: &mut impl FnMut(Language, &str) -> Result<(String, usize)>,
) -> Result<usize> {
    let mut total = 0;
    for path in files::find(project_dir, &[project_dir.to_path_buf()], settings)? {
        let language = Language::of(&path)?;
        let source =
            fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
        let (changed, count) =
            change(language, &source).with_context(|| path.display().to_string())?;
        if count == 0 {
            continue;
        }
        let relative = path.strip_prefix(project_dir)?;
        let backup = backup_dir.join(relative);
        let partial = backup_dir.join(PARTIAL_FILE);
        fs::create_dir_all(backup.parent().unwrap())?;
        // A restore after SIGKILL must not write an incomplete copy over the file.
        fs::copy(&path, &partial)
            .and_then(|_| fs::rename(&partial, &backup))
            .with_context(|| format!("cannot save {}", path.display()))?;
        fs::write(&path, changed).with_context(|| format!("cannot write {}", path.display()))?;
        if show_files {
            eprintln!("decrypted {count} tests in {}", path.display());
        }
        total += count;
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_project(name: &str, files: &[&str]) -> PathBuf {
        let dir = paths::temp(name);
        fs::remove_dir_all(&dir).ok();
        for file in files {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, format!("secret in {file}")).unwrap();
        }
        dir
    }

    fn reveal(_: Language, source: &str) -> Result<(String, usize)> {
        if source.contains("bad") {
            bail!("cannot decrypt");
        }
        let count = source.matches("secret").count();
        Ok((source.replace("secret", "plain"), count))
    }

    #[test]
    fn is_ci_for_values_that_are_not_empty_and_not_false() {
        for (value, expected) in [
            (None, false),
            (Some(""), false),
            (Some("false"), false),
            (Some("true"), true),
            (Some("1"), true),
            (Some("0"), true),
        ] {
            assert_eq!(is_ci(value), expected, "{value:?}");
        }
    }

    #[test]
    fn restores_the_files_after_the_call() {
        let dir = temp_project("restore", &["a.rs", "src/b.rs", "c.txt"]);
        let during = with_changed_files(&dir, &Files::default(), true, reveal, |decrypted| {
            assert_eq!(decrypted, 2);
            let backup = dir.join(paths::BACKUP_DIR);
            assert_eq!(
                fs::read_to_string(backup.join("src/b.rs"))?,
                "secret in src/b.rs"
            );
            assert!(!backup.join("c.txt").exists());
            let run_dir = dir.join(".encryptest/run");
            assert_eq!(backup, run_dir.join("backup"));
            assert!(run_dir.join("lock").exists());
            assert_eq!(fs::read_to_string(run_dir.join(".gitignore"))?, "*\n");
            fs::read_to_string(dir.join("src/b.rs")).map_err(Into::into)
        });
        assert_eq!(during.unwrap(), "plain in src/b.rs");
        assert_eq!(
            fs::read_to_string(dir.join("src/b.rs")).unwrap(),
            "secret in src/b.rs"
        );
        assert_eq!(
            fs::read_to_string(dir.join("a.rs")).unwrap(),
            "secret in a.rs"
        );
        assert!(!dir.join(paths::BACKUP_DIR).exists());
    }

    /// Runs `with_changed_files` in `project_dir` and checks that the backup of `a.rs` is in `expected_backup_dir`.
    fn assert_backup_dir(project_dir: &Path, expected_backup_dir: &Path) {
        with_changed_files(project_dir, &Files::default(), true, reveal, |_| {
            assert!(expected_backup_dir.join("a.rs").exists());
            assert!(expected_backup_dir.with_file_name("lock").exists());
            assert!(!project_dir.join(paths::BACKUP_DIR).exists());
            Ok(())
        })
        .unwrap();
        assert!(!expected_backup_dir.exists());
    }

    #[test]
    fn uses_the_git_directory() {
        let dir = temp_project("git", &["a.rs"]);
        fs::create_dir(dir.join(".git")).unwrap();
        assert_backup_dir(&dir, &dir.join(".git/encryptest/%2F/backup"));
    }

    #[test]
    fn uses_the_git_directory_from_a_subdirectory() {
        let dir = temp_project("git-subdir", &["sub/a.rs"]);
        fs::create_dir(dir.join(".git")).unwrap();
        assert_backup_dir(&dir.join("sub"), &dir.join(".git/encryptest/%2Fsub/backup"));
    }

    #[test]
    fn uses_the_git_directory_of_a_git_file() {
        let dir = temp_project("git-file", &["tree/a.rs"]);
        let git_dir = dir.join("main/.git/worktrees/tree");
        fs::create_dir_all(&git_dir).unwrap();
        fs::write(
            dir.join("tree/.git"),
            "gitdir: ../main/.git/worktrees/tree\n",
        )
        .unwrap();
        assert_backup_dir(&dir.join("tree"), &git_dir.join("encryptest/%2F/backup"));
    }

    #[test]
    fn gives_each_project_in_a_work_tree_its_own_directory() {
        let dir = temp_project("git-projects", &[]);
        fs::create_dir_all(dir.join(".git")).unwrap();
        let backup_dirs = ["", "backup", "a", "a/b", "a%2Fb"].map(|path| {
            fs::create_dir_all(dir.join(path)).unwrap();
            backup_dir(&dir.join(path)).unwrap()
        });
        for (i, backup) in backup_dirs.iter().enumerate() {
            for (j, other) in backup_dirs.iter().enumerate() {
                assert!(
                    i == j || (backup != other && !other.parent().unwrap().starts_with(backup))
                );
            }
        }
    }

    #[test]
    fn restores_the_files_when_a_change_fails() {
        let dir = temp_project("fail", &["a.rs", "b.rs"]);
        fs::write(dir.join("b.rs"), "bad").unwrap();
        let result = with_changed_files(&dir, &Files::default(), true, reveal, |_| -> Result<()> {
            panic!("called")
        });
        assert!(result.unwrap_err().to_string().ends_with("b.rs"));
        assert_eq!(
            fs::read_to_string(dir.join("a.rs")).unwrap(),
            "secret in a.rs"
        );
        assert!(!dir.join(paths::BACKUP_DIR).exists());
    }

    /// Makes a project with the plaintext and the backup directory that a killed run leaves.
    fn killed_run(name: &str) -> PathBuf {
        let dir = temp_project(name, &[]);
        let backup = dir.join(paths::BACKUP_DIR);
        fs::create_dir_all(backup.join("src")).unwrap();
        fs::write(backup.join("src/a.rs"), "secret").unwrap();
        fs::write(backup.join(PARTIAL_FILE), "secr").unwrap();
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(dir.join("src/a.rs"), "plain").unwrap();
        dir
    }

    #[test]
    fn restores_the_files_of_a_killed_run() {
        let dir = killed_run("killed");
        restore(&dir).unwrap();
        assert_eq!(fs::read_to_string(dir.join("src/a.rs")).unwrap(), "secret");
        assert!(!dir.join(paths::BACKUP_DIR).exists());
    }

    #[test]
    fn does_not_restore_a_partial_backup_file() {
        let dir = killed_run("partial");
        restore(&dir).unwrap();
        assert!(!dir.join(PARTIAL_FILE).exists());
    }

    #[test]
    fn does_not_restore_the_files_of_a_running_run() {
        let dir = killed_run("running");
        let backup = dir.join(paths::BACKUP_DIR);
        let _lock = try_lock(&backup).unwrap().unwrap();
        restore(&dir).unwrap();
        assert_eq!(fs::read_to_string(dir.join("src/a.rs")).unwrap(), "plain");
        assert!(backup.join("src/a.rs").exists());
        let result = with_changed_files(&dir, &Files::default(), true, reveal, |_| -> Result<()> {
            panic!("called")
        });
        assert!(result.unwrap_err().to_string().contains("another encr run"));
    }

    #[test]
    fn run_restores_the_files_of_a_killed_run_first() {
        let dir = killed_run("killed-run");
        with_changed_files(&dir, &Files::default(), true, reveal, |_| {
            assert_eq!(fs::read_to_string(dir.join("src/a.rs"))?, "plain");
            Ok(())
        })
        .unwrap();
        assert_eq!(fs::read_to_string(dir.join("src/a.rs")).unwrap(), "secret");
    }
}
