# Changelog

All notable changes to this project are documented in this file.

## [0.3.1] - 2026-12-25

### Added

- `encr run --hardened` and `encr ci --hardened` accept `--setup <cmd>`.
  The setup command runs before decryption, in a sandbox with network access, for example `--setup "cargo fetch"`.
  The test command sees the files that the setup command writes in the home directory and in the project directory.
- `encr run --hardened` and `encr ci --hardened` accept `--network none` and `--network allow`.
  The default is `none`.
  `encr ci --network allow` stops with an error in a `pull_request_target` workflow.
- `encr ci --hardened` stops with an error if `actions/checkout` saved its credentials in `.git/config`.
  Set `persist-credentials: false` in `actions/checkout`.

### Changed

- `encr encrypt` does not add `pass` after the encrypted block of a Python test.
  When `encr encrypt` encrypts a Python test again, it removes the `pass` line.
  The commands also read the encrypted tests with `pass` of version 0.3.0 and earlier.

### Security

- The sandbox does not show the keys of encryptest to the setup command and to the test command.
  `~/.ssh` and `~/.config/encryptest` are empty directories, and the personal key file of `-i` or `ENCRYPTEST_IDENTITY` is empty.

## [0.3.0] - 2026-12-19

### Added

- Hardened mode: `encr run --hardened` and `encr ci --hardened` run the test command in a bubblewrap sandbox.
  Hardened mode needs Linux and bubblewrap 0.10 or later.
  On other operating systems, `--hardened` stops with an error.
  The tests and the data files are decrypted in memory, and the files on disk do not change.
  The sandbox has no network access.
- `encr ci --hardened` can run in a `pull_request_target` workflow.

## [0.2.2] - 2026-12-15

### Added

- Whole-file encryption of data files (snapshots, golden files, fixtures) with `[data-files]` in `encryptest.toml`.
- A test with the comment `encr-exclude` stays in plain text.
- A git diff driver (`encr textconv`) shows the plaintext of encrypted tests and data files in `git diff`.
- `encr status` gives the number of plain data files, and `encr status --check` fails for a plain data file.
- `encr ci` gives the number of decrypted data files in its summary.
- `encr run` gives the names of the decrypted files that changed during the run.
- A personal key file can contain several age keys, for example one key for each project.

### Changed

- The table `[files]` in `encryptest.toml` is renamed to `[test-files]`.
  Rename the table in your `encryptest.toml`.
- The commands ask for the passphrase of an SSH personal key only if the key matches a maintainer.
- `encr encrypt -i` gives an error, because `encr encrypt` does not use a personal key.

### Fixed

- A directory pattern such as `data/` in `[test-files]` or `[data-files]` matches the files in the directory.

## [0.2.1] - 2026-12-12

### Fixed

- Yanked dependencies are updated: serde, serde_core, serde_derive, pin-project-lite and sha2.

## [0.2.0] - 2026-12-12

### Added

- Python support: test functions that pytest collects by default are encrypted.
- More Rust test attributes: `#[tokio::test]`, `#[rstest]`, `#[test_case]` and `#[async_std::test]`.
- SSH personal keys (`ssh-ed25519` and `ssh-rsa`).
  For a key with a passphrase, the passphrase is read from the terminal, only once per command.
- `encr init --key-file` and `encr init --github` to add maintainer keys from a file or from GitHub.
- `encr maintainer add` and `encr maintainer remove`.
- `encr keys sync` encrypts the project keys to the keys of all maintainers, and rotates the project key after a maintainer is removed.
- `encr keys rotate` makes a new project key.
- `encr keygen` makes a new age identity file.
- File inclusion and exclusion with `[files]` in `encryptest.toml`, and `respect-gitignore`.
- Integrity checks for the keyring.
- Guards against misuse in CI: `encr run` stops in CI, and `--trusted` stops with `pull_request_target`.
- Files are restored after SIGTERM and SIGHUP, and after SIGKILL on the next `encr` command.
- Unchanged tests keep their ciphertext after `encr decrypt` and `encr encrypt`, so git does not show them as changed.
- Git worktree support.

### Changed

- The marker of an encrypted test is now `encryptest 1e<epoch>` instead of `encrv0.1e<epoch>`.
  Tests encrypted with 0.1.0 are not recognized; decrypt them with 0.1.0 and encrypt them again.
- `encr encrypt` and `encr decrypt` operate on the whole project if no path is given.
- The backup directory and the lock file are in the git directory, or in `.encryptest/run/` outside a git repository.
- `encryptest.toml` with an unknown key or a security setting gives an error.
- An envelope with an unknown format version is not decrypted.
- Error messages tell what to do.

## [0.1.0] - 2026-11-28

### Added

- First release: `encr init`, `encr encrypt`, `encr decrypt`, `encr status` and `encr run --trusted` for Rust tests, with age keys.
