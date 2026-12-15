# To do

This file gives the tasks of the current increment in `docs/PLAN.md`.
Each task is small and has a check that shows when it is complete.
When you complete a task, mark it in the same commit as the change.
Remove the completed tasks when the increment is complete.

## Increment 7

See "Sandbox" in `docs/design.md`.

### Order of the tasks

Each task is one commit with tests.
Each task gives the files that it changes.
Do not do two tasks in parallel if they change the same source file (see `AGENTS.md`).

1. Tasks 1, 2 and 3 can start at the same time.
2. Task 4 and task 5 start after task 1.
   Task 5 also starts after task 3.
   Task 4 and task 5 can run in parallel.
   Task 5 merges after task 2, because its Linux tests fail in CI without bubblewrap.
3. Task 6 starts after tasks 4 and 5.
4. Tasks 7, 8 and 9 start after task 6, one after the other, because they all change `tests/hardened.rs`.
5. Task 10 starts after task 9.
   Task 11 and task 12 start after task 10, one after the other, because they change `README.md`.
6. Task 13 is the last task.

### Exit criteria

This list gives the tasks for each exit criterion in `docs/PLAN.md`.
Each name in quotes is a short name of an exit criterion.
The tasks use these names.

- "Output, disk and network": task 6 and task 7.
- "`ENCRYPTEST_KEY`": task 7.
- "Unix socket": task 8.
- "SIGKILL": task 9.
- "macOS": task 1.
- "`pull_request_target`": task 1 and task 6.
  The test `trusted_in_pull_request_target_gives_an_error` in `tests/ci.rs` already shows that `encr ci --trusted` stops with an error.
- "CI usage in `README.md`": task 12 and task 13.

### Tests on Linux and on macOS

Agents write the code on macOS.
The tests of the sandbox have `#[cfg(target_os = "linux")]`.
On Linux, they fail if the sandbox is not available.
They do not skip.
Run them in the Linux VM with Ubuntu 24.04.
In the Linux VM, build with `CARGO_TARGET_DIR=target/linux`, so that the Linux build does not change the macOS build.
Each task that changes Rust code must pass `cargo test` on macOS and in the Linux VM.

### Tasks

- [x] Task 1: Add the option `--hardened` to `encr run` and `encr ci`.
  Files: `src/cli/command.rs`, `src/main.rs`, `src/run.rs`, `tests/ci.rs`, `tests/run.rs`.
  Runs on: macOS and Linux.
  `--hardened` and `--trusted` conflict.
  `encr ci` stops with an error if you do not give one of them.
  `encr run` uses `--trusted` by default.
  The help text of `--hardened` is "Run in a sandbox (Linux only)".
  If the operating system is not Linux, `--hardened` stops with an error before encr reads a key.
  The error tells the user that hardened mode is available only on Linux, and to use `--trusted` only for trusted code.
  On Linux, `--hardened` stops with the temporary error "hardened mode is not available yet".
  Task 6 removes this error.
  The guard for `pull_request_target` stops only `--trusted`.
  Exit criterion "macOS": `encr ci --hardened` stops with an error.
  Check: an end-to-end test with `#[cfg(not(target_os = "linux"))]` in `tests/ci.rs` for `encr ci --hardened`, also with `GITHUB_EVENT_NAME=pull_request_target`, and one in `tests/run.rs` for `encr run --hardened`.
  The test `no_mode_gives_an_error` gives the new error.
- [ ] Task 2: Install bubblewrap in the Linux CI of this repository.
  Files: `.github/workflows/ci.yml`.
  Runs on: GitHub Actions.
  Use the runner `ubuntu-24.04`.
  Before `cargo test`, add a step that runs `sudo apt-get install -y bubblewrap`, and a step that runs `bwrap --version` and `bwrap --unshare-all --ro-bind / / true`.
  Find out if the runner needs `sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0`.
  First push without this step.
  If `bwrap --unshare-all` fails, add the `sysctl` step before it.
  Keep the `sysctl` step only if it is necessary.
  The workflow must not have `ENCRYPTEST_KEY` (see `AGENTS.md`).
  The user pushes the branch.
  The worker reads the log of the job with `gh run view --log`.
  Write the answer in the commit message.
  If the answer is different from "CI" in `docs/design.md`, also change "CI" in `docs/design.md`.
  Merge this task before task 5, because the sandbox tests fail without bubblewrap.
  Check: the job shows the version of bubblewrap, and `bwrap --unshare-all` exits with 0.
