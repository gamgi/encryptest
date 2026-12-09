# To do

This file gives the tasks of the current increment in `docs/PLAN.md`.
Each task is small and has a check that shows when it is complete.
When you complete a task, mark it in the same commit as the change.
Remove the completed tasks when the increment is complete.

## Increment 4

The tasks are in groups.
Different workers can do the tasks of one group at the same time, in different worktrees.
Start a task only when the tasks in its "Needs" line are complete.
"Files" gives the files that the task changes.
When a task changes the function of the tool, update `README.md` and `docs/design.md` in the same commit.

### Group 1: Tasks without dependencies

- [x] T1. Add `encr keygen -o <path>`.
  The option `-o` is necessary, and there is no default path.
  The command writes a new age identity to the file.
  `-o -` writes the identity to stdout, for example `encr keygen -o - | gh secret set ENCRYPTEST_KEY`.
  The file gets the permissions `0600`.
  If the file exists, the command stops with an error and does not change the file.
  There is no `--force`.
  The command writes the public key to stderr, with a note that tells the user to keep a backup of the identity.
  Without the identity, the user cannot decrypt the tests.
  Files: `src/cli/command.rs`, `src/main.rs`, `src/keys.rs`, `tests/cli/`.
  Check: A unit test makes a key file, and `keys::parse_identity` reads it.
  The unit test also shows the permissions `0600`, and an error for a file that exists.
  A `trycmd` case `tests/cli/keygen.toml` shows the output of `encr keygen -o -`.
- [x] T2. Add the guards.
  `encr run` stops with an error if the environment variable `CI` is set, and its value is not empty and not `false`.
  Thus, `CI=1` also starts the guard.
  `encr ci --trusted` stops with an error if `GITHUB_EVENT_NAME` is `pull_request_target`.
  The guards operate before the decryption.
  GitHub Actions sets `CI=true`.
  Thus, remove `CI` and `GITHUB_EVENT_NAME` from the environment of `encr` in `tests/common/mod.rs`.
  Mark "Guards against misuse in CI" in `README.md`.
  Files: `src/run.rs`, `tests/common/mod.rs`, `tests/run.rs`, `tests/ci.rs`, `README.md`.
  Check: An end-to-end test for each guard shows the error, and the files of the fixture project do not change.
  A unit test shows which values of `CI` start the guard.
- [x] T3. Give a clear error if `encryptest.toml` contains a security setting.
  The keys `mode`, `output`, `network` and `sandbox` in each table are security settings.
  The error gives the name of the key, and tells the user to give the setting as an option or as an environment variable.
  All commands stop, because `deny_unknown_fields` already stops all commands on an unknown key.
  This task changes only the error message.
  Files: `src/config.rs`.
  Check: A unit test in `src/config.rs` for each security setting, in the top level and in a table.
- [x] T4. Add `encr keys rotate`.
  It checks the keyring without a private key, makes `e<epoch+1>` for the current maintainers and updates `project.epoch`.
  If the keyring is not correct, it stops with an error and does not change a file.
  Move the rotation code of `src/sync.rs` to a function that `encr keys sync` and `encr keys rotate` both use.
  Files: `src/sync.rs`, `src/cli/command.rs`, `src/main.rs`, `tests/maintainers.rs`.
  Check: An end-to-end test in `tests/maintainers.rs` with two maintainers with different key types.
  After `encr keys rotate`, `encr encrypt` uses the new epoch, and each maintainer can decrypt the tests of all epochs.
  A unit test in `src/sync.rs` shows that a keyring with a problem stops the rotation, and that no file changes.
- [x] T5. Find the git directory as git does.
  Add a function that starts in the project directory and goes up to the first `.git`.
  If `.git` is a directory, the function gives this directory.
  If `.git` is a file, the function gives the directory in its `gitdir:` line.
  A relative path in this line is relative to the directory that contains the `.git` file.
  The function also gives the path of the project directory relative to the work tree.
  The work tree is the directory that contains `.git`.
  Do not read `GIT_DIR`, `GIT_WORK_TREE` and `GIT_CEILING_DIRECTORIES`.
  Do not use git or a git crate (see "Dependencies" in `docs/patterns.md`).
  Files: `src/paths.rs`.
  Check: Unit tests for a `.git` directory, for a subdirectory of a git repository, for a `.git` file with an absolute path and with a relative path, and for a directory outside a git repository.

### Group 2: The git directory

