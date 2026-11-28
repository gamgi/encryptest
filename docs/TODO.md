# To do

This file gives the tasks of the current increment in `docs/PLAN.md`.
Each task is small and has a check that shows when it is complete.
When you complete a task, mark it in the same commit as the change.
Remove the completed tasks when the increment is complete.

## Increment 2

- [x] Encrypt and decrypt the project key with `ssh-ed25519` and `ssh-rsa` personal keys.
  Check: A unit test shows that an age key, an `ssh-ed25519` key and an `ssh-rsa` key unlock the same project key.
- [x] Read the public keys from `--key-file` and `--github` in `encr init`.
  Check: Unit tests read a key file and a GitHub key list.
  A `trycmd` case shows `encr init --key-file`.
- [x] Find the test functions and their bodies in Python files.
  Check: Snapshot tests on the fixture files.
  `encr decrypt` after `encr encrypt` gives the same bytes.
  The Python fixture project passes `encr run -- uv run --with pytest pytest`.
- [ ] Use `extend-include`, `extend-exclude` and `respect-gitignore` from `[files]`.
  Check: A unit test for each setting.
- [x] Implement `encr maintainer add` and `encr maintainer remove`.
  Check: A `trycmd` case shows the changed `encryptest.toml`.
  The comments in `encryptest.toml` do not change.
- [x] Check the integrity of the keyring, and implement `encr keys sync`.
  Check: `encr status` shows a missing `.recipients` file.
  After `encr keys sync`, a new maintainer can decrypt the tests of all epochs.
  After you remove a maintainer, `encr keys sync` rotates the project key.
- [ ] Add end-to-end tests for the exit criteria of increment 2 in `docs/PLAN.md`.
  Check: `cargo test` runs the tests, and they pass.

## Open questions

None.
