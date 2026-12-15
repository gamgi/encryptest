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

The current increment is increment 7.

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

## Increment 7: Basic hardened mode

Goal: A project can run untrusted pull requests with `encr ci --hardened`.

Scope:

- In-memory decryption, also of the data files.
- A sandbox for the test command on Linux.
  Linux is first.
  Other sandbox backends, for example docker, come later.
- The sandbox does not block network access yet.
- An error if the sandbox is not available.
- The guards let `encr ci --hardened` run with `pull_request_target`.
- A sample `pull_request_target` workflow in `README.md`.
- "Limitations" in `docs/design.md`, the text about hardened mode in `README.md` and "Feature completeness" in `README.md` agree with the tool.

Out of scope:

- No network access by default, and the limit on the data that the test counts can send to the log.
  These items are in increment 8.

Exit criteria:

- A test with malicious code under test cannot write the plaintext to the output of `encr ci --hardened` or to the disk outside the sandbox.
- During and after `encr ci --hardened`, no plaintext test file and no plaintext data file is on the disk.
  This is also true after a SIGKILL.
- If the sandbox is not available, `encr ci --hardened` stops with an error.
- With `GITHUB_EVENT_NAME=pull_request_target`, `encr ci --hardened` runs the tests, and `encr ci --trusted` stops with an error.
- `README.md` contains a sample `pull_request_target` workflow that runs `encr ci --hardened`.
  The workflow obeys the rules in "CI" in `docs/design.md`.

## Increment 8: Improved hardened mode

Goal: Malicious code under test cannot send the plaintext through the network or through the test counts.

Scope:

- The sandbox blocks network access by default.
  `--network allow` gives network access to the test command.
- A limit on the data that the test counts can send to the log.

Exit criteria:

- Without `--network allow`, the test command has no network access.
- With `--network allow`, the test command has network access.
- The test counts in the output of `encr ci --hardened` cannot send more data than the limit.

## Later

These items do not have an increment yet.

- User-defined sandbox backends, for example firecracker and docker.
- A git merge driver for encrypted tests and encrypted data files.
  Git calls `encr`, and encryptest does not use git to find files.
- Encryption of the names of the data files (`"name"` in `data-files.parts`).
- The settings `encrypt.parts` (encryption of the test names), `encrypt.style` and `encrypt.license` (SPDX snippet tags).
- More languages: JavaScript and TypeScript, and then other common languages.
  When there are more than two output formats, `encr ci` finds the summary only in the formats of the languages of the decrypted files.
  For example, a project with only Rust files gives only the `cargo test` format.
  Do not use the test command to find the format.