- [x] T6. Put the backup directory and the lock file of each project in its own subdirectory of `<git directory>/encryptest/`.
  The name of the subdirectory comes from the path of the project directory relative to the work tree (see T5).
  Choose a layout where the subdirectory of one project cannot be in, or be equal to, the backup directory of a different project.
  For example, a project directory can have the name `backup`.
  Write the layout in "Restoration" in `docs/design.md`.
  Use the function of T5 in `backup_dir` of `src/run.rs`.
  Remove `paths::GIT_BACKUP_DIR`.
  In `docs/design.md`, remove the item about `.git` from "Limitations".
  Needs: T5.
  Files: `src/run.rs`, `src/paths.rs`, `docs/design.md`.
  Check: Unit tests in `src/run.rs` for a subdirectory of a git repository and for a `.git` file.
  A unit test shows that two projects in one work tree use different subdirectories, also if one project directory has the name `backup`.
- [x] T7. Add end-to-end tests for a git worktree and for a subdirectory of a git repository.
  In each test, the test command of `encr run` is `git status --porcelain --untracked-files=all`.
  Mark "Git worktree support" in `README.md`.
  Needs: T6.
  Files: `tests/run.rs`, `README.md`.
  Check: During `encr run`, `git status` shows no backup file and no lock file.
  After `encr run`, `git status --porcelain` gives no output.
- [x] T8. Outside a git repository, put `lock` and `backup/` in `.encryptest/run/`.
  This directory contains a `.gitignore` file with `*`.
  Needs: T6.
  Files: `src/run.rs`, `src/paths.rs`.
  Check: A unit test in `src/run.rs` shows that the lock file and the backup directory are in `.encryptest/run/`, and that `.encryptest/run/.gitignore` contains `*`.

### Group 3: The sample and the documentation

- [x] T9. Write the CI rules in "CI" in `docs/design.md`.
  The CI job that has `ENCRYPTEST_KEY` must use a trusted `encr` binary, and it must not run code of the commit before `encr ci`.
  This repository does not run `encr ci` with a secret, because its code under test is `encr`.
  The sample repository is [gamgi/encryptest-example](https://github.com/gamgi/encryptest-example).
  `README.md` does not show CI usage yet, because trusted mode in CI is temporary.
  Needs: T1, T2.
  Files: `docs/design.md`, `docs/PLAN.md`, `README.md`.
  Check: Each `encr` command in "CI" agrees with `src/cli/command.rs`.
- [ ] T10. The user writes the CI workflow of gamgi/encryptest-example.
  The workflow obeys the rules in "CI" in `docs/design.md`: it installs a pinned `encr` before the checkout, uses no caches, pins the actions to a commit SHA, and runs `encr ci --trusted` on `push` to `main` and on pull requests from the same repository.
  It does not use `pull_request_target`.
  Then the user encrypts its tests, adds the CI key as the maintainer `ci`, adds the secret `ENCRYPTEST_KEY` to that repository and pushes.
  An agent cannot do this task.
  Needs: T9.
  Check: The GitHub Actions log shows the summary of `encr ci --trusted`.
  A search of the log for each line of a test body finds nothing.
- [x] T11. Make "Limitations" in `docs/design.md` and "Feature completeness" in `README.md` agree with the tool.
  Add `encr keygen` and `encr keys rotate` to the list of commands in "Limitations".
  Add to "Limitations" that encryptest does not read `GIT_DIR`, `GIT_WORK_TREE` and `GIT_CEILING_DIRECTORIES`.
  Needs: T1 to T8.
  Files: `docs/design.md`, `README.md`.
  Check: Each command and each item in "Limitations" agrees with the code and the tests.
  Each marked item in "Feature completeness" has a test.

### Order and shared files

This is a possible order:

1. T1, T2, T3, T4 and T5 at the same time.
2. T6.
3. T7, T8 and T9 at the same time.
4. T11, and then T10.

These tasks change the same files:

- T1 and T4 add a command to `src/cli/command.rs` and to `src/main.rs`.
  The changes are near each other.
  Thus, expect a small merge conflict.
- T2 changes `run` and `ci` in `src/run.rs`.
  T6 and T8 change `backup_dir` and `try_lock` in `src/run.rs`.
- T5, T6 and T8 change `src/paths.rs`.
- T2 and T7 change `tests/run.rs`.
- T1 and T4 change the same item in "Limitations" in `docs/design.md`.
  Change this item only in T11.
- T2 and T7 change "Feature completeness" in `README.md`.

## Open questions

None.
