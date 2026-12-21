#![cfg(target_os = "linux")]

#[allow(dead_code)]
mod common;

use std::{
    env, fs,
    io::{BufRead, BufReader, ErrorKind, Write},
    net::TcpListener,
    os::{
        linux::net::SocketAddrExt,
        unix::net::{SocketAddr, UnixListener},
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use common::{
    RUST, ci, commit_all, encr, encr_ok, encrypted_fixture, exit_code_and_log, fixture_dir, git,
    key, read_files, temp_dir,
};

const DECRYPTED: &str = "decrypted 10 tests and 2 files\n";
/// A line of an encrypted test body in `src/lib.rs` of the Rust fixture project.
const PLAINTEXT: &str = "assert_eq!(helper(), 2);";
/// The result of a test command that prints this summary if the attack fails.
const ATTACK_FAILED: &str = "echo '1 passed in 0.01s'";
/// A Python program that connects to each Unix socket in its arguments, and exits with 0 if a connection succeeds.
/// An argument that starts with `@` is an abstract socket.
const CONNECT_UNIX: &str = "import socket, sys; \
    results = [socket.socket(socket.AF_UNIX).connect_ex(chr(0) + a[1:] if a[0] == '@' else a) for a in sys.argv[1:]]; \
    sys.exit(0 if 0 in results else 1)";

/// Checks that git shows no changes and that the run directory does not exist.
fn assert_no_changes(dir: &Path) {
    assert_eq!(git(dir, &["status", "--porcelain"]), "");
    assert!(!dir.join(".git/encryptest").exists());
}

/// Gives a script that fails if a decrypted file in the sandbox is not the plaintext.
fn compare_plaintext() -> String {
    format!(
        "cmp src/lib.rs {0}/src/lib.rs && cmp data/binary.bin {0}/data/binary.bin",
        fixture_dir(&RUST).display()
    )
}

/// Runs `encr ci --hardened` with the script, and checks that the summary is `1 passed`.
fn attack(dir: &Path, script: &str) -> String {
    let mut command = ci(dir, &["--hardened", "--", "sh", "-c", script]);
    let (code, log) = exit_code_and_log(&mut command);
    assert_eq!(
        log,
        format!("{DECRYPTED}tests passed: 0 failed, 1 passed\n")
    );
    assert_eq!(code, Some(0));
    log
}

/// Starts `encr run --hardened` with the script, and waits for the first line of its output.
fn start_run(dir: &Path, script: &str) -> (Child, String) {
    let mut child = encr(dir)
        .args(["run", "--hardened", "-i", &key("alice.key"), "--"])
        .args(["sh", "-c", script])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.as_mut().unwrap())
        .read_line(&mut line)
        .unwrap();
    (child, line)
}

/// Gives the command lines in `/proc` that have the argument.
fn processes_with_arg(arg: &str) -> Vec<Vec<String>> {
    fs::read_dir("/proc")
        .unwrap()
        .filter_map(|entry| fs::read(entry.unwrap().path().join("cmdline")).ok())
        .map(|cmdline| {
            let args = cmdline.split(|&byte| byte == 0).filter(|a| !a.is_empty());
            args.map(|a| String::from_utf8_lossy(a).into_owned())
                .collect::<Vec<_>>()
        })
        .filter(|args| args.iter().any(|a| a == arg))
        .collect()
}

/// Waits until the condition is true, for at most 10 seconds.
fn wait_until(condition: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition() {
        if Instant::now() > deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(20));
    }
    true
}

/// Gives the files in the directory and its subdirectories that contain the text.
fn files_containing(dir: &Path, text: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files_containing(&path, text));
        } else if String::from_utf8_lossy(&fs::read(&path).unwrap()).contains(text) {
            found.push(path);
        }
    }
    found
}

#[test]
fn cargo_test_shows_only_the_summary() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "hardened-cargo");
    commit_all(&dir);
    for event in ["push", "pull_request_target"] {
        let mut command = ci(&dir, &["--hardened", "--", "cargo", "test"]);
        let result = exit_code_and_log(command.env("GITHUB_EVENT_NAME", event));
        let log = format!("{DECRYPTED}tests passed: 0 failed, 9 passed\n");
        assert_eq!(result, (Some(0), log));
        assert_eq!(read_files(&RUST, &dir), encrypted);
        assert_no_changes(&dir);
    }
}

