# Plan

This file gives the increments from the first working version to hardened mode.
Increment 5 is release 0.2.
The section "Later" gives the items that do not have an increment yet.
`README.md` gives the features, and `docs/design.md` gives the design.
`docs/TODO.md` gives the tasks of the current increment.

Each increment has a goal, a scope and exit criteria.
An increment is complete when all of its exit criteria are true.
When an increment is complete, do these steps:

1. Make sure that "Feature completeness" in `README.md` agrees with the tool.
2. Mark the increment as done.
3. Remove its tasks from `docs/TODO.md`.
4. Review `AGENTS.md` and `docs/patterns.md`.
   Add a rule for a mistake that occurred more than one time, and remove rules that are not necessary.
5. Review the scope and the exit criteria of the next increment.

## Status

The current increment is increment 8.

## Increment 1: Encrypt and run one Rust project (done)

Goal: A maintainer can encrypt the tests of a small Rust project, run them, and commit the ciphertext.

Scope:

- `encr init --key <public key>` writes `encryptest.toml` and the keyring for epoch 1.
- `encr encrypt <path>...` and `encr decrypt <path>...` for Rust functions with the `#[test]` attribute.
- The `block` style and the marker `encrv0.1e<epoch>`.
- `encr status` and `encr status --check`.
- `encr run --trusted -- <cmd>` with on-disk decryption and restoration on a normal exit and on Ctrl-C.
- Decryption with an `age1...` personal key.
- A GitHub Actions workflow `.github/workflows/ci.yml` that runs the checks in `CONTRIBUTING.md` on Linux.

Out of scope:

- Other languages, SSH keys, GitHub keys, `encr ci`, hardened mode and key rotation.

Exit criteria:

- On a fixture Rust project, `encr init`, `encr encrypt`, `encr run -- cargo test` and `encr decrypt` complete without errors.
- After `encr run`, `git status` shows no changes.
- `encr decrypt` after `encr encrypt` gives the same bytes as the original file.
- Snapshot tests cover the Rust parser and the envelope.
- The checks in `CONTRIBUTING.md` pass in GitHub Actions on each push and pull request.

## Increment 2: Python and maintainers (done)

Goal: The tool supports two languages and more than one maintainer.

Scope:

- Python test functions.
- `ssh-ed25519` and `ssh-rsa` personal keys, with `--key`, `--key-file` and `--github`.
- `encr maintainer add`, `encr maintainer remove` and `encr keys sync`.
- The integrity checks for the keyring.
- `[files]` inclusion and exclusion, and `respect-gitignore`.

Exit criteria:

- Two maintainers with different key types can decrypt the same tests.
- After `encr maintainer remove`, the removed maintainer cannot decrypt tests that are encrypted after the rotation.
- Fixture projects for Python and Rust pass the end-to-end tests.

## Increment 3: Trusted mode (done)

Goal: In trusted mode, the plaintext of the tests stays on the disk only while the tests run, and it is not in the output.

Scope:

- Restoration after SIGTERM and SIGHUP.
- Restoration after SIGKILL on the next `encr` command.
  This replaces the error when the backup directory exists.
- `encr ci --trusted` with `ENCRYPTEST_KEY`.
- The summary of `encr ci` for `cargo test` and `pytest`, with the modes `aggregated` and `result`.
  See "Output" in `docs/design.md`.

Exit criteria:

- A test kills `encr run` with SIGKILL, and the next `encr` command restores the files.
- A test stops `encr run` with SIGTERM and with SIGHUP, and after each signal `git status` shows no changes.
- On the Rust and Python fixture projects, the output of `encr ci --trusted` does not contain the plaintext of a test body.
- `encr ci --trusted` shows the correct test counts of `cargo test` and `pytest` on the fixture projects.
- A test command that writes two summaries gives `unknown result`.

## Increment 4: Trusted CI (done)

Goal: A project can run encrypted tests in GitHub Actions with public logs.

