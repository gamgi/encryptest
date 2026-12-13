# To do

This file gives the tasks of the current increment in `docs/PLAN.md`.
Each task is small and has a check that shows when it is complete.
When you complete a task, mark it in the same commit as the change.
Remove the completed tasks when the increment is complete.

## Increment 6

### Small tasks

- [ ] `encr encrypt` keeps a test with the comment `encr-exclude` in plain text, in Rust and in Python.
  See "Encryption" in `docs/design.md`.
  The tool does not do this yet.
  `encr status --check` does not report this test.
  Remove the limitation about `encr-exclude` from "Limitations" in `docs/design.md`, and mark the feature in `README.md`.
  Check: unit tests for Rust and Python, and a `trycmd` case for `encr status --check`.
- [ ] Move the helpers that `tests/maintainers.rs` copies to `tests/common/mod.rs`.
  These helpers are `encr`, `run_captured`, `copy_dir`, `read_files`, `temp_dir` and the other helpers that are the same as in `tests/common/mod.rs`.
  Check: `tests/maintainers.rs` does not contain a copy of a helper in `tests/common/mod.rs`, and the tests pass.

### Data files

See "Data files" in `docs/design.md`.

- [ ] Rename the table `[files]` to `[test-files]`.
  Encryptest also reads `[files]` as `[test-files]`, but the documentation does not tell this.
  If `encryptest.toml` contains the two tables, each command stops with an error.
  The error messages give `test-files.extend-exclude`.
  Add an entry to `CHANGELOG.md`.
  Check: a unit test reads each of the two tables, and a unit test gives the error for the two tables.
- [ ] Add the table `[data-files]` with its defaults and the key `parts`.
  Check: a unit test gives the defaults, and a unit test gives an error for `parts = ["name"]`.
- [ ] `files::find` gives each file with its kind: test file or data file.
  A file in the two tables is a data file.
  A given file path in `data-files.include` is a data file, and other given file paths are test files.
  Check: unit tests in `src/files.rs`.
- [ ] `envelope` encrypts and decrypts bytes, and finds an encrypted data file with the conditions in "Data files".
  Check: unit tests for a file that is not UTF-8, and for a plain file that starts with a marker.
- [ ] `encr encrypt` and `encr decrypt` encrypt and decrypt the data files.
  The content of a file tells `encr decrypt` how to decrypt it.
  `encr encrypt` skips a given file that is already an encrypted data file.
  It stops with an error if a given test file contains no tests.
  Check: unit tests in `src/crypt.rs`.
- [ ] The cache keeps the ciphertext of an unchanged data file.
  Check: a unit test does `decrypt` and then `encrypt`, and the bytes do not change.
- [ ] `encr run` and `encr ci` decrypt the data files.
  The summary of `encr ci` is `decrypted N tests and M files`.
  Check: the end-to-end tests in `tests/run.rs` and `tests/ci.rs`.
- [ ] `encr run` gives the names of the files that changed during the run.
  Check: an end-to-end test changes a decrypted file in the test command.
- [ ] `encr status` gives the number of encrypted and plain data files.
  `encr status --check` stops with an error for a plain data file.
  Check: a `trycmd` case.
- [ ] The fixture projects have a text data file and a binary data file.
  Check: the end-to-end tests do `encr decrypt` and then `encr encrypt`, `encr run`, and `encr run` with SIGKILL, and then `git status` shows no changes.
- [ ] Update "Limitations" in `docs/design.md`, and mark "Whole-file encryption" in `README.md`.
  Check: the documents agree with the tool.

### Diff driver

See "Diff driver" in `docs/design.md`.

- [ ] Add the hidden command `encr textconv <path>`.
  It writes the decrypted file to stdout, as `encr decrypt` decrypts it, and it does not change files.
  It reads only the keyring, not `encryptest.toml`.
  It does not restore files and does not lock.
  If the file contains no envelope, it does not read a key.
  It does not ask for a passphrase.
  If it cannot decrypt, it writes the input without changes and the reason on stderr, and it exits with 0.
  A binary data file gives one line with the size and the SHA-256 hash.
  Check: unit tests for a test file, a text data file, a binary data file, a file without an envelope, and a key that cannot decrypt.
- [ ] `git diff` and `git log -p` show the plaintext of an encrypted test and of an encrypted data file.
  Check: an end-to-end test in `tests/crypt.rs` with `diff=encryptest` and `diff.encryptest.textconv`, with the key of a maintainer and without a key.
  Without a key, the output contains the ciphertext, and git exits with 0.
- [ ] Mark "Git diff driver" in `README.md`.
  Check: `README.md` and "Diff driver" in `docs/design.md` agree with the tool.

## Open questions

None.