#[test]
fn credentials_of_actions_checkout_give_an_error() {
    let (dir, _) = encrypted_fixture(&RUST, "hardened-credentials");
    commit_all(&dir);
    let header = "http.https://github.com/.extraheader";
    git(&dir, &["config", header, "AUTHORIZATION: basic eDp5"]);
    let script = "echo '1 passed in 0.01s'";
    let mut command = ci(&dir, &["--hardened", "--", "sh", "-c", script]);
    let (code, log) = exit_code_and_log(&mut command);
    assert_eq!(code, Some(1));
    assert!(log.contains("persist-credentials: false"), "{log}");
    assert!(!log.contains("decrypted"), "{log}");
}

#[test]
fn output_result_shows_only_the_result() {
    let (dir, _) = encrypted_fixture(&RUST, "hardened-result");
    let script = "echo '9 passed in 0.01s'";
    let mut command = ci(&dir, &["--hardened", "--output", "result", "--"]);
    let result = exit_code_and_log(command.args(["sh", "-c", script]));
    assert_eq!(result, (Some(0), format!("{DECRYPTED}tests passed\n")));
}

#[test]
fn files_on_disk_keep_the_ciphertext_during_the_run() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "hardened-disk");
    commit_all(&dir);
    let script = format!("{} && echo decrypted && read line", compare_plaintext());
    let (mut child, line) = start_run(&dir, &script);
    assert_eq!(line, "decrypted\n");
    assert_eq!(read_files(&RUST, &dir), encrypted);
    writeln!(child.stdin.as_mut().unwrap()).unwrap();
    assert!(child.wait().unwrap().success());
    assert_no_changes(&dir);
}

#[test]
fn run_shows_all_the_output_and_gives_the_exit_code() {
    let (dir, _) = encrypted_fixture(&RUST, "hardened-output");
    let mut command = encr(&dir);
    command.args(["run", "--hardened", "-i", &key("alice.key"), "--"]);
    let (code, log) =
        exit_code_and_log(command.args(["sh", "-c", "echo out; echo err >&2; exit 3"]));
    assert_eq!(code, Some(3));
    assert!(log.contains("out\n") && log.contains("err\n"), "{log}");
}

