use std::{
    env,
    ffi::{CString, OsString},
    fs::{self, File},
    io::{self, Seek, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{ffi::OsStringExt, fs::PermissionsExt, process::CommandExt},
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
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
    dirs: &Dirs,
    files: &[(PathBuf, Vec<u8>)],
    network: Network,
    setup: Option<&SetupLayers>,
    stdout: Stdio,
    stderr: Stdio,
) -> Result<Child> {
    if let Some(setup) = setup {
        setup.check_links(dirs, files)?;
    }
    let mut args = base_args(network)?;
    for (layer, dir) in [(HOME_LAYER, &dirs.home), (PROJECT_LAYER, &dirs.project)] {
        args.extend(["--overlay-src".into(), dir.into()]);
        if let Some(setup) = setup {
            args.extend(["--overlay-src".into(), setup.temp_dir.join(layer).into()]);
        }
        args.extend(["--tmp-overlay".into(), dir.into()]);
    }
    args.extend(dirs.hide_keys_args());
    let mut command_args: Vec<OsString> =
        vec!["--chdir".into(), dirs.project.clone().into(), "--".into()];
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
            dirs.project.join(path).into(),
        ]);
    }
    args.extend(command_args);

    let mut command = bwrap(args);
    command.stdout(stdout).stderr(stderr);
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

/// Starts the setup command in a sandbox with network access, and saves the files that it writes in the layers.
pub fn spawn_setup(command: &str, dirs: &Dirs, layers: &SetupLayers) -> Result<Child> {
    let mut args = base_args(Network::Allow)?;
    // As PID 1, so that bubblewrap waits until all the processes of the sandbox stop.
    args.push("--as-pid-1".into());
    for (layer, dir) in [(HOME_LAYER, &dirs.home), (PROJECT_LAYER, &dirs.project)] {
        args.extend([
            "--overlay-src".into(),
            dir.into(),
            "--overlay".into(),
            layers.temp_dir.join(layer).into(),
            layers.work_dir(layer).into(),
            dir.into(),
        ]);
    }
    args.extend(dirs.hide_keys_args());
    args.extend(["--chdir".into(), dirs.project.clone().into()]);
    args.extend(["--", "sh", "-c", command].map(OsString::from));
    bwrap(args)
        .stdin(Stdio::null())
        .spawn()
        .context("cannot run bwrap")
}

const HOME_LAYER: &str = "home";
const PROJECT_LAYER: &str = "project";

/// The changes of the setup command to the home directory and to the project directory, in a temporary directory.
pub struct SetupLayers {
    temp_dir: PathBuf,
}

impl SetupLayers {
    pub fn new(dirs: &Dirs) -> Result<SetupLayers> {
        let parent = fs::canonicalize(env::temp_dir())?;
        if parent.starts_with(&dirs.home) || parent.starts_with(&dirs.project) {
            bail!(
                "--setup cannot use the temporary directory {}, because it is in the home directory or in the project directory: set TMPDIR to a different directory",
                parent.display()
            );
        }
        let layers = SetupLayers {
            temp_dir: make_temp_dir(&parent)
                .with_context(|| format!("cannot create a directory in {}", parent.display()))?,
        };
        for layer in [HOME_LAYER, PROJECT_LAYER] {
            fs::create_dir(layers.temp_dir.join(layer))?;
            fs::create_dir(layers.work_dir(layer))?;
        }
        Ok(layers)
    }

    fn work_dir(&self, layer: &str) -> PathBuf {
        self.temp_dir.join(format!("{layer}-work"))
    }

    /// Stops with an error if the setup command made a link in the path of a decrypted file.
    /// Bubblewrap could follow the link, and write the plaintext to the disk.
    fn check_links(&self, dirs: &Dirs, files: &[(PathBuf, Vec<u8>)]) -> Result<()> {
        if let Ok(path) = dirs.project.strip_prefix(&dirs.home) {
            check_no_link(&self.temp_dir.join(HOME_LAYER), path)?;
        }
        for (path, _) in files {
            check_no_link(&self.temp_dir.join(PROJECT_LAYER), path)?;
        }
        Ok(())
    }
}

