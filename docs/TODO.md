# To do

This file gives the tasks of the current increment in `docs/PLAN.md`.
Each task is small and has a check that shows when it is complete.
When you complete a task, mark it in the same commit as the change.
Remove the completed tasks when the increment is complete.

## Increment 4

The tasks are in groups.
Different workers can do the tasks of one group at the same time, in different worktrees.
Start a task only when the tasks and the questions in its "Needs" line are complete.
"Files" gives the files that the task changes.
When a task changes the function of the tool, update `README.md` and `docs/design.md` in the same commit.

### Group 1: Tasks without dependencies

- [ ] T1. Add `encr keygen`.
  It makes a new age identity file `~/.config/encryptest/identity` (`paths::IDENTITY_FILE`).
  Needs: questions 1 and 2.
  Files: `src/cli/command.rs`, `src/main.rs`, `src/keys.rs`, `tests/cli/`.
  Check: A unit test makes a key in a temporary home directory, and `keys::identity_path` finds the key.
  A `trycmd` case `tests/cli/keygen.toml` shows the output of `encr keygen`.
- [ ] T2. Add the guards.
  `encr run` stops with an error if the environment variable `CI` is `true`.
  `encr ci --trusted` stops with an error if `GITHUB_EVENT_NAME` is `pull_request_target`.
  The guards operate before the decryption.
  GitHub Actions sets `CI=true`.
  Thus, remove `CI` and `GITHUB_EVENT_NAME` from the environment of `encr` in `tests/common/mod.rs`.
  Mark "Guards against misuse in CI" in `README.md`.
  Needs: question 3.
  Files: `src/run.rs`, `tests/common/mod.rs`, `tests/run.rs`, `tests/ci.rs`, `README.md`.
  Check: An end-to-end test for each guard shows the error, and the files of the fixture project do not change.
- [ ] T3. Stop `encr ci` with an error if `encryptest.toml` contains a security setting.
  The error gives the name of the setting, and tells the user to give the setting as an option or as an environment variable.
  Needs: question 4.
  Files: `src/config.rs`, `src/run.rs`, `tests/ci.rs`.
  Check: A unit test in `src/config.rs` for each security setting.
  An end-to-end test in `tests/ci.rs` shows that `encr ci` stops before it decrypts a file.
- [ ] T4. Add `encr keys rotate`.
  It checks the keyring without a private key, makes `e<epoch+1>` for the current maintainers and updates `project.epoch`.
  If the keyring is not correct, it stops with an error and does not change a file.
  Move the rotation code of `src/sync.rs` to a function that `encr keys sync` and `encr keys rotate` both use.
  Needs: question 5.
  Files: `src/sync.rs`, `src/cli/command.rs`, `src/main.rs`, `tests/maintainers.rs`.
  Check: An end-to-end test in `tests/maintainers.rs` with two maintainers with different key types.
  After `encr keys rotate`, `encr encrypt` uses the new epoch, and each maintainer can decrypt the tests of all epochs.
  A unit test in `src/sync.rs` shows that a keyring with a problem stops the rotation, and that no file changes.
- [ ] T5. Find the git directory as git does.
  Add a function that starts in the project directory and goes up to the first `.git`.
  If `.git` is a directory, the function gives this directory.
  If `.git` is a file, the function gives the directory in its `gitdir:` line.
  A relative path in this line is relative to the directory that contains the `.git` file.
  Do not use git or a git crate (see "Dependencies" in `docs/patterns.md`).
  Needs: question 6.
  Files: `src/paths.rs`.
  Check: Unit tests for a `.git` directory, for a subdirectory of a git repository, for a `.git` file with an absolute path and with a relative path, and for a directory outside a git repository.

### Group 2: The git directory

- [ ] T6. Put the backup directory and the lock file in `<git directory>/encryptest/`.
  Use the function of T5 in `backup_dir` of `src/run.rs`.
  Remove `paths::GIT_BACKUP_DIR`.
  In `docs/design.md`, remove the item about `.git` from "Limitations".
  Needs: T5, question 7.
  Files: `src/run.rs`, `src/paths.rs`, `docs/design.md`.
  Check: Unit tests in `src/run.rs` for a subdirectory of a git repository and for a `.git` file.
- [ ] T7. Add end-to-end tests for a git worktree and for a subdirectory of a git repository.
  In each test, the test command of `encr run` is `git status --porcelain --untracked-files=all`.
  Mark "Git worktree support" in `README.md`.
  Needs: T6.
  Files: `tests/run.rs`, `README.md`.
  Check: During `encr run`, `git status` shows no backup file and no lock file.
  After `encr run`, `git status --porcelain` gives no output.
- [ ] T8. Outside a git repository, put the lock file in a directory that git ignores.
  Update the tree in "Keyring" in `docs/design.md`.
  Needs: T6, question 8.
  Files: `src/run.rs`, `src/paths.rs`, `docs/design.md`.
  Check: A unit test in `src/run.rs` shows that the lock file is in a directory with a `.gitignore` file that contains `*`.