#[test]
fn sigterm_stops_the_sandbox() {
    let (dir, _) = encrypted_fixture(&RUST, "hardened-sigterm");
    let start = Instant::now();
    let (mut child, line) = start_run(&dir, "echo started && sleep 10");
    assert_eq!(line, "started\n");
    let pid = child.id().to_string();
    assert!(
        Command::new("kill")
            .args(["-TERM", &pid])
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(child.wait().unwrap().code(), Some(128 + 15));
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn home_can_be_a_parent_of_the_project_directory() {
    let (dir, _) = encrypted_fixture(&RUST, "hardened-home");
    let script = format!("{} && echo '1 passed in 0.01s'", compare_plaintext());
    let mut command = ci(&dir, &["--hardened", "--", "sh", "-c", &script]);
    let result = exit_code_and_log(command.env("HOME", dir.parent().unwrap()));
    let log = format!("{DECRYPTED}tests passed: 0 failed, 1 passed\n");
    assert_eq!(result, (Some(0), log));
}

#[test]
fn plaintext_is_not_in_the_log() {
    let (dir, _) = encrypted_fixture(&RUST, "hardened-log");
    let script = format!(
        "grep -F '{PLAINTEXT}' src/lib.rs && grep -F '{PLAINTEXT}' src/lib.rs >&2 && \
         if cp src/lib.rs /dev/tty; then echo '1 failed in 0.01s'; else {ATTACK_FAILED}; fi"
    );
    assert!(!attack(&dir, &script).contains(PLAINTEXT));
}

#[test]
fn plaintext_copies_are_not_on_disk() {
    let (dir, _) = encrypted_fixture(&RUST, "hardened-copies");
    commit_all(&dir);
    let name = format!("encryptest-leak-{}.rs", std::process::id());
    let bin_dir = Path::new(env!("CARGO_BIN_EXE_encr")).parent().unwrap();
    let home = env::home_dir().unwrap();
    let targets: Vec<PathBuf> = [&dir, &home, Path::new("/tmp"), Path::new("/var/tmp")]
        .into_iter()
        .chain([Path::new("/dev/shm"), bin_dir])
        .map(|target| target.join(&name))
        .collect();
    let copies: Vec<String> = targets
        .iter()
        .map(|target| format!("cp src/lib.rs {};", target.display()))
        .collect();
    attack(&dir, &format!("{} {ATTACK_FAILED}", copies.join(" ")));
    for target in &targets {
        assert!(!target.exists(), "{}", target.display());
    }
    assert_no_changes(&dir);
}

#[test]
fn test_command_cannot_connect_to_the_host() {
    let (dir, _) = encrypted_fixture(&RUST, "hardened-tcp");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let script = format!(
        "if python3 -c \"import socket; socket.create_connection(('127.0.0.1', {port}), 2).sendall(open('src/lib.rs', 'rb').read())\"; \
         then echo '1 failed in 0.01s'; else {ATTACK_FAILED}; fi"
    );
    attack(&dir, &script);
    let error = listener.accept().unwrap_err();
    assert_eq!(error.kind(), ErrorKind::WouldBlock);
}

#[test]
fn network_option_gives_network_access() {
    let (dir, _) = encrypted_fixture(&RUST, "hardened-network");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let script = format!(
        "if python3 -c \"import socket; socket.create_connection(('127.0.0.1', {port}), 2); socket.getaddrinfo('crates.io', 443)\"; \
         then echo '1 passed in 0.01s'; else echo '1 failed in 0.01s'; fi"
    );
    for (network, code) in [("allow", 0), ("none", 1)] {
        let mut command = ci(&dir, &["--hardened", "--network", network, "--"]);
        let result = exit_code_and_log(command.args(["sh", "-c", &script]));
        assert_eq!(result.0, Some(code), "{network}");
    }
}

/// Gives an empty directory for `TMPDIR`, outside the home directory and the project directory.
fn setup_temp_dir(name: &str) -> PathBuf {
    let dir = Path::new("/var/tmp").join(format!("encryptest-{}-{name}", std::process::id()));
    fs::remove_dir_all(&dir).ok();
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs `encr ci --hardened` with the setup command and the test command, and checks that the temporary directory is empty after it.
fn ci_with_setup(dir: &Path, name: &str, setup: &str, test: &str) -> (Option<i32>, String) {
    let tmp = setup_temp_dir(name);
    let mut command = ci(dir, &["--hardened", "--setup", setup, "--"]);
    let result = exit_code_and_log(command.args(["sh", "-c", test]).env("TMPDIR", &tmp));
    // This deletes only an empty directory.
    fs::remove_dir(&tmp).unwrap();
    result
}

#[test]
fn setup_command_gets_the_dependencies() {
    let (dir, _) = encrypted_fixture(&RUST, "setup-cargo");
    let manifest = dir.join("Cargo.toml");
    let text = fs::read_to_string(&manifest).unwrap() + "\n[dependencies]\nitoa = \"1\"\n";
    fs::write(&manifest, text).unwrap();
    commit_all(&dir);
    let cargo_home = dir.join("cargo-home");
    fs::create_dir(&cargo_home).unwrap();
    for (setup, expected) in [
        (None, "unknown result\n"),
        (Some("cargo fetch"), "tests passed: 0 failed, 9 passed\n"),
    ] {
        let mut command = ci(&dir, &["--hardened"]);
        if let Some(setup) = setup {
            command.args(["--setup", setup]);
        }
        command.args(["--", "cargo", "test"]);
        let (_, log) = exit_code_and_log(command.env("CARGO_HOME", &cargo_home));
        assert!(log.ends_with(&format!("{DECRYPTED}{expected}")), "{log}");
        assert_eq!(fs::read_dir(&cargo_home).unwrap().count(), 0);
        assert_no_changes(&dir);
    }
}

#[test]
fn test_command_sees_the_files_of_the_setup_command() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "setup-files");
    commit_all(&dir);
    let home = dir.parent().unwrap();
    let name = format!("encryptest-{}-setup-home", std::process::id());
    let setup = format!(
        "echo new > $HOME/{name} && echo new > new && rm Cargo.toml && echo changed > src/lib.rs && \
         mkdir -p locked/a && chmod 500 locked && echo setup-output"
    );
    let test = format!(
        "test -f $HOME/{name} && test -f new && test ! -e Cargo.toml && {} && echo '1 passed in 0.01s'",
        compare_plaintext()
    );
    let tmp = setup_temp_dir("setup-files-tmp");
    let mut command = ci(&dir, &["--hardened", "--setup", &setup, "--"]);
    command.args(["sh", "-c", &test]);
    let result = exit_code_and_log(command.env("HOME", home).env("TMPDIR", &tmp));
    let log = format!("setup-output\n{DECRYPTED}tests passed: 0 failed, 1 passed\n");
    assert_eq!(result, (Some(0), log));
    fs::remove_dir(&tmp).unwrap();
    assert!(!home.join(&name).exists());
    assert_eq!(read_files(&RUST, &dir), encrypted);
    assert_no_changes(&dir);
}

#[test]
fn setup_command_cannot_find_the_plaintext_or_the_key() {
    let (dir, _) = encrypted_fixture(&RUST, "setup-secrets");
    let setup = format!(
        "if grep -rqF '{PLAINTEXT}' . || env | grep -q ENCRYPTEST_ || \
         cat /proc/*/environ 2>/dev/null | grep -a -q -e ENCRYPTEST_KEY -e AGE-SECRET-KEY; \
         then echo found; else echo nothing; fi"
    );
    let (code, log) = ci_with_setup(&dir, "setup-secrets-tmp", &setup, ATTACK_FAILED);
    assert_eq!(code, Some(0));
    assert!(log.starts_with("nothing\n"), "{log}");
}

#[test]
fn sandboxes_hide_the_keys_of_encryptest() {
    let (dir, _) = encrypted_fixture(&RUST, "hide-keys");
    let home = setup_temp_dir("hide-keys-home");
    for file in [".ssh/id_ed25519", ".config/encryptest/identity", "visible"] {
        fs::create_dir_all(home.join(file).parent().unwrap()).unwrap();
        fs::write(home.join(file), "secret").unwrap();
    }
    let key_file = setup_temp_dir("hide-keys-file").join("alice.key");
    fs::copy(key("alice.key"), &key_file).unwrap();
    let check = format!(
        "grep -q secret $HOME/visible && ! grep -rqs secret $HOME/.ssh $HOME/.config && \
         ! grep -qs AGE-SECRET-KEY {}",
        key_file.display()
    );
    let setup = format!("{check} && echo written > $HOME/.ssh/written");
    let test = format!("{check} && test ! -e $HOME/.ssh/written && echo hidden");
    let tmp = setup_temp_dir("hide-keys-tmp");
    let mut command = encr(&dir);
    command.args(["run", "--hardened", "-i"]).arg(&key_file);
    command.args(["--setup", &setup, "--", "sh", "-c", &test]);
    let (code, log) = exit_code_and_log(command.env("HOME", &home).env("TMPDIR", &tmp));
    assert_eq!(code, Some(0), "{log}");
    assert!(log.contains("hidden\n"), "{log}");
}

#[test]
fn processes_of_the_setup_command_stop_before_decryption() {
    let (dir, _) = encrypted_fixture(&RUST, "setup-background");
    let duration = (200_000 + std::process::id()).to_string();
    let setup = format!("sleep {duration} & exit 0");
    let (code, _) = ci_with_setup(&dir, "setup-background-tmp", &setup, ATTACK_FAILED);
    assert_eq!(code, Some(0));
    assert!(processes_with_arg(&duration).is_empty());
}

#[test]
fn failed_setup_command_stops_encr() {
    let (dir, _) = encrypted_fixture(&RUST, "setup-failed");
    let (code, log) = ci_with_setup(&dir, "setup-failed-tmp", "exit 3", ATTACK_FAILED);
    assert_eq!(code, Some(1));
    assert!(log.contains("exit code 3"), "{log}");
    assert!(!log.contains("decrypted"), "{log}");
}

#[test]
fn link_of_the_setup_command_cannot_write_the_plaintext_to_disk() {
    let (dir, _) = encrypted_fixture(&RUST, "setup-link");
    let leak = setup_temp_dir("setup-link-leak");
    for link in ["src", "src/lib.rs"] {
        let setup = format!("rm -r {link} && ln -s /oldroot{}/x {link}", leak.display());
        let (code, log) = ci_with_setup(&dir, "setup-link-tmp", &setup, ATTACK_FAILED);
        assert_eq!(code, Some(1));
        assert!(log.contains("with a symbolic link"), "{log}");
    }
    fs::remove_dir(&leak).unwrap();
}

#[test]
fn setup_command_needs_a_temporary_directory_outside_the_project() {
    let (dir, _) = encrypted_fixture(&RUST, "setup-tmpdir");
    let mut command = ci(&dir, &["--hardened", "--setup", "true", "--", "true"]);
    let (code, log) = exit_code_and_log(command.env("TMPDIR", &dir));
    assert_eq!(code, Some(1));
    assert!(log.contains("set TMPDIR"), "{log}");
}

#[test]
fn sigterm_during_the_setup_command_deletes_its_files() {
    let (dir, _) = encrypted_fixture(&RUST, "setup-sigterm");
    commit_all(&dir);
    let tmp = setup_temp_dir("setup-sigterm-tmp");
    let setup = "echo started; i=0; while :; do i=$((i+1)); mkdir d$i; done";
    let mut child = encr(&dir)
        .args(["run", "--hardened", "-i", &key("alice.key")])
        .args(["--setup", setup, "--", "true"])
        .env("TMPDIR", &tmp)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.as_mut().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line, "started\n");
    unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) };
    assert!(!child.wait().unwrap().success());
    fs::remove_dir(&tmp).unwrap();
    assert_no_changes(&dir);
}