impl Drop for SetupLayers {
    fn drop(&mut self) {
        let mut result = delete_dir(&self.temp_dir);
        // After a signal, the processes of the setup command can write files for a short time.
        for _ in 0..50 {
            if result.is_ok() {
                return;
            }
            thread::sleep(Duration::from_millis(20));
            result = delete_dir(&self.temp_dir);
        }
        if let Err(e) = result {
            eprintln!("cannot delete {}: {e}", self.temp_dir.display());
        }
    }
}

fn check_no_link(layer: &Path, path: &Path) -> Result<()> {
    let mut current = layer.to_path_buf();
    for name in path {
        current.push(name);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.is_symlink() => bail!(
                "the setup command replaced a directory or a file in the path {} with a symbolic link",
                path.display()
            ),
            // The setup command did not change this directory.
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            result => result.with_context(|| format!("cannot read {}", current.display()))?,
        };
    }
    Ok(())
}

/// Makes a directory with a random name that only the user can read.
fn make_temp_dir(parent: &Path) -> io::Result<PathBuf> {
    let template = parent.join(format!("{}-setup-XXXXXX", env!("CARGO_PKG_NAME")));
    let mut template = CString::new(template.into_os_string().into_vec())?.into_bytes_with_nul();
    if unsafe { libc::mkdtemp(template.as_mut_ptr().cast()) }.is_null() {
        return Err(io::Error::last_os_error());
    }
    template.pop();
    Ok(OsString::from_vec(template).into())
}

fn delete_dir(dir: &Path) -> io::Result<()> {
    give_permissions(dir)?;
    fs::remove_dir_all(dir)
}

/// Overlayfs and the setup command can make directories that the user cannot read or change.
fn give_permissions(dir: &Path) -> io::Result<()> {
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            give_permissions(&entry.path())?;
        }
    }
    Ok(())
}

/// The absolute paths of the directories that the sandboxes overlay, and of the keys that they hide.
pub struct Dirs {
    home: PathBuf,
    project: PathBuf,
    /// The personal key file, if it is not in a directory of keys.
    key_file: Option<PathBuf>,
}

impl Dirs {
    pub fn new(project_dir: &Path, key_file: Option<&Path>) -> Result<Dirs> {
        let home = env::home_dir().context("cannot find the home directory")?;
        let home = fs::canonicalize(home)?;
        let key_file = match key_file {
            Some(path) => Some(
                fs::canonicalize(path)
                    .with_context(|| format!("cannot read key file {}", path.display()))?,
            ),
            None => None,
        };
        let key_file =
            key_file.filter(|file| !key_dirs(&home).iter().any(|dir| file.starts_with(dir)));
        Ok(Dirs {
            project: fs::canonicalize(project_dir)?,
            home,
            key_file,
        })
    }

    /// Gives the options that show the directories of keys as empty directories in memory, and the key file as an empty file.
    /// Give them after the overlays, so that they apply to the overlays.
    fn hide_keys_args(&self) -> Vec<OsString> {
        let mut args = Vec::new();
        for dir in key_dirs(&self.home) {
            args.extend(["--tmpfs".into(), dir.into()]);
        }
        if let Some(file) = &self.key_file {
            args.extend(["--ro-bind".into(), "/dev/null".into(), file.into()]);
        }
        args
    }
}

fn key_dirs(home_dir: &Path) -> [PathBuf; 2] {
    let identity_dir = Path::new(paths::IDENTITY_FILE).parent().unwrap();
    [home_dir.join(".ssh"), home_dir.join(identity_dir)]
}

/// Gives the bubblewrap command without the environment variables of encryptest.
fn bwrap(args: Vec<OsString>) -> Command {
    let mut command = Command::new("bwrap");
    command.args(args);
    for (name, _) in env::vars_os() {
        if name.to_string_lossy().starts_with(paths::ENV_PREFIX) {
            command.env_remove(name);
        }
    }
    command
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
        let dirs = Dirs::new(&project_dir, None).unwrap();
        let network = Network::None;
        let child = spawn(&cmd, &dirs, files, network, None, stdout, stderr).unwrap();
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
