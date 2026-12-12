# To do

This file gives the tasks of the current increment in `docs/PLAN.md`.
Each task is small and has a check that shows when it is complete.
When you complete a task, mark it in the same commit as the change.
Remove the completed tasks when the increment is complete.

## Increment 5

The tasks are in groups.
Different workers can do the tasks of one group at the same time, in different worktrees.
Start a task only when the tasks in its "Needs" line are complete.
"Files" gives the files that the task changes.
When a task changes the function of the tool, update `README.md` and `docs/design.md` in the same commit.

### Group 1: Tasks without dependencies

- [x] T1. Read the passphrase of an SSH personal key from the terminal.
  When `read_personal_key` in `src/keys.rs` finds an encrypted SSH key, it reads the passphrase from `/dev/tty` with echo off.
  Use the `libc` crate to set the echo off, and set it on again also after an error.
  Do not read the passphrase from stdin.
  Write a function that reads the passphrase from a reader, so that a unit test can supply the passphrase.
  The command must ask only one time, also if it unlocks the project keys of more than one epoch.
  Thus, read the personal key one time in `encr decrypt`, `encr run` and `encr keys sync`.
  If `/dev/tty` cannot be opened, the command stops with an error.
  The error gives the key file, and tells the user to run the command in a terminal, or to give a key without a passphrase with `-i` or `ENCRYPTEST_IDENTITY`.
  A wrong passphrase gives an error that gives the key file.
  Change the test `passphrase_key_gives_an_error` in `src/keys.rs`.
  Nobody knows the passphrase of the current `tests/fixtures/keys/erin.key`.
  Thus, make a new key with `ssh-keygen -t ed25519 -N erin -C erin`, and replace `erin.key` and `erin.key.pub`.
  The passphrase is `erin`.
  Write the passphrase in "Test keys" in `docs/patterns.md`.
  The tests that use `erin.key.pub`, if there are such tests, must pass.
  Files: `src/keys.rs`, `src/crypt.rs`, `src/run.rs`, `src/sync.rs`, `tests/fixtures/keys/erin.key`, `tests/fixtures/keys/erin.key.pub`, `docs/patterns.md`.
  Check: A unit test unlocks the project key with `tests/fixtures/keys/erin.key` and the passphrase from a reader.
  A unit test shows the error for a wrong passphrase.
  A unit test shows that the personal key is read one time for two epochs.
- [x] T2. Add the decrypt-encrypt cache (see "Cache" in `docs/design.md`).
  First, add `sha2` as a direct dependency in a separate commit that contains only `Cargo.toml` and `Cargo.lock`.
  Add a function that gives the run directory of the project: `<git directory>/encryptest/<project>/`, or `.encryptest/run/` outside a git repository.
  `backup_dir` in `src/run.rs`, the lock file and the cache use this function.
  Outside a git repository, `.encryptest/run/.gitignore` with `*` must exist before the cache is written.
  Change `src/envelope.rs` so that `encr encrypt` can write an envelope from a saved payload and the current marker.
  `encr decrypt` adds the entries.
  `encr encrypt` uses the entries and deletes the cache files as "Cache" tells.
  `encr encrypt` does not read a private key.
  Remove the item about the cache from "Limitations" in `docs/design.md`.
  Files: `Cargo.toml`, `Cargo.lock`, `src/crypt.rs`, `src/envelope.rs`, `src/run.rs`, `src/paths.rs`, `docs/design.md`.
  Check: Unit tests in `src/crypt.rs` show these results:
  An unchanged test gets the same bytes after decryption and encryption.
  A changed test and a test of an old epoch get a new ciphertext.
  Two tests with the same body get different ciphertexts.
  A new `encrypt.note` gives the new marker line and the saved payload.
  After `encr encrypt` encrypts the tests of a file, the cache file of that file does not exist.
  After `encr encrypt` without a path, the directory `cache/` does not exist.
- [x] T3. Tell the user that hardened mode is not available yet, and change the install line in "CI".
  In `README.md`, tell the user near "Threat model" that hardened mode is not available yet, and that the tool has only trusted mode.
  Do not add CI usage to `README.md`, because trusted mode in CI is temporary.
  In "CI" in `docs/design.md`, change `cargo install --git <url> --rev <commit> --locked` to `cargo install encryptest --version <version> --locked`.
  Files: `README.md`, `docs/design.md`.
  Check: `README.md` contains the statement, and it does not show CI usage.
  CI usage is a CI section, a workflow or the steps to set up CI.
  The text in "Threat model" that names `encr ci` can stay.
  "CI" in `docs/design.md` contains `cargo install encryptest --version <version> --locked`, and it does not contain `--git`.

### Group 2: End-to-end tests