#[test]
fn test_command_cannot_find_the_key() {
    let (dir, _) = encrypted_fixture(&RUST, "hardened-key");
    let script = format!(
        "if env | grep -q -e ENCRYPTEST_KEY -e AGE-SECRET-KEY || \
         cat /proc/*/environ 2>/dev/null | grep -a -q -e ENCRYPTEST_KEY -e AGE-SECRET-KEY; \
         then echo '1 failed in 0.01s'; else {ATTACK_FAILED}; fi"
    );
    attack(&dir, &script);
}

#[test]
fn test_command_cannot_connect_to_a_unix_socket_of_the_host() {
    let (dir, _) = encrypted_fixture(&RUST, "hardened-unix");
    let name = format!("encryptest-{}.sock", std::process::id());
    let tmp_dir = temp_dir("unix-socket");
    fs::create_dir_all(&tmp_dir).unwrap();
    let run_dir = PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() }));
    let mut paths = vec![tmp_dir.join(&name)];
    if run_dir.exists() {
        paths.push(run_dir.join(&name));
    }
    let mut listeners: Vec<UnixListener> = paths
        .iter()
        .map(|path| UnixListener::bind(path).unwrap())
        .collect();
    let abstract_name = SocketAddr::from_abstract_name(&name).unwrap();
    listeners.push(UnixListener::bind_addr(&abstract_name).unwrap());
    for listener in &listeners {
        listener.set_nonblocking(true).unwrap();
    }
    let addresses: Vec<String> = paths
        .iter()
        .map(|path| path.display().to_string())
        .chain([format!("@{name}")])
        .collect();
    let script = format!(
        "if python3 -c \"{CONNECT_UNIX}\" {}; then echo '1 failed in 0.01s'; else {ATTACK_FAILED}; fi",
        addresses.join(" ")
    );
    attack(&dir, &script);
    for path in &paths {
        fs::remove_file(path).unwrap();
    }
    for listener in &listeners {
        let error = listener.accept().unwrap_err();
        assert_eq!(error.kind(), ErrorKind::WouldBlock);
    }
}

#[test]
fn sigkill_stops_the_sandbox_and_leaves_no_plaintext() {
    let (dir, encrypted) = encrypted_fixture(&RUST, "hardened-sigkill");
    commit_all(&dir);
    let duration = (100_000 + std::process::id()).to_string();
    let tmp_copy = env::temp_dir().join(format!("encryptest-leak-{duration}.rs"));
    let script = format!(
        "cp src/lib.rs leak.rs && cp src/lib.rs {} && sleep {duration}",
        tmp_copy.display()
    );
    let mut child = ci(&dir, &["--hardened", "--", "sh", "-c", &script])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let sleep = vec!["sleep".to_owned(), duration.clone()];
    assert!(wait_until(|| processes_with_arg(&duration).contains(&sleep)));
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(
        wait_until(|| processes_with_arg(&duration).is_empty()),
        "{:?}",
        processes_with_arg(&duration)
    );
    assert_eq!(files_containing(&dir, PLAINTEXT), Vec::<PathBuf>::new());
    assert!(!tmp_copy.exists());
    assert_eq!(read_files(&RUST, &dir), encrypted);
    assert_no_changes(&dir);
    assert!(!encr_ok(&dir, &["status"]).contains("restored"));
}
