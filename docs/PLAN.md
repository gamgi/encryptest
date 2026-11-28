# Plan

This file gives the increments from the first working version to release 0.2 and hardened mode.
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

The current increment is increment 2.

## Increment 1: Encrypt and run one Rust project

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

## Increment 2: Python and maintainers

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

## Increment 3: Trusted CI

Goal: A project can run encrypted tests in GitHub Actions with public logs.

Scope:

- `encr keygen`.
- `encr ci --trusted` with `ENCRYPTEST_KEY` and redacted or aggregated output.
- Restoration after SIGTERM and SIGHUP, and restoration after SIGKILL on the next `encr` command.
- The guards for `CI` and `GITHUB_EVENT_NAME`.
- An error if `encryptest.toml` contains a security setting.

Exit criteria:

- A sample repository runs `encr ci --trusted` in GitHub Actions, and the log does not contain plaintext of the tests.
- A test kills `encr run` with SIGKILL, and the next `encr` command restores the files.

## Release 0.1: First public release

Goal: Other people can install and use the tool.

Scope:

- `encr encrypt` and `encr decrypt` restore the exact bytes of the original file.
- The error messages tell the user what to do.
- `README.md` and `docs/design.md` agree with the behavior of the tool.
- The feature checklist in `README.md` is correct.
- `README.md` tells the user that hardened mode is not available yet.
  The CI example uses `encr ci --trusted` for pull requests from the same repository, and not `pull_request_target`.
- A `CHANGELOG.md` file.
- `Cargo.toml` has a `description`, because crates.io requires it.
- The crate is on crates.io, and `cargo install encryptest --locked` works.
  The user runs `cargo publish` manually.
  An agent never runs it.

Exit criteria:

- A person who did not write the tool can follow `README.md` and encrypt the tests of a new project.
- The format version `0.1` is documented, and a later version of the tool can read it.

## Increment 4: Maintainer convenience (release 0.2)

Goal: Maintainers can use encryptest every day without extra work.

Scope:

- The `encr-exclude` comment for single tests.
- Whole-file encryption for snapshots, golden files and fixtures.
- Git diff and merge drivers for encrypted tests.
  Git calls `encr`, and encryptest does not use git to find files.
- TTY support, and aggregated output for `cargo test` and `pytest`.
- Rust tests with other test attributes, for example `#[tokio::test]` and `#[rstest]`.

Exit criteria:

- A test with `encr-exclude` stays in plain text after `encr encrypt`.
- `encr decrypt` after `encr encrypt` gives the same bytes for a snapshot file.
- `git diff` shows the plaintext changes of an encrypted test to a maintainer.
- `encr run -- cargo test` and `encr run -- pytest` show colors and progress in a terminal.
- `encr ci --trusted` shows the test counts of `cargo test` and `pytest`.
- `encr encrypt` encrypts a `#[tokio::test]` test and an `#[rstest]` test, and both pass after `encr decrypt`.

## Increment 5: Hardened mode

Goal: A project can run untrusted pull requests with `encr ci --hardened`.

Scope:

- In-memory decryption.
- A sandbox on Linux with no network access by default, and `--network allow`.
- An error if the sandbox is not available.

Exit criteria:

- A test with malicious code under test cannot write the plaintext to the output, to the disk outside the sandbox or to the network.
- The `pull_request_target` workflow in `README.md` works in a sample repository.