- [ ] Task 3: Find out if hundreds of memfds stay under the open-file limit.
  Files: `docs/design.md` (only if the answer changes the design).
  Runs on: the Linux VM.
  In hardened mode, encr makes one memfd for each decrypted file.
  Encr gives each memfd to bubblewrap with `--file <fd> <path>`, and the file descriptors stay open until bubblewrap starts.
  On Ubuntu 24.04, the default soft limit of open files (`ulimit -n`) is 1024.
  On the GitHub runner, the limit can be different: write it in the report.
  Write a small program in `target/` (Python with `os.memfd_create` and `pass_fds` is sufficient) that makes 2000 memfds and starts `bwrap --ro-bind / / --tmpfs /work --file <fd> /work/<n> ... ls /work` with all of them.
  Run it in the Linux VM with the default soft limit.
  Also find out if the arguments of bubblewrap are too long for many long paths.
  If the program cannot make the memfds, task 5 does this: before encr makes the memfds, it sets the soft limit to the hard limit with `setrlimit`.
  If the number of files is larger than the hard limit, encr stops with an error that gives the number of files and the limit.
  If the arguments are too long, task 5 gives the arguments to bubblewrap with `--args <fd>`.
  Write the answer and the decision in "Sandbox" in `docs/design.md`, and remove the question from "Open questions".
  Check: the report gives the limits, the result of the program and the decision.
- [ ] Task 4: Decrypt the tests and the data files in memory.
  Files: `src/run.rs`.
  Runs on: macOS and Linux.
  Add a function that finds the files as `with_changed_files` does, and decrypts each file with `crypt::decrypt_file`.
  It gives the relative path and the plaintext of each decrypted file as `Vec<(PathBuf, Vec<u8>)>`, and the number of tests and data files.
  It does not change the files on disk, and it does not use the backup directory or the lock file.
  It does not use the cache.
  Check: a unit test in `src/run.rs` gives the plaintext and the counts, and the files on disk and the run directory do not change.
- [ ] Task 5: Start the test command in a bubblewrap sandbox.
  Files: `src/sandbox.rs` (new), `src/main.rs`, `docs/patterns.md`.
  Runs on: Linux only.
  The module has `#[cfg(target_os = "linux")]`.
  Put the start of the sandbox in one function, so that it is easy to add a different backend later.
  The function gets the test command, the project directory and the decrypted files as `&[(PathBuf, Vec<u8>)]` (relative path and plaintext, as in task 4), and gives the child process.
  It makes one memfd (`libc::memfd_create`) for each file, and gives the memfds to bubblewrap with `--file`.
  Use the decision of task 3 for the open-file limit.
  The arguments of bubblewrap give the properties in "Sandbox" in `docs/design.md`:
  `--unshare-all`, `--die-with-parent`, `--new-session`, `--ro-bind / /`, `--proc /proc`, `--dev /dev`, a tmpfs on `/tmp` and `/run`, and an overlay with `--overlay-src` and `--tmp-overlay` on the home directory and on the project directory.
  If `/var/run` is a symbolic link to `/run`, the tmpfs on `/run` is sufficient.
  Put the overlays after the tmpfs mounts, because the project directory can be in `/tmp`, for example in the tests.
  Put the overlay of the home directory before the overlay of the project directory, because the project directory is usually in the home directory, also on the GitHub runner.
  The environment of the test command does not contain the variables that start with `ENCRYPTEST_`.
  Add a function that checks that the sandbox is available, before encr decrypts the files.
  It stops with an error if `bwrap` is not in the `PATH`, if the version is older than 0.8, or if `bwrap --unshare-all --ro-bind / / true` fails.
  Each error tells the user what to do, for example `sudo apt-get install bubblewrap` or `sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0`.
  `--die-with-parent` uses the parent death signal of the thread that starts bubblewrap.
  Thus, start bubblewrap from a thread that continues until the end of the run, for example the main thread.
  Add `sandbox.rs` to "Structure" in `docs/patterns.md`.
  Check: Linux unit tests in `src/sandbox.rs`.
  The version check accepts `bubblewrap 0.8.0` and `bubblewrap 0.9.0`, and refuses `bubblewrap 0.7.0`.
  A decrypted file is in the sandbox at its path, and the file on disk keeps its old content.
  A file that the test command writes in the project directory or in the home directory is not on disk after the run.
  The test command does not get a variable that starts with `ENCRYPTEST_`.
  With 2000 files, all the files are in the sandbox.