- [x] T4. Add an end-to-end test for the cache.
  Copy a fixture project into a git repository, encrypt the tests and commit them.
  Then run `encr decrypt`, and then `encr encrypt` with no change to the tests.
  Put the test in a new file `tests/crypt.rs`, and add this file to the structure in `docs/patterns.md`.
  Needs: T2.
  Files: `tests/crypt.rs`, `tests/common/mod.rs`, `docs/patterns.md`.
  Check: After `encr encrypt`, the bytes of each file are the same as before `encr decrypt`.
  `git status --porcelain` gives no output.
- [x] T5. Add an end-to-end test for a passphrase key with no terminal.
  The test runs `encr decrypt` with `ENCRYPTEST_IDENTITY` set to `tests/fixtures/keys/erin.key`.
  Add erin as a maintainer of the fixture project.
  The test starts `encr` in a new session (`libc::setsid` in `pre_exec`).
  Thus, `encr` has no terminal, also when `cargo test` runs in a terminal.
  Do not use `trycmd` for this test, because `trycmd` cannot start a new session.
  Mark "SSH personal keys and passphrases (local)" in `README.md`.
  Remove the item about the passphrase from "Limitations" in `docs/design.md`.
  Needs: T1.
  Files: `tests/maintainers.rs`, `tests/common/mod.rs`, `README.md`, `docs/design.md`.
  Check: The test shows the error of T1, and the files of the fixture project do not change.

### Group 3: Error messages and release

- [x] T6. Examine the error messages with a judge.
  Start a subagent that acts as a judge.
  The judge reads each error message of the tool with its context in the code.
  The error messages are in `bail!`, `anyhow!`, `context` and `with_context`, and in the messages that `eprintln!` writes for an error.
  For each message, the judge decides if the message tells the user what to do, and gives the reason.
  Change each message that does not pass, and give the changed messages to the judge again.
  Continue until each message passes.
  Change the tests and the `trycmd` cases that contain a changed message.
  Needs: T1 to T5.
  Files: `src/`, `tests/cli/`, `tests/*.rs`.
  Check: The last verdict of the judge is a pass for each message.
  Write the last verdict in `target/error-messages.md`, and give it in the report.
- [x] T7. Make `README.md` and `docs/design.md` agree with the tool.
  Make sure that "Limitations" in `docs/design.md` and "Feature completeness" in `README.md` are correct.
  Needs: T1 to T6.
  Files: `README.md`, `docs/design.md`.
  Check: Each command and each item in "Limitations" agrees with the code and the tests.
  Each marked item in "Feature completeness" has a test.
- [x] T8. Prepare release 0.2.0.
  Change the version in `Cargo.toml` to 0.2.0.
  Add `CHANGELOG.md` with an entry for 0.1.0 and an entry for 0.2.0.
  Version 0.1.0 is on crates.io.
  The entry for 0.1.0 is short.
  The entry for 0.2.0 gives the changes after 0.1.0 that a user sees.
  Add `CHANGELOG.md` to `include` in `Cargo.toml`.
  Needs: T7.
  Files: `Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`.
  Check: `cargo test` shows no failures, and `cargo pkgid` gives version 0.2.0.
  `CHANGELOG.md` agrees with "Feature completeness" in `README.md`.

### Group 4: Tasks that only the user can do

An agent cannot do these tasks.

- [ ] T9. The user does the manual checks.
  A person who did not write the tool follows `README.md` and encrypts the tests of a new project.
  The user also runs `encr decrypt` in a terminal with an SSH key that has a passphrase, and types the passphrase.
  Needs: T8.
  Check: The person completes the steps without help, and the user writes down each problem.
- [ ] T10. The user publishes the crate.
  The user runs `cargo publish --dry-run` and then `cargo publish`.
  The user adds the git tag `v0.2.0` to the release commit.
  An agent never runs these commands.
  Needs: T8, T9.
  Check: `cargo install encryptest --locked` installs `encr` 0.2.0 from crates.io.
  The tag `v0.2.0` exists.

### Order and shared files

This is a possible order:

1. T1, T2 and T3 at the same time.
2. T4 and T5 at the same time.
3. T6.
4. T7, and then T8.
5. T9, and then T10.

These tasks change the same files:

- T1 and T2 change `src/crypt.rs` and `src/run.rs`.
  T1 changes how `decrypt` and `run` read the personal key.
  T2 changes `encrypt`, `decrypt` and `backup_dir`.
  Thus, expect a small merge conflict.
- T2 and T8 change `Cargo.toml` and `Cargo.lock`.
- T2, T3, T5 and T7 change `docs/design.md`.
  T2 changes "Limitations", T3 changes "CI", and T5 changes "Limitations".
- T3, T5 and T7 change `README.md`.
- T4 and T5 change `tests/common/mod.rs`.
- T1 and T4 change `docs/patterns.md`.
  T1 changes "Test keys", and T4 changes the structure.
- T6 can change each file in `src/`.
  Thus, start T6 only when T1 to T5 are merged.

## Open questions

None.
