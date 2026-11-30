use std::{
    fs,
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

use anyhow::{Context, Result, bail};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};

use crate::{
    config::{self, Files},
    crypt, files, keys,
    lang::Language,
    paths,
};

/// Decrypts the tests on disk, runs the command, restores the files and gives the exit code.
pub fn run(cmd: &[String], identity_path: Option<&Path>) -> Result<i32> {
    let mut project_keys = crypt::project_keys(keys::identity_path(identity_path)?);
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
        |language, source| crypt::decrypt_source(language, source, &mut project_keys),
        || {
            if received.load(Ordering::Relaxed) != 0 {
                bail!("interrupted");
            }
            let mut child = Command::new(&cmd[0])
                .args(&cmd[1..])
                .spawn()
                .with_context(|| format!("cannot run {}", cmd[0]))?;
            wait(&mut child, &received)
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

/// Saves and changes each file that `change` changes, calls `f`, and then writes the saved files back.
fn with_changed_files<T>(
    project_dir: &Path,
    settings: &Files,
    mut change: impl FnMut(Language, &str) -> Result<(String, usize)>,
    f: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let backup_dir = create_backup_dir(project_dir)?;
    let mut saved = Vec::new();
    let result = change_files(project_dir, settings, &backup_dir, &mut saved, &mut change)
        .and_then(|()| f());
    // Write instead of copy: on macOS, a copy keeps the old modification time, and then cargo does not build the restored files again.
    for relative in &saved {
        let path = project_dir.join(relative);
        fs::read(backup_dir.join(relative))
            .and_then(|bytes| fs::write(&path, bytes))
            .with_context(|| format!("cannot restore {}", path.display()))?;
    }
    fs::remove_dir_all(&backup_dir)
        .with_context(|| format!("cannot delete {}", backup_dir.display()))?;
    result
}

fn create_backup_dir(project_dir: &Path) -> Result<PathBuf> {
    let dir = match project_dir.join(".git").is_dir() {
        true => project_dir.join(paths::GIT_BACKUP_DIR),
        false => project_dir.join(paths::BACKUP_DIR),
    };
    if dir.exists() {
        bail!(
            "{} exists: a previous run did not restore the files",
            dir.display()
        );
    }
    fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    fs::write(dir.join(".gitignore"), "*\n")?;
    Ok(dir)
}

fn change_files(
    project_dir: &Path,
    settings: &Files,
    backup_dir: &Path,
    saved: &mut Vec<PathBuf>,
    change: &mut impl FnMut(Language, &str) -> Result<(String, usize)>,
) -> Result<()> {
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
        fs::create_dir_all(backup.parent().unwrap())?;
        fs::copy(&path, &backup).with_context(|| format!("cannot save {}", path.display()))?;
        saved.push(relative.to_path_buf());
        fs::write(&path, changed).with_context(|| format!("cannot write {}", path.display()))?;
        eprintln!("decrypted {count} tests in {}", path.display());
    }
    Ok(())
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
    fn restores_the_files_after_the_call() {
        let dir = temp_project("restore", &["a.rs", "src/b.rs", "c.txt"]);
        let during = with_changed_files(&dir, &Files::default(), reveal, || {
            let backup = dir.join(paths::BACKUP_DIR);
            assert_eq!(
                fs::read_to_string(backup.join("src/b.rs"))?,
                "secret in src/b.rs"
            );
            assert!(!backup.join("c.txt").exists());
            assert_eq!(fs::read_to_string(backup.join(".gitignore"))?, "*\n");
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

    #[test]
    fn uses_the_git_directory() {
        let dir = temp_project("git", &["a.rs"]);
        fs::create_dir(dir.join(".git")).unwrap();
        with_changed_files(&dir, &Files::default(), reveal, || {
            assert!(dir.join(paths::GIT_BACKUP_DIR).join("a.rs").exists());
            assert!(!dir.join(paths::BACKUP_DIR).exists());
            Ok(())
        })
        .unwrap();
        assert!(!dir.join(paths::GIT_BACKUP_DIR).exists());
    }

    #[test]
    fn restores_the_files_when_a_change_fails() {
        let dir = temp_project("fail", &["a.rs", "b.rs"]);
        fs::write(dir.join("b.rs"), "bad").unwrap();
        let result = with_changed_files(&dir, &Files::default(), reveal, || -> Result<()> {
            panic!("called")
        });
        assert!(result.unwrap_err().to_string().ends_with("b.rs"));
        assert_eq!(
            fs::read_to_string(dir.join("a.rs")).unwrap(),
            "secret in a.rs"
        );
        assert!(!dir.join(paths::BACKUP_DIR).exists());
    }

    #[test]
    fn existing_backup_gives_an_error() {
        let backup = format!("{}/a.rs", paths::BACKUP_DIR);
        let dir = temp_project("exists", &["a.rs", &backup]);
        let result = with_changed_files(&dir, &Files::default(), reveal, || -> Result<()> {
            panic!("called")
        });
        assert!(result.unwrap_err().to_string().contains("did not restore"));
        assert_eq!(
            fs::read_to_string(dir.join("a.rs")).unwrap(),
            "secret in a.rs"
        );
        assert!(dir.join(&backup).exists());
    }
}