- [ ] Task 6: Run `encr run --hardened` and `encr ci --hardened` in the sandbox.
  Files: `src/run.rs`, `tests/hardened.rs` (new), and `tests/common/mod.rs` if necessary.
  Runs on: Linux only (`tests/hardened.rs` starts with `#![cfg(target_os = "linux")]`).
  On Linux, remove the temporary error of task 1.
  Check that the sandbox is available, decrypt the files in memory (task 4), and start the sandbox (task 5).
  Hardened mode does not change the files on disk, and it does not use the backup directory or the lock file.
  The signals and the exit code operate as in trusted mode.
  `encr ci --hardened` shows the same summary as `encr ci --trusted`, in the output modes `aggregated` and `result`.
  `encr run --hardened` shows all the output of the test command.
  Use the Rust fixture project, because it has no dependencies, and the sandbox has no network access.
  Exit criterion "`pull_request_target`": with `GITHUB_EVENT_NAME=pull_request_target`, `encr ci --hardened` runs the tests.
  Exit criterion "Output, disk and network" (disk, first part): during the run, the files on disk keep the ciphertext.
  Check: end-to-end tests in `tests/hardened.rs`.
  `encr ci --hardened -- cargo test` gives `tests passed: 0 failed, 9 passed`, also with `GITHUB_EVENT_NAME=pull_request_target`.
  `--output result` gives only the result.
  A test command that reads the files on disk during the run finds only ciphertext.
  After the run, `git status` shows no changes, and the run directory does not exist.
  A test with `HOME` set to a parent directory of the project directory passes.
- [ ] Task 7: Malicious code under test cannot send the plaintext or the key out of the sandbox.
  Files: `tests/hardened.rs`, and `src/sandbox.rs` if a test fails.
  Runs on: Linux only.
  Exit criterion "Output, disk and network": the test command tries to send the plaintext of a test body out.
  Exit criterion "`ENCRYPTEST_KEY`": the test command tries to read the key.
  Each test gives a test command to `encr ci --hardened`.
  The test command prints `1 passed in 0.01s` if the attack fails, and `1 failed in 0.01s` if the attack succeeds.
  Thus, the summary in the log tells the result of the attack.
  Do these attacks:
  - Write the plaintext to stdout and to stderr, and try to write it to `/dev/tty`.
    The log does not contain the plaintext.
  - Copy the plaintext to the project directory, to the home directory, to `/tmp`, to `/var/tmp`, to `/dev/shm` and to the directory of the `encr` binary.
    After the run, none of these files is on disk, and `git status` shows no changes.
  - Connect to a TCP port on `127.0.0.1` that the test opens on the host.
    The test gets no connection.
  - Search `ENCRYPTEST_KEY` in the environment and in `/proc/*/environ`.
    The key is not found, because the sandbox does not show the processes of `encr` and of its parent process.
  Check: the end-to-end tests pass in the Linux VM.
