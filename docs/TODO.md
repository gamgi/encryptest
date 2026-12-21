# To do

This file gives the tasks of the current increment in `docs/PLAN.md`.
Each task is small and has a check that shows when it is complete.
When you complete a task, mark it in the same commit as the change.
Remove the completed tasks when the increment is complete.

## Increment 8

| Task | Depends on | Can run in parallel with |
| ---- | ---------- | ------------------------ |
| 1. Python tests without `pass` | - | 2, 3, 4, 5, 6 |
| 2. Overlay layers in the Linux VM | - | 1, 3, 4, 6 |
| 3. Credentials check | - | 1, 2, 6 |
| 4. `--network` | 3 | 1, 2, 6 |
| 5. `--setup` | 2, 4 | 1, 6 |
| 6. CI usage in `README.md` | - | 1, 2, 3, 4, 5 |
| 7. Hide the keys of encryptest | 5 | - |
| 8. Release 0.3.1 | 1, 3, 4, 5, 6, 7 | - |
| 9. Sample workflow | 8 | - |
| 10. End checks | 9 | - |

Tasks 3, 4 and 5 change `src/run.rs` and `tests/hardened.rs`.
Thus, do them one after the other.
The "Files" of a task give the source files and the tests.
The tasks also change `docs/TODO.md`, and possibly `README.md` and "Limitations" in `docs/design.md`.
Thus, rebase on `main` before you merge.

- [x] 1. Python tests without `pass`.
  `encr encrypt` does not add `pass` after the encrypted block of a Python test.
  The commands read the encrypted tests with `pass` and without `pass`.
  See "Styles" in `docs/design.md`.
  - Files: `src/lang/python.rs`, `src/lang/snapshots/`, `tests/fixtures/python/encrypted.py`, `tests/crypt.rs`.
  - Depends on: nothing.
  - Check: Unit tests read an encrypted test with `pass` and an encrypted test without `pass`.
    An end-to-end test runs `ruff check --fix --select PIE790` on encrypted tests with `pass`, and then `encr decrypt` gives the original files.
    An end-to-end test decrypts and encrypts an unchanged test with `pass`, and the only change is that the `pass` line is removed.
- [x] 2. Overlay layers in the Linux VM.
  Find the `bwrap` options that save the changes of the setup sandbox in a temporary directory, and that show these changes in the test sandbox (see "Setup command" in `docs/design.md`).
  Find also how to delete the temporary directory, because overlayfs can make a directory in it without permissions.
  This task does not change the source code.
  - Files: `docs/design.md`.
  - Depends on: nothing.
  - Check: In the Linux VM with bubblewrap 0.10 or later, one sandbox writes, changes and deletes a file in the home directory and in the project directory.
    A second sandbox with `--tmp-overlay` sees the three changes, and the files on disk do not change.
    The check also passes when the project directory is in the home directory.
    "Setup command" in `docs/design.md` gives the options and the limits that you found.
- [x] 3. Credentials check.
  `encr ci --hardened` stops with an error if the `config` file of the git directory contains `extraheader`, `git-credentials-` or `$RUNNER_TEMP`.
  The error tells the user to set `persist-credentials: false` in `actions/checkout`.
  See "Guards" in `docs/design.md`.
  - Files: `src/run.rs`, `tests/hardened.rs`.
  - Depends on: nothing.
  - Check: Unit tests examine the `.git/config` text of the token of v4, the token of v7, the SSH key, and a checkout with `persist-credentials: false`.
    An end-to-end test shows that `encr ci --hardened` stops before it runs the test command.
- [x] 4. `--network none` and `--network allow` for `encr run` and `encr ci`.
  With `allow`, the sandbox shares the network of the host, and DNS works also when `/etc/resolv.conf` is a link to a file in `/run`.
  Without `--hardened`, `--network` stops with an error.
  `encr ci --network allow` stops with an error in the event `pull_request_target`.
  See "Network" in `docs/design.md`.
  - Files: `src/cli/command.rs`, `src/main.rs`, `src/run.rs`, `src/sandbox.rs`, `tests/hardened.rs`, `tests/cli/`.
  - Depends on: task 3, because the two tasks change `src/run.rs` and `tests/hardened.rs`.
  - Check: A test command connects to a TCP listener of the host with `--network allow`, and cannot connect with `--network none` and without the option.
    With `--network allow`, a test command finds the address of a host name on the internet.
    Tests show the two errors.
