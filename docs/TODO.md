# To do

This file gives the tasks of the current increment in `docs/PLAN.md`.
Each task is small and has a check that shows when it is complete.
When you complete a task, mark it in the same commit as the change.
Remove the completed tasks when the increment is complete.

## Increment 1

- [ ] Add `.github/workflows/ci.yml` with the checks in `CONTRIBUTING.md` on Linux.
  Check: The workflow passes on `main`, and the badge in `README.md` shows the status.
- [x] Add a fixture Rust project in `tests/fixtures/rust/`.
  Check: `cargo test` passes in the fixture project.
- [x] Read and write `encryptest.toml`.
  Check: A unit test reads the example in `docs/design.md` and writes it again.
  A unit test shows that the tool stops with an error for the maintainer names `../x` and `Alice`.
- [x] Implement `encr init --key <public key>`.
  Check: A `trycmd` case shows the new `encryptest.toml` and `.encryptest/keys/e1/`.
- [x] Encrypt and decrypt the envelope with the project key.
  Check: A unit test encrypts and decrypts a body, and gets the same bytes.
- [x] Find the test functions and their bodies in Rust files.
  Check: Snapshot tests on the fixture files.
- [x] Implement `encr encrypt <path>...` and `encr decrypt <path>...`.
  Check: `encr decrypt` after `encr encrypt` gives the same bytes as the original file.
- [x] Implement `encr status` and `encr status --check`.
  Check: `--check` stops with an error if a test is not encrypted.
- [x] Implement `encr run --trusted -- <cmd>` with backup and restoration.
  Check: After `encr run -- cargo test`, `git status` shows no changes.

## Open questions

- The body of an encrypted test is empty.
  Thus, a test with `#[should_panic]` fails if it runs without decryption.
  But `docs/design.md` says that an encrypted test passes if it runs without decryption.
  Which of the two behaviors is correct?
