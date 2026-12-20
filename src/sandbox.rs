use std::{
    env,
    ffi::OsString,
    fs::{self, File},
    io::{self, Seek, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};

use anyhow::{Context, Result, anyhow, bail};

use crate::{cli::command::Network, paths};

const MIN_VERSION: (u32, u32) = (0, 10);
/// Bubblewrap stops with an error if it gets more arguments.
const MAX_ARGS: usize = 9000;
const INSTALL: &str = "on Ubuntu 26.04 or later, run `sudo apt-get install bubblewrap`; on older systems, build bubblewrap 0.10 or later from source";

/// Stops with an error if bubblewrap is not in the `PATH`, is too old, or cannot make the namespaces.
pub fn check_available() -> Result<()> {
    let version = Command::new("bwrap")
        .arg("--version")
        .output()
        .map_err(|_| anyhow!("bwrap is not in the PATH: {INSTALL}"))?;
    check_version(&String::from_utf8_lossy(&version.stdout))?;
    let output = Command::new("bwrap")
        .args(["--unshare-all", "--ro-bind", "/", "/", "true"])
        .output()
        .context("cannot run bwrap")?;
    if !output.status.success() {
        bail!(
            "bubblewrap cannot make the namespaces ({}): on Ubuntu 24.04, run `sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0`",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(())
}

fn check_version(output: &str) -> Result<()> {
    let version = output.trim().trim_start_matches("bubblewrap ");
    let mut numbers = version.split('.').map(|n| n.parse::<u32>().ok());
    match (numbers.next().flatten(), numbers.next().flatten()) {
        (Some(major), Some(minor)) if (major, minor) >= MIN_VERSION => Ok(()),
        _ => bail!("bubblewrap {version} is too old: {INSTALL}"),
    }
}

/// Starts the test command in a sandbox, with each decrypted file at its relative path in the project directory.
/// Call it from a thread that continues until the end of the run, because the sandbox stops when this thread stops.
pub fn spawn(
    cmd: &[String],
    project_dir: &Path,
    files: &[(PathBuf, Vec<u8>)],
    network: Network,
    stdout: Stdio,
    stderr: Stdio,
) -> Result<Child> {
    let project_dir = fs::canonicalize(project_dir)?;
    let home_dir = fs::canonicalize(env::home_dir().context("cannot find the home directory")?)?;
    let mut args = base_args(network)?;
    for dir in [&home_dir, &project_dir] {
        args.extend([
            "--overlay-src".into(),
            dir.into(),
            "--tmp-overlay".into(),
            dir.into(),
        ]);
    }
    let mut command_args: Vec<OsString> =
        vec!["--chdir".into(), project_dir.clone().into(), "--".into()];
    command_args.extend(cmd.iter().map(OsString::from));

    let max_files = MAX_ARGS.saturating_sub(1 + args.len() + command_args.len()) / 3;
    if files.len() > max_files {
        bail!(
            "cannot give {} files to the sandbox: the limit is {max_files} files",
            files.len()
        );
    }
    let limit = raise_open_file_limit()?;
    let memfds = files
        .iter()
        .map(|(_, plaintext)| memfd(plaintext))
        .collect::<io::Result<Vec<File>>>()
        .map_err(|e| match e.raw_os_error() {
            Some(libc::EMFILE) => anyhow!(
                "cannot open {} files: the limit of open files is {limit}",
                files.len()
            ),
            _ => e.into(),
        })?;
    // The files come after the overlays, so that bubblewrap writes them into the overlay of the project directory.
    for (memfd, (path, _)) in memfds.iter().zip(files) {
        args.extend([
            "--file".into(),
            memfd.as_raw_fd().to_string().into(),
            project_dir.join(path).into(),
        ]);
    }
    args.extend(command_args);

    let mut command = Command::new("bwrap");
    command.args(args).stdout(stdout).stderr(stderr);
    for (name, _) in env::vars_os() {
        if name.to_string_lossy().starts_with(paths::ENV_PREFIX) {
            command.env_remove(name);
        }
    }
    let fds: Vec<i32> = memfds.iter().map(|memfd| memfd.as_raw_fd()).collect();
    // The memfds have close-on-exec, so that no other child process gets them. Only bubblewrap gets them.
    unsafe {
        command.pre_exec(move || {
            for &fd in &fds {
                if libc::fcntl(fd, libc::F_SETFD, 0) == -1 {
                    return Err(io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
    command.spawn().context("cannot run bwrap")
}

/// Gives the options for the namespaces and the root file system.
fn base_args(network: Network) -> Result<Vec<OsString>> {
    let mut args: Vec<OsString> = [
        "--unshare-all",
        "--die-with-parent",
        "--new-session",
        "--ro-bind",
        "/",
        "/",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--tmpfs",
        "/tmp",
        "--tmpfs",
        "/run",
    ]
    .map(OsString::from)
    .into();
    if !fs::symlink_metadata("/var/run")?.is_symlink() {
        args.extend(["--tmpfs", "/var/run"].map(OsString::from));
    }
    if network == Network::Allow {
        args.push("--share-net".into());
        // The DNS configuration is often a link to a file in /run, and the tmpfs hides this file.
        if let Ok(path) = fs::canonicalize("/etc/resolv.conf")
            && path.starts_with("/run")
        {
            args.extend(["--ro-bind".into(), path.clone().into(), path.into()]);
        }
    }
    Ok(args)
}

/// Sets the soft limit of open files to the hard limit, and gives the limit.
fn raise_open_file_limit() -> io::Result<u64> {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) } == -1 {
        return Err(io::Error::last_os_error());
    }
    limit.rlim_cur = limit.rlim_max;
    if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &limit) } == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(limit.rlim_max)
}

fn memfd(content: &[u8]) -> io::Result<File> {
    let fd = unsafe { libc::memfd_create(c"plaintext".as_ptr(), libc::MFD_CLOEXEC) };
    if fd == -1 {
        return Err(io::Error::last_os_error());
    }
    let mut file = unsafe { File::from_raw_fd(fd) };
    file.write_all(content)?;
    // Bubblewrap reads the memfd from its current offset.
    file.rewind()?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use std::process::Output;

    use super::*;

    fn run(name: &str, files: &[(PathBuf, Vec<u8>)], script: &str) -> (PathBuf, String) {
        let project_dir = paths::temp(name);
        fs::remove_dir_all(&project_dir).ok();
        fs::create_dir_all(project_dir.join("tests")).unwrap();
        fs::write(project_dir.join("tests/a.txt"), "ciphertext").unwrap();
        let cmd = ["sh", "-c", script].map(String::from);
        let (stdout, stderr) = (Stdio::piped(), Stdio::inherit());
        let child = spawn(&cmd, &project_dir, files, Network::None, stdout, stderr).unwrap();
        let Output { status, stdout, .. } = child.wait_with_output().unwrap();
        assert!(status.success());
        (project_dir, String::from_utf8(stdout).unwrap())
    }

    #[test]
    fn accepts_bubblewrap_0_10_and_later() {
        check_version("bubblewrap 0.10.0\n").unwrap();
        check_version("bubblewrap 0.11.0\n").unwrap();
        let error = check_version("bubblewrap 0.9.0\n").unwrap_err();
        assert!(error.to_string().contains("0.9.0 is too old"));
    }

    #[test]
    fn the_sandbox_is_available() {
        check_available().unwrap();
    }

    #[test]
    fn gives_the_decrypted_files_and_keeps_the_files_on_disk() {
        let files = [
            (PathBuf::from("tests/a.txt"), b"plaintext".to_vec()),
            (PathBuf::from("tests/new/b.txt"), b"new".to_vec()),
        ];
        let (project_dir, stdout) = run("sandbox-files", &files, "cat tests/a.txt tests/new/b.txt");
        assert_eq!(stdout, "plaintextnew");
        assert_eq!(
            fs::read_to_string(project_dir.join("tests/a.txt")).unwrap(),
            "ciphertext"
        );
        assert!(!project_dir.join("tests/new").exists());
    }

    #[test]
    fn keeps_the_written_files_in_memory() {
        let home_file = env::home_dir()
            .unwrap()
            .join(format!("sandbox-test-{}", std::process::id()));
        let script = format!("touch written {0} && ls written {0}", home_file.display());
        let (project_dir, _) = run("sandbox-written", &[], &script);
        assert!(!project_dir.join("written").exists());
        assert!(!home_file.exists());
    }

    #[test]
    fn removes_the_variables_of_encryptest() {
        // SAFETY: Only this test uses the variable, and std locks the environment when it reads it.
        unsafe { env::set_var("ENCRYPTEST_SANDBOX_TEST", "secret") };
        let (_, stdout) = run("sandbox-env", &[], "env");
        assert!(stdout.contains("PATH="));
        assert!(!stdout.contains(paths::ENV_PREFIX));
    }

    #[test]
    fn gives_2000_files() {
        let files: Vec<_> = (0..2000)
            .map(|n| {
                (
                    PathBuf::from(format!("tests/{n}")),
                    n.to_string().into_bytes(),
                )
            })
            .collect();
        let (_, stdout) = run(
            "sandbox-2000",
            &files,
            "cat tests/0 tests/1999 && ls tests | wc -l",
        );
        assert_eq!(stdout, "019992001\n");
    }
}