Scope:

- `encr keygen`.
- The guards for `CI` and `GITHUB_EVENT_NAME`.
- An error if `encryptest.toml` contains a security setting.
- `encr keys rotate`.
  See "Rotation" and "Integrity" in `docs/design.md`.
- Find the git directory as git does.
  Start in the project directory and go up to the first `.git`.
  If `.git` is a file, use the directory in its `gitdir:` line, for example in a git worktree.
  Put the backup directory and the lock file in `<git directory>/encryptest/`.
  Outside a git repository, put the lock file in a directory that git ignores.

Exit criteria:

- The sample repository [gamgi/encryptest-example](https://github.com/gamgi/encryptest-example) runs `encr ci --trusted` in GitHub Actions, and the log does not contain plaintext of the tests.
- In a git worktree and in a subdirectory of a git repository, `git status` shows no backup file and no lock file during `encr run`, and no changes after `encr run`.
- After `encr keys rotate`, `encr encrypt` uses the new epoch, and each maintainer can decrypt the tests of all epochs.

## Increment 5: Release 0.2 (done)

Goal: Other people can install and use the tool.
The release version is 0.2.0.
After 0.2.0, version 0.2.1 updated five yanked dependencies.

Scope:

- The decrypt-encrypt cache.
  After `encr decrypt` and then `encr encrypt`, an unchanged test keeps its ciphertext.
  Thus, git does not show the unchanged tests as changed.
  See "Decryption" in `docs/design.md`.
- The error messages tell the user what to do.
- SSH personal keys with a passphrase.
  The commands read the passphrase from the terminal (`/dev/tty`), with echo off.
  They do not read it from stdin, because in `encr run` stdin is for the test command.
  If there is no terminal, the command stops with an error that tells the user what to do.
  `ENCRYPTEST_IDENTITY` and `-i` operate as before.
- `README.md` and `docs/design.md` agree with the behavior of the tool.
- The feature checklist in `README.md` is correct.
- `README.md` tells the user that hardened mode is not available yet.
  `README.md` does not show CI usage, because trusted mode in CI is temporary.
  "CI" in `docs/design.md` tells how to install the released `encr` with `cargo install encryptest --version <version> --locked`.
- A `CHANGELOG.md` file.
  Version 0.1.0 is on crates.io.
  Thus, `CHANGELOG.md` has a short entry for 0.1.0, and the entry for 0.2.0 gives the changes after 0.1.0.
- The version in `Cargo.toml` is 0.2.0.
- The crate is on crates.io, and `cargo install encryptest --locked` works.
  The user runs `cargo publish` manually, and adds the git tag `v0.2.0` manually.
  An agent never runs `cargo publish`.

Exit criteria:

- An end-to-end test does `encr decrypt` and then `encr encrypt` with no change to the tests.
  After these commands, the bytes of each file are the same as before.
- A unit test unlocks the project key with `tests/fixtures/keys/erin.key` and a passphrase from a reader that the test supplies.
- An end-to-end test runs `encr decrypt` with `tests/fixtures/keys/erin.key` and no terminal.
  The command stops with an error that tells the user what to do.
- A subagent that acts as a judge reads each error message of the tool with its context in the code.
  For each message, the judge decides if the message tells the user what to do.
  Each message passes, or it is changed until it passes.
- `CHANGELOG.md` exists and has an entry for 0.1.0 and an entry for 0.2.0.
- The version in `Cargo.toml` is 0.2.0.
- `README.md` tells the user that hardened mode is not available yet.
- The install line in "CI" in `docs/design.md` is `cargo install encryptest --version <version> --locked`.
- `cargo install encryptest --locked` installs version 0.2.0 from crates.io.
- A person who did not write the tool can follow `README.md` and encrypt the tests of a new project.
  The user does this check manually.

## Increment 6: Maintainer convenience (done)

Goal: Maintainers can use encryptest every day without extra work.

Scope:

- The `encr-exclude` comment for single tests in Rust and Python.
  See "Encryption" in `docs/design.md`.
- Whole-file encryption of data files: snapshots, golden files and fixtures.
  The table `[files]` becomes `[test-files]`, and the new table `[data-files]` selects the data files.
  See "Data files" in `docs/design.md`.
- A git diff driver for encrypted tests and encrypted data files.
  Git calls `encr`, and encryptest does not use git to find files.
  The content of a file tells the driver how to decrypt it.
  The hidden command `encr textconv <path>` is the textconv program of git.
  It never asks for a passphrase, and it never stops `git diff`.
  See "Diff driver" in `docs/design.md`.
- Move the helpers that `tests/maintainers.rs` copies to `tests/common/mod.rs`.
  These helpers are `encr`, `run_captured`, `copy_dir`, `read_files`, `temp_dir` and the other helpers that are the same as in `tests/common/mod.rs`.
  See "End-to-end tests" in `docs/patterns.md`.
- An error for `-i` and `--identity` in `encr encrypt`.
  The error tells the user that `encr encrypt` does not use a personal key, and gives the commands that read a personal key.
  See "Personal key" in `docs/design.md`.
- More than one age key in one personal key file, for example one key for each project.
  For each epoch, the commands use the key whose public key is in a `<name>.recipients` file.
  If no key matches, the error gives the public keys that the command tried, and tells the user how to get access.
  The commands tell the user the name of the maintainer of the key.
  The sequence of the key files does not change.
  `ENCRYPTEST_KEY` contains one key.
  See "Personal key" in `docs/design.md`.

Exit criteria:

- In a Rust file and in a Python file, a test with `encr-exclude` stays in plain text after `encr encrypt`.
  `encr status --check` does not report this test.
- `encr decrypt` after `encr encrypt` gives the same bytes for a text data file and for a binary data file.
- After `encr decrypt` and then `encr encrypt`, an unchanged data file keeps its ciphertext.
- After `encr run`, and after a SIGKILL and the next `encr` command, `git status` shows no changes to the data files.
- `encr status --check` stops with an error if a file in `[data-files]` is not encrypted.
- `git diff` shows the plaintext changes of an encrypted test and of an encrypted data file to a maintainer.
- Without a key, `git diff` shows the ciphertext and exits with 0.
- `tests/maintainers.rs` does not contain a copy of a helper in `tests/common/mod.rs`.
- `encr encrypt -i <path>` stops with an error that gives `encr decrypt`, `encr run`, `encr keys sync` and `encr textconv`.
- `~/.config/encryptest/identity` contains two age keys, and two projects have different maintainers with these keys.
  Without `-i`, `encr decrypt` decrypts the tests of each project, and tells the name of the maintainer.
- If no key in the file matches, `encr decrypt` stops with an error that gives the public keys of the file.
- An SSH key with a passphrase that does not match a maintainer gives this error, and the command does not ask for the passphrase.

## Increment 7: Basic hardened mode (done)

Goal: A project can run untrusted pull requests with `encr ci --hardened`, without network access.

Scope:

- The option `--hardened` for `encr run` and `encr ci`.
  Hardened mode runs the test command in a sandbox.
  See "Sandbox" in `docs/design.md`.
- The sandbox uses bubblewrap (`bwrap`) 0.10 or later on Linux.
  There is no option for the sandbox backend, because there is only one backend.
  Keep the start of the sandbox in one function, so that it is easy to add a different backend later.
- The sandbox has no network access.
  There is no option for network access in this increment.
- The sandbox cannot connect to the Unix sockets of the host in `/tmp`, `/run` and `/var/run`, for example the socket of docker, and to the abstract Unix sockets of the host.
- In-memory decryption of the tests and the data files.
  In hardened mode, encryptest does not change the files on disk.
- An error if the operating system is not Linux, and an error if the sandbox is not available.
  The error tells the user what to do.
- The guard for `pull_request_target` lets `encr ci --hardened` run.
- The output modes `aggregated` and `result` operate as in trusted mode.
  "Output" in `docs/design.md` tells which data the summary can send to the log.
- In `README.md`, the text about hardened mode and "Feature completeness".
  `README.md` does not show CI usage, because without `--setup` the sample workflow needs a different job and an artifact for the dependencies.
  Increment 8 adds the CI usage.
- In `docs/design.md`, "Limitations" and "CI" agree with the tool.

Development and tests:

- Agents write the code on macOS.
  On macOS, the sandbox tests are not compiled (`#[cfg(target_os = "linux")]`).
  On macOS, a test checks that `--hardened` stops with an error.
- The user and the agents test the sandbox in a Linux VM with Ubuntu 24.04.
- On Linux, the sandbox tests fail if the sandbox is not available.
  They do not skip.
- The Linux CI of this repository is the last check.
  The CI workflow uses the runner `ubuntu-26.04`, and installs the bubblewrap package of Ubuntu.

Exit criteria:

- Malicious code under test cannot write the plaintext to the output, to the disk or to the network.
- Malicious code under test cannot read `ENCRYPTEST_KEY`, for example in `/proc/<pid>/environ` of `encr` or of its parent process.
- Malicious code under test cannot connect to a Unix socket of the host in `/tmp`, `/run` or `/var/run`, or to an abstract Unix socket of the host.
- After a SIGKILL of `encr`, no process of the sandbox continues to run, the file system contains no plaintext, and `git status` shows no changes.
- On macOS, `encr ci --hardened` stops with an error.
- With `GITHUB_EVENT_NAME=pull_request_target`, `encr ci --hardened` runs the tests, and `encr ci --trusted` stops with an error.

## Increment 8: Dependencies and CI usage

Goal: Projects with dependencies can use hardened mode, and `README.md` shows how to use it in CI.
The release version is 0.3.1.
Before version 1.0, a release with new functions can have a patch version.

Scope:

- `--network allow` gives network access to the test command.
  The default is `--network none`.
  The sandbox shares the network of the host.
  `encr ci --hardened --network allow` stops with an error in the event `pull_request_target`.
  See "Network" in `docs/design.md`.
- `--setup <cmd>` runs a setup command before decryption, for example `cargo fetch`.
  The setup command has network access.
  The test command sees the files that the setup command writes in the home directory and in the project directory.
  See "Setup command" in `docs/design.md`.
- `--setup` and `--network` stop with an error without `--hardened`.
- An error if `.git/config` shows that `actions/checkout` saved its credentials.
  See "Guards" in `docs/design.md`.
- The sandbox does not show the keys of encryptest: `~/.ssh`, `~/.config/encryptest` and the personal key file of `-i` or `ENCRYPTEST_IDENTITY`.
  This applies to the setup command and to the test command.
  The setup command has network access, and a personal key can decrypt all the tests.
  Encryptest does not know the languages of the project, thus it does not hide or show other directories of the home directory.
  See "Sandbox" in `docs/design.md`.
- Encrypted Python tests without `pass` after the encrypted block.
  The string of the encrypted block is a valid body, and linters remove the `pass`, for example the ruff rule PIE790.
  `encr encrypt` does not add `pass`.
  The commands also read the encrypted tests with `pass` of version 0.3.0 and earlier.
  See "Styles" in `docs/design.md`.
- In `README.md`, CI usage for hardened mode with a `pull_request_target` workflow.
  The section in `README.md` is short.
  It has only the key setup, one sentence about `pull_request_target` with `encr ci --hardened`, and a link to the sample workflow and to "CI" in `docs/design.md`.
  It does not have a long text or a YAML block.
  `README.md` does not show a CI sample for `--trusted`.
- The sample workflow is [`ci.yml` in gamgi/encryptest-example](https://github.com/gamgi/encryptest-example/blob/main/.github/workflows/ci.yml).
  This repository does not contain a copy of it.
  After the release of 0.3.1, the sample workflow uses `--setup` to get a dependency of the sample project.
  An agent writes the new workflow to `target/ci-sample.yml`, and the user copies it to the sample repository.
- Release 0.3.1.
  The user runs `cargo publish` manually, and adds the git tag `v0.3.1` manually.

Exit criteria:

- With `--setup "cargo fetch"`, `encr ci --hardened` runs the tests of a Rust project that has a dependency.
  The test command has no network access.
- The setup command cannot read the plaintext or `ENCRYPTEST_KEY`.
- After `encr ci --hardened --setup <cmd>`, `git status` shows no changes, and the temporary directory of the setup command does not exist.
- The test command has network access only with `--network allow`.
- The setup command and the test command cannot read `~/.ssh`, `~/.config/encryptest` and the personal key file of `-i` or `ENCRYPTEST_IDENTITY`.
- With `GITHUB_EVENT_NAME=pull_request_target`, `encr ci --hardened --network allow` stops with an error.
- If `.git/config` shows the credentials of `actions/checkout`, `encr ci --hardened` stops with an error before it runs the setup command.
  Tests show this for the token of v4, the token of v7 and the SSH key.
- After `ruff check --fix --select PIE790`, `encr decrypt` decrypts the Python tests.
- `encr decrypt` decrypts a Python test with `pass` from version 0.3.0.
  After `encr decrypt` and then `encr encrypt` with no change to this test, the ciphertext is the same as before, and only the `pass` line is removed.
- `README.md` shows CI usage for hardened mode, and links to the sample workflow.
- The sample workflow obeys the rules in "CI" in `docs/design.md`.
  With version 0.3.1 and `--setup`, it passes for a pull request from a fork.

## Increment 9: Stronger sandbox

Goal: Malicious code under test can reach less of the computer, and can send less data to the log.

Scope:

- Landlock and seccomp in the sandbox.
  With network access, the sandbox shares the abstract Unix sockets of the host.
  Landlock can prevent a connection to these sockets on Linux 6.12 and later.
- A minimal root file system in the sandbox.
  The sandbox does not show the `.git` directory of the project.
- An option that shows only the given directories of the home directory, for example `--home-dir ~/.cargo`.
  The user knows the tools of the project, thus encryptest does not have a list for each language.
  Without this option, the sandbox shows the home directory without the keys of encryptest, as in increment 8.
  `encryptest.toml` cannot contain this setting, because a pull request can change that file.
- An allowlist of the environment variables of the setup command and of the test command.
- A limit on the data that the test counts can send to the log.

Exit criteria:

- The sandbox does not show the `.git` directory of the project and the files that are not in the minimal root file system.
- Landlock and seccomp are active in the sandbox, and a test shows one operation that each of them prevents.
- With the option for the home directory, the setup command and the test command see only the given directories of the home directory.
- The setup command and the test command get only the environment variables in the allowlist.
- A test shows the limit on the test counts.
- The sample workflow of increment 8 works without changes to its options.

## Later

These items do not have an increment yet.

- A limit on the output of the test command that `encr ci` keeps in memory, for example the last 1 MiB.
- User-defined sandbox backends, for example firecracker and docker, and the option `--sandbox <backend>`.
- A git merge driver for encrypted tests and encrypted data files.
  Git calls `encr`, and encryptest does not use git to find files.
- Encryption of the names of the data files (`"name"` in `data-files.parts`).
- The settings `encrypt.parts` (encryption of the test names), `encrypt.style` and `encrypt.license` (SPDX snippet tags).
- More languages: JavaScript and TypeScript, and then other common languages.
  When there are more than two output formats, `encr ci` finds the summary only in the formats of the languages of the decrypted files.
  For example, a project with only Rust files gives only the `cargo test` format.
  Do not use the test command to find the format.
