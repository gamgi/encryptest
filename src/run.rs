use std::{
    env,
    fs::{self, File, TryLockError},
    io::{self, Read},
    os::unix::process::ExitStatusExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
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
    cli::command::{Network, Output, SandboxOptions},
    config::{self, DataFiles, Files},
    crypt::{self, Changed},
    files::{self, Kind},
    keys, paths,
    summary::{self, Outcome},
};

#[cfg(target_os = "linux")]
use crate::sandbox;

/// The test command, and where encr decrypts the tests and starts the test command.
enum Mode {
    /// On disk, without a sandbox.
    Trusted(Command),
    /// In memory, in a sandbox that hides the personal key file.
    #[cfg(target_os = "linux")]
    Hardened(Vec<String>, SandboxOptions, Option<PathBuf>),
}

/// Starts the test command with the given stdout and stderr.
type Start<'a> = Box<dyn FnOnce(Stdio, Stdio) -> Result<Child> + 'a>;

/// Decrypts the tests, runs the command, restores the files and gives the exit code.
/// Uses hardened mode if it gets the sandbox options.
pub fn run(
    cmd: &[String],
    hardened: Option<SandboxOptions>,
    identity_path: Option<&Path>,
) -> Result<i32> {
    if is_ci(env::var("CI").ok().as_deref()) {
        bail!("CI is set: in CI, use encr ci");
    }
    let identity_path = keys::identity_path(identity_path)?;
    let mode = match hardened {
        Some(options) => hardened_mode(cmd, options, Some(identity_path.clone()))?,
        None => Mode::Trusted(test_command(cmd)),
    };
    let project_keys = crypt::project_keys(keys::unlocker(".".into(), identity_path));
    with_decrypted_tests(mode, project_keys, true, |_, _, start, received| {
        wait(&mut start(Stdio::inherit(), Stdio::inherit())?, received)
    })
}

/// Decrypts the tests with `ENCRYPTEST_KEY`, runs the command, restores the files, shows only a summary and gives the exit code.
/// Uses hardened mode if it gets the sandbox options.
pub fn ci(cmd: &[String], hardened: Option<SandboxOptions>, output: Output) -> Result<i32> {
    let pull_request_target =
        env::var("GITHUB_EVENT_NAME").is_ok_and(|event| event == "pull_request_target");
    let mode = match hardened {
        Some(options) if pull_request_target && options.network == Network::Allow => bail!(
            "--network allow is not safe in pull_request_target: the pull request can send the decrypted tests to the internet"
        ),
        Some(options) => {
            let mode = hardened_mode(cmd, options, None)?;
            check_no_credentials(Path::new("."))?;
            mode
        }
        None if pull_request_target => bail!(
            "--trusted is not safe in pull_request_target: the pull request can read the secrets"
        ),
        None => Mode::Trusted(ci_test_command(cmd)),
    };
    let key = env::var("ENCRYPTEST_KEY").map_err(|_| anyhow!("ENCRYPTEST_KEY is not set"))?;
    let identity = keys::parse_identity(&key).map_err(|e| anyhow!("ENCRYPTEST_KEY: {e}"))?;
    let project_keys = crypt::project_keys(move |epoch| {
        keys::unlock_with(Path::new("."), epoch, &identity, "ENCRYPTEST_KEY")
    });
    let summary = with_decrypted_tests(
        mode,
        project_keys,
        false,
        |tests, files, start, received| {
            eprintln!("decrypted {tests} tests and {files} files");
            let (mut reader, writer) = io::pipe()?;
            // Start drops the command and its copies of the writer, so that the read thread gets the end of the output.
            let mut child = start(writer.try_clone()?.into(), writer.into())?;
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
        },
    )?;
    match output {
        Output::Aggregated => eprintln!("{}", summary.aggregated()),
        Output::Result => eprintln!("{}", summary.result()),
    }
    Ok(match summary.outcome {
        Outcome::Passed => 0,
        _ => 1,
    })
}