### Group 3: The sample repository and the documentation

- [ ] T9. Make the sample project and its GitHub Actions workflow.
  The workflow runs `encr ci --trusted` on `push` and `pull_request`, with the secret `ENCRYPTEST_KEY`.
  It does not use `pull_request_target`.
  An agent does not run the `encr` binary.
  Thus, the sample has plaintext tests, and its `README.md` gives the steps that the user does in T10.
  Needs: T1, T2, T3, questions 9, 10 and 11.
  Files: the sample files (see question 9).
  Check: The tests of the sample pass with the test command of the workflow.
  The workflow file has a `pull_request` trigger and no `pull_request_target` trigger.
- [ ] T10. The user encrypts the sample, adds the CI key as a maintainer, adds the secret `ENCRYPTEST_KEY` and pushes the sample.
  An agent cannot do this task.
  Needs: T9.
  Check: The GitHub Actions log of the sample shows the summary of `encr ci --trusted`.
  A search of the log for each line of a test body finds nothing.
- [ ] T11. Make "Limitations" in `docs/design.md` and "Feature completeness" in `README.md` agree with the tool.
  Add `encr keygen` and `encr keys rotate` to the list of commands in "Limitations".
  Needs: T1 to T8.
  Files: `docs/design.md`, `README.md`.
  Check: Each command and each item in "Limitations" agrees with the code and the tests.
  Each marked item in "Feature completeness" has a test.

### Order and shared files

This is a possible order.
A task in a step can start only when its questions have answers.

1. T1, T2, T3, T4 and T5 at the same time.
2. T6.
3. T7, T8 and T9 at the same time.
4. T10, and then T11.

These tasks change the same files:

- T1 and T4 add a command to `src/cli/command.rs` and to `src/main.rs`.
  The changes are near each other.
  Thus, expect a small merge conflict.
- T2 and T3 add a check to the start of `ci` in `src/run.rs`.
  T6 and T8 change `backup_dir` and `try_lock` in `src/run.rs`.
- T5, T6 and T8 change `src/paths.rs`.
- T2 and T3 change `tests/ci.rs`.
  T2 and T7 change `tests/run.rs`.
- T1 and T4 change the same item in "Limitations" in `docs/design.md`.
  Change this item only in T11.
- T2 and T7 change "Feature completeness" in `README.md`.

## Open questions

1. `encr keygen` writes `~/.config/encryptest/identity`.
   The CI key must not replace the personal key of the maintainer.
   Does `encr keygen` have an option for a different path or for stdout?
   Does it show the public key, and where (stdout or stderr)?
2. What does `encr keygen` do if the identity file exists: stop with an error, or replace the file with an option such as `--force`?
   Must the file have the permissions `0600`?
3. Must `CI` be exactly `true`, or does each value that is not empty start the guard?
   Other CI services set `CI=1`.
4. Which keys of `encryptest.toml` are security settings, and in which table?
   The docs give only the names "mode", "output mode", "network access" and "sandbox backend".
   At this time, `deny_unknown_fields` stops all commands if the file contains an unknown key.
   Must only `encr ci` stop, or all commands?
5. T4 assumes that `encr keys rotate` stops with an error if the keyring is not correct, as `encr keys sync` does.
   Is this correct?
6. Does encryptest read `GIT_DIR`, `GIT_WORK_TREE` and `GIT_CEILING_DIRECTORIES`, as git does?
   `docs/PLAN.md` gives only the search up to the first `.git`.
7. In a monorepo, two projects in one git repository use the same directory `<git directory>/encryptest/`.
   Thus, they use the same backup directory and the same lock.
   The backup paths are relative to the project directory.
   Thus, a restoration from one project can write the files of the other project to incorrect paths.
   Must the backup paths be relative to the work tree, or must each project have a subdirectory?
8. Outside a git repository, which directory contains the lock file?
   The lock file cannot be in `.encryptest/backup/`, because encryptest deletes this directory after each run.
   For example, `.encryptest/run/` can contain `lock`, `backup/` and a `.gitignore` file with `*`.
9. Where is the sample repository?
   It can be a different GitHub repository that the user makes, or a directory in this repository (for example `examples/sample/`) with a job in `.github/workflows/ci.yml`.
   The earlier increments did not have a sample.
10. How does the workflow of the sample install `encr` before the crate is on crates.io (increment 5)?
    For example, `cargo install --git https://github.com/gamgi/encryptest --rev <commit>`.
11. GitHub does not give secrets to a `pull_request` workflow from a fork.
    Thus, `encr ci` stops with the error "ENCRYPTEST_KEY is not set".
    Is this the correct behavior for the sample, or must the workflow skip `encr ci` for these pull requests?