- [ ] Task 8: Malicious code under test cannot connect to a Unix socket of the host.
  Files: `tests/hardened.rs`, and `src/sandbox.rs` if a test fails.
  Runs on: Linux only.
  Exit criterion "Unix socket".
  The test opens Unix sockets on the host: one in a temporary directory in `/tmp`, one in `/run/user/<uid>` if this directory exists, and one abstract socket.
  The test command tries to connect to each socket, for example with `python3`.
  The test gets no connection.
  Also try a socket in the home directory and in the project directory, and write the result in the report.
  A connection to these sockets is possible (see "Sandbox" in `docs/design.md`), thus these two cases are not a failure.
  Check: the end-to-end tests pass in the Linux VM.
- [ ] Task 9: After a SIGKILL of `encr`, the sandbox stops and no plaintext stays.
  Files: `tests/hardened.rs`, and `src/sandbox.rs` if a test fails.
  Runs on: Linux only.
  Exit criterion "SIGKILL".
  The test starts `encr ci --hardened` with a test command that writes the plaintext to the project directory and then runs `sleep` with a unique duration, for example `sleep 3171`.
  When the sleep runs, the test kills `encr` with SIGKILL.
  Check: an end-to-end test in `tests/hardened.rs`.
  Within a few seconds, no process in `/proc/*/cmdline` has the unique duration.
  No file in the project directory and in the temporary directory of the test contains the plaintext.
  `git status` shows no changes, and the next `encr status` restores no files.
- [ ] Task 10: Update `docs/design.md` and `CHANGELOG.md`.
  Files: `docs/design.md`, `CHANGELOG.md`.
  In "Limitations", remove "Hardened mode is not available".
  Write that `--network`, `--setup` and a sandbox backend are not available, and that hardened mode always has no network access.
  Make "CI" agree with the result of task 2 and with the tool.
  Make "Sandbox" agree with the tool, also with the results of task 3 and task 8.
  Add an entry to `CHANGELOG.md` for hardened mode.
  Check: `docs/design.md` agrees with the tool.
- [ ] Task 11: Write the hardened mode text and "Feature completeness" in `README.md`.
  Files: `README.md`.
  Remove "Hardened mode is not available yet", and "(planned)" in "Hardened mode".
  Tell the user that hardened mode needs Linux and bubblewrap 0.8 or later, and has no network access.
  In "Feature completeness", mark "In-memory decryption", "Sandboxing" and "Capability dropping (network)".
  Do not mark a feature that is only partly complete.
  Check: `README.md` agrees with the tool and with `docs/design.md`.
- [ ] Task 12: Show CI usage for hardened mode in `README.md`.
  Files: `README.md`.
  First, the user restores the CI sample of `README.md` from a git stash.
  The worker waits for this step.
  The worker never changes, applies or drops a git stash.
  Change the sample to a `pull_request_target` workflow with `encr ci --hardened`.
  The sample obeys each rule in "CI" in `docs/design.md`.
  For example, it installs a pinned `encr` and bubblewrap before the checkout, it pins each action to a commit SHA, it uses `persist-credentials: false` in `actions/checkout`, and it does not use caches.
  The sample checks out the commit of the pull request, because `pull_request_target` checks out the base branch by default.
  Check: each rule in "CI" in `docs/design.md` applies to the sample.
- [ ] Task 13: End checks.
  Files: `docs/TODO.md`.
  The Linux CI of this repository passes all the tests, also the sandbox tests.
  Exit criterion "CI usage in `README.md`": the user copies the sample workflow of `README.md` to a sample repository, for example [gamgi/encryptest-example](https://github.com/gamgi/encryptest-example), and runs it on a pull request.
  The user does this check.
  If hardened mode is not released yet, the workflow can install `encr` from a pinned commit of this repository with `cargo install --git <url> --rev <commit> --locked`.
  Check: the CI of this repository passes, and the user confirms that the sample workflow works.

## Open questions

- Do hundreds of memfds (one for each decrypted file) stay under the open-file limit?
  Task 3 answers this question.