#[cfg(target_os = "linux")]
fn hardened_mode(
    cmd: &[String],
    options: SandboxOptions,
    key_file: Option<PathBuf>,
) -> Result<Mode> {
    sandbox::check_available()?;
    Ok(Mode::Hardened(cmd.to_vec(), options, key_file))
}

#[cfg(not(target_os = "linux"))]
fn hardened_mode(_: &[String], _: SandboxOptions, _: Option<PathBuf>) -> Result<Mode> {
    bail!(
        "hardened mode is available only on Linux: on this system, use --trusted, but only for trusted code"
    )
}

/// Stops with an error if `actions/checkout` saved its credentials, because the code under test can read them.
fn check_no_credentials(project_dir: &Path) -> Result<()> {
    let Some(repo) = paths::find_git_repo(project_dir)? else {
        return Ok(());
    };
    let path = repo.git_dir.join("config");
    let config = match fs::read(&path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        result => result.with_context(|| format!("cannot read {}", path.display()))?,
    };
    if has_credentials(&String::from_utf8_lossy(&config)) {
        bail!(
            "{} shows that actions/checkout saved its credentials, and the code under test can read them: set persist-credentials: false in actions/checkout",
            path.display()
        );
    }
    Ok(())
}

/// Finds the token of old versions, the path of the token file of new versions, and the path of the SSH key.
fn has_credentials(git_config: &str) -> bool {
    ["extraheader", "git-credentials-", "$RUNNER_TEMP"]
        .iter()
        .any(|text| git_config.contains(text))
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

/// Decrypts the tests and the data files, calls `f` with the number of decrypted tests and data files, the start of the test command and the received signal, and restores the files.
fn with_decrypted_tests<T>(
    mode: Mode,
    mut project_keys: impl FnMut(u32) -> Result<x25519::Identity>,
    show_files: bool,
    f: impl FnOnce(usize, usize, Start, &AtomicUsize) -> Result<T>,
) -> Result<T> {
    // Encr continues after these signals, so that it restores the files and the sandbox stops.
    let received = Arc::new(AtomicUsize::new(0));
    let handlers = [SIGINT, SIGTERM, SIGHUP]
        .into_iter()
        .map(|signal| signal_hook::flag::register_usize(signal, received.clone(), signal as usize))
        .collect::<Result<Vec<_>, _>>()?;
    let config = config::load(Path::new(paths::CONFIG_FILE))?;
    let test_files = config.test_files.unwrap_or_default();
    let data_files = config.data_files.unwrap_or_default();
    let decrypt = |path: &Path, kind, content: &[u8]| {
        crypt::decrypt_file(path, kind, content, &mut project_keys, &mut Vec::new())
    };
    let check_received = || match received.load(Ordering::Relaxed) {
        0 => Ok(()),
        _ => Err(anyhow!("interrupted")),
    };
    let result = match mode {
        Mode::Trusted(mut command) => with_changed_files(
            Path::new("."),
            &test_files,
            &data_files,
            show_files,
            decrypt,
            |tests, files| {
                check_received()?;
                let start = move |stdout, stderr| spawn(command.stdout(stdout).stderr(stderr));
                f(tests, files, Box::new(start), &received)
            },
        ),
        #[cfg(target_os = "linux")]
        Mode::Hardened(cmd, options, key_file) => (|| {
            let project_dir = Path::new(".");
            let dirs = sandbox::Dirs::new(project_dir, key_file.as_deref())?;
            let setup = match &options.setup {
                Some(command) => Some(run_setup(command, &dirs, &received)?),
                None => None,
            };
            check_received()?;
            let decrypted = decrypt_in_memory(project_dir, &test_files, &data_files, decrypt)?;
            check_received()?;
            let files = &decrypted.files;
            let start = |stdout, stderr| {
                sandbox::spawn(
                    &cmd,
                    &dirs,
                    files,
                    options.network,
                    setup.as_ref(),
                    stdout,
                    stderr,
                )
            };
            f(
                decrypted.tests,
                decrypted.data_files,
                Box::new(start),
                &received,
            )
        })(),
    };
    for handler in handlers {
        signal_hook::low_level::unregister(handler);
    }
    result
}

/// Runs the setup command in a sandbox without plaintext, and gives the files that it wrote.
#[cfg(target_os = "linux")]
fn run_setup(
    command: &str,
    dirs: &sandbox::Dirs,
    received: &AtomicUsize,
) -> Result<sandbox::SetupLayers> {
    let layers = sandbox::SetupLayers::new(dirs)?;
    let exit_code = wait(&mut sandbox::spawn_setup(command, dirs, &layers)?, received)?;
    if exit_code != 0 {
        bail!("the setup command stopped with exit code {exit_code}: the tests did not run");
    }
    Ok(layers)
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

/// Saves and changes each file that `change` changes, calls `f` with the number of changed tests and data files, and then writes the saved files back.
fn with_changed_files<T>(
    project_dir: &Path,
    test_files: &Files,
    data_files: &DataFiles,
    show_files: bool,
    mut change: impl FnMut(&Path, Kind, &[u8]) -> Result<Option<Changed>>,
    f: impl FnOnce(usize, usize) -> Result<T>,
) -> Result<T> {
    let backup_dir = backup_dir(project_dir)?;
    // The lock prevents a restore by another command while the files are changed.
    let Some(_lock) = try_lock(&backup_dir)? else {
        bail!("another encr run is running in this project");
    };
    restore_after_dead_run(project_dir, &backup_dir)?;
    fs::create_dir_all(&backup_dir)
        .with_context(|| format!("cannot create {}", backup_dir.display()))?;
    let result = change_files(
        project_dir,
        test_files,
        data_files,
        &backup_dir,
        show_files,
        &mut change,
    )
    .and_then(|decrypted| {
        let result = f(decrypted.tests, decrypted.data_files);
        if show_files {
            show_changed_files(&decrypted.files);
        }
        result
    });
    write_back(project_dir, &backup_dir)?;
    result
}

fn backup_dir(project_dir: &Path) -> Result<PathBuf> {
    Ok(paths::run_dir(project_dir)?.join("backup"))
}

/// Locks the lock file next to the backup directory, or gives `None` if another process holds the lock.
fn try_lock(backup_dir: &Path) -> Result<Option<File>> {
    let path = backup_dir.with_file_name("lock");
    paths::create_run_dir(path.parent().unwrap())?;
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
            .with_context(|| {
                format!(
                    "cannot restore {}: fix the cause, then run encr status to restore the files",
                    path.display()
                )
            })?;
        count += 1;
    }
    fs::remove_dir_all(backup_dir)
        .with_context(|| format!("cannot delete {}", backup_dir.display()))?;
    Ok(count)
}

/// Shows each file that does not have the hash that encr wrote.
fn show_changed_files(written: &[(PathBuf, String)]) {
    for (path, hash) in written {
        if !fs::read(path).is_ok_and(|content| crypt::hash(&content) == *hash) {
            eprintln!(
                "{} changed during the run: the restore removes the change",
                path.display()
            );
        }
    }
}

/// The number of decrypted tests and data files, and one item for each decrypted file.
struct Decrypted<T> {
    tests: usize,
    data_files: usize,
    files: Vec<T>,
}

/// Decrypts the tests and the data files in memory, and does not change the files on disk.
#[cfg(any(test, target_os = "linux"))]
fn decrypt_in_memory(
    project_dir: &Path,
    test_files: &Files,
    data_files: &DataFiles,
    mut change: impl FnMut(&Path, Kind, &[u8]) -> Result<Option<Changed>>,
) -> Result<Decrypted<(PathBuf, Vec<u8>)>> {
    decrypt_files(
        project_dir,
        test_files,
        data_files,
        &mut change,
        |path, plaintext, _| Ok((path.strip_prefix(project_dir)?.to_path_buf(), plaintext)),
    )
}

/// Writes each decrypted file and keeps a backup, and gives the path and the hash of each written file.
fn change_files(
    project_dir: &Path,
    test_files: &Files,
    data_files: &DataFiles,
    backup_dir: &Path,
    show_files: bool,
    change: &mut impl FnMut(&Path, Kind, &[u8]) -> Result<Option<Changed>>,
) -> Result<Decrypted<(PathBuf, String)>> {
    decrypt_files(
        project_dir,
        test_files,
        data_files,
        change,
        |path, changed, message| {
            let backup = backup_dir.join(path.strip_prefix(project_dir)?);
            let partial = backup_dir.join(PARTIAL_FILE);
            fs::create_dir_all(backup.parent().unwrap())?;
            // A restore after SIGKILL must not write an incomplete copy over the file.
            fs::copy(path, &partial)
                .and_then(|_| fs::rename(&partial, &backup))
                .with_context(|| format!("cannot save {}", path.display()))?;
            fs::write(path, &changed)
                .with_context(|| format!("cannot write {}", path.display()))?;
            if show_files {
                eprintln!("decrypted {message}");
            }
            Ok((path.to_path_buf(), crypt::hash(&changed)))
        },
    )
}

/// Calls `keep` with the path, the decrypted content and a message for each file that `change` decrypts.
fn decrypt_files<T>(
    project_dir: &Path,
    test_files: &Files,
    data_files: &DataFiles,
    change: &mut impl FnMut(&Path, Kind, &[u8]) -> Result<Option<Changed>>,
    mut keep: impl FnMut(&Path, Vec<u8>, String) -> Result<T>,
) -> Result<Decrypted<T>> {
    let mut decrypted = Decrypted {
        tests: 0,
        data_files: 0,
        files: Vec::new(),
    };
    let all = [project_dir.to_path_buf()];
    for (path, kind) in files::find(project_dir, &all, test_files, data_files)? {
        let content = fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
        let (changed, message) =
            match change(&path, kind, &content).with_context(|| path.display().to_string())? {
                Some(Changed::Tests(source, count)) if count > 0 => {
                    decrypted.tests += count;
                    (
                        source.into_bytes(),
                        format!("{count} tests in {}", path.display()),
                    )
                }
                Some(Changed::Data(content)) => {
                    decrypted.data_files += 1;
                    (content, path.display().to_string())
                }
                _ => continue,
            };
        decrypted.files.push(keep(&path, changed, message)?);
    }
    Ok(decrypted)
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

    fn reveal(_: &Path, _: Kind, content: &[u8]) -> Result<Option<Changed>> {
        let source = str::from_utf8(content)?;
        if source.contains("bad") {
            bail!("cannot decrypt");
        }
        let count = source.matches("secret").count();
        Ok(Some(Changed::Tests(
            source.replace("secret", "plain"),
            count,
        )))
    }

    #[test]
    fn finds_the_credentials_of_actions_checkout() {
        let no_credentials =
            "[core]\n\tbare = false\n[remote \"origin\"]\n\turl = https://github.com/a/b\n";
        let v4_token =
            "[http \"https://github.com/\"]\n\textraheader = AUTHORIZATION: basic eDp5\n";
        let v7_token = "[includeIf \"gitdir:/home/runner/work/b/b/.git\"]\n\tpath = /home/runner/work/_temp/git-credentials-1b2c.config\n";
        let ssh_key = "[core]\n\tsshCommand = \"/usr/bin/ssh\" -i \"$RUNNER_TEMP/1b2c\"\n";
        let dir = temp_project("credentials", &[]);
        fs::create_dir_all(dir.join(".git")).unwrap();
        check_no_credentials(&dir).unwrap();
        for (credentials, expected) in [
            ("", true),
            (v4_token, false),
            (v7_token, false),
            (ssh_key, false),
        ] {
            fs::write(
                dir.join(".git/config"),
                format!("{no_credentials}{credentials}"),
            )
            .unwrap();
            assert_eq!(
                check_no_credentials(&dir).is_ok(),
                expected,
                "{credentials}"
            );
        }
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
        let during = with_changed_files(
            &dir,
            &Files::default(),
            &DataFiles::default(),
            true,
            reveal,
            |tests, files| {
                assert_eq!((tests, files), (2, 0));
                let backup = dir.join(paths::RUN_DIR).join("backup");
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
            },
        );
        assert_eq!(during.unwrap(), "plain in src/b.rs");
        assert_eq!(
            fs::read_to_string(dir.join("src/b.rs")).unwrap(),
            "secret in src/b.rs"
        );
        assert_eq!(
            fs::read_to_string(dir.join("a.rs")).unwrap(),
            "secret in a.rs"
        );
        assert!(!dir.join(paths::RUN_DIR).join("backup").exists());
    }

    #[test]
    fn decrypts_in_memory_and_does_not_change_the_disk() {
        let dir = temp_project("in-memory", &["a.rs", "src/b.rs", "c.txt", "d.bin"]);
        let data_files = DataFiles {
            include: vec!["*.bin".into()],
            ..DataFiles::default()
        };
        let reveal_data = |path: &Path, kind: Kind, content: &[u8]| match kind {
            Kind::Data => Ok(Some(Changed::Data(b"plain data".to_vec()))),
            _ => reveal(path, kind, content),
        };
        let decrypted =
            decrypt_in_memory(&dir, &Files::default(), &data_files, reveal_data).unwrap();
        assert_eq!((decrypted.tests, decrypted.data_files), (2, 1));
        assert_eq!(
            decrypted.files,
            [
                (PathBuf::from("a.rs"), b"plain in a.rs".to_vec()),
                (PathBuf::from("d.bin"), b"plain data".to_vec()),
                (PathBuf::from("src/b.rs"), b"plain in src/b.rs".to_vec()),
            ]
        );
        for file in ["a.rs", "src/b.rs", "c.txt", "d.bin"] {
            assert_eq!(
                fs::read_to_string(dir.join(file)).unwrap(),
                format!("secret in {file}")
            );
        }
        assert!(!dir.join(paths::RUN_DIR).exists());
    }

    /// Runs `with_changed_files` in `project_dir` and checks that the backup of `a.rs` is in `expected_backup_dir`.
    fn assert_backup_dir(project_dir: &Path, expected_backup_dir: &Path) {
        with_changed_files(
            project_dir,
            &Files::default(),
            &DataFiles::default(),
            true,
            reveal,
            |_, _| {
                assert!(expected_backup_dir.join("a.rs").exists());
                assert!(expected_backup_dir.with_file_name("lock").exists());
                assert!(!project_dir.join(paths::RUN_DIR).join("backup").exists());
                Ok(())
            },
        )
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
        let result = with_changed_files(
            &dir,
            &Files::default(),
            &DataFiles::default(),
            true,
            reveal,
            |_, _| -> Result<()> { panic!("called") },
        );
        assert!(result.unwrap_err().to_string().ends_with("b.rs"));
        assert_eq!(
            fs::read_to_string(dir.join("a.rs")).unwrap(),
            "secret in a.rs"
        );
        assert!(!dir.join(paths::RUN_DIR).join("backup").exists());
    }

    /// Makes a project with the plaintext and the backup directory that a killed run leaves.
    fn killed_run(name: &str) -> PathBuf {
        let dir = temp_project(name, &[]);
        let backup = dir.join(paths::RUN_DIR).join("backup");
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
        assert!(!dir.join(paths::RUN_DIR).join("backup").exists());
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
        let backup = dir.join(paths::RUN_DIR).join("backup");
        let _lock = try_lock(&backup).unwrap().unwrap();
        restore(&dir).unwrap();
        assert_eq!(fs::read_to_string(dir.join("src/a.rs")).unwrap(), "plain");
        assert!(backup.join("src/a.rs").exists());
        let result = with_changed_files(
            &dir,
            &Files::default(),
            &DataFiles::default(),
            true,
            reveal,
            |_, _| -> Result<()> { panic!("called") },
        );
        assert!(result.unwrap_err().to_string().contains("another encr run"));
    }

    #[test]
    fn run_restores_the_files_of_a_killed_run_first() {
        let dir = killed_run("killed-run");
        with_changed_files(
            &dir,
            &Files::default(),
            &DataFiles::default(),
            true,
            reveal,
            |_, _| {
                assert_eq!(fs::read_to_string(dir.join("src/a.rs"))?, "plain");
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(fs::read_to_string(dir.join("src/a.rs")).unwrap(), "secret");
    }
}