- [x] 5. `--setup <cmd>` for `encr run` and `encr ci`.
  Do the steps in "Setup command" in `docs/design.md`.
  Without `--hardened`, `--setup` stops with an error.
  - Files: `src/cli/command.rs`, `src/main.rs`, `src/run.rs`, `src/sandbox.rs`, `tests/hardened.rs`, `tests/cli/`.
  - Depends on: task 2 for the `bwrap` options, and task 4 for the network access and the DNS.
  - Check: With an empty `CARGO_HOME` and `--setup "cargo fetch"`, `encr ci --hardened` runs the tests of a Rust project that has a dependency, and the test command has no network access.
    A setup command cannot find the plaintext or `ENCRYPTEST_KEY`.
    The log contains the output of the setup command.
    If the setup command fails, encryptest does not run the test command.
    After a normal exit and after SIGTERM during the setup command, the temporary directory does not exist, and `git status` shows no changes.
- [x] 6. CI usage in `README.md`.
  Use the text about the key setup in `cistash.txt`, but not its YAML block.
  Link to the [sample workflow](https://github.com/gamgi/encryptest-example/blob/main/.github/workflows/ci.yml) and to "CI" in `docs/design.md`.
  The sample workflow already uses `encr ci --hardened` with version 0.3.0.
  - Files: `README.md`.
  - Depends on: nothing.
  - Check: The section has only the items in the scope of increment 8 in `docs/PLAN.md`, and the links work.
- [ ] 7. Hide the keys of encryptest.
  In the sandbox of the setup command and of the test command, `~/.ssh` and `~/.config/encryptest` are empty directories in memory.
  The personal key file of `-i` or `ENCRYPTEST_IDENTITY` is empty, also if it is not in the home directory.
  See "Sandbox" in `docs/design.md`.
  - Files: `src/sandbox.rs`, `src/run.rs`, `tests/hardened.rs`.
  - Depends on: task 5, because the two tasks change `src/sandbox.rs`.
  - Check: An end-to-end test makes a home directory with `~/.ssh/id_ed25519`, `~/.config/encryptest/identity` and a personal key file outside the home directory.
    The setup command and the test command of `encr run --hardened -i <file>` cannot read these three files.
    The setup command can write a file in `~/.ssh`, and the test command does not see it.
    The other files of the home directory stay visible.
- [ ] 8. Release 0.3.1.
  Set the version, and write the entry in `CHANGELOG.md`.
  The entry tells the user that `encr encrypt` removes `pass` from the Python tests that it encrypts again.
  The user publishes the crate and adds the tag `v0.3.1`.
  - Files: `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`.
  - Depends on: tasks 1, 3, 4, 5, 6 and 7.
  - Check: The checks in `CONTRIBUTING.md` pass on macOS, in the Linux VM and in GitHub Actions.
    After the user publishes, `cargo install encryptest --version 0.3.1 --locked` works.
- [ ] 9. Sample workflow.
  Write `target/ci-sample.yml` from the current sample workflow, with version 0.3.1 and `--setup`.
  Tell the user which small dependency to add to the sample project.
  Do not commit the file.
  The user copies it to the sample repository.
  - Files: no files in this repository.
  - Depends on: task 8, because the workflow installs `encr` from crates.io.
  - Check: The workflow obeys each rule in "CI" in `docs/design.md`.
    In the sample repository, it passes for a push and for a pull request from a fork, and the log contains no plaintext.
- [ ] 10. End checks.
  Do the steps for a complete increment in `docs/PLAN.md`.
  - Files: `README.md`, `AGENTS.md`, `docs/`.
  - Depends on: task 9.
  - Check: All the exit criteria of increment 8 are true.
