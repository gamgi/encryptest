# To do

This file gives the tasks of the current increment in `docs/PLAN.md`.
Each task is small and has a check that shows when it is complete.
When you complete a task, mark it in the same commit as the change.
Remove the completed tasks when the increment is complete.

## Increment 3

- [x] Restore the files after SIGTERM and SIGHUP.
  Check: Tests stop `encr run` with SIGTERM and with SIGHUP in a git repository.
  After each signal, `git status` shows no changes.
- [x] Restore the files after SIGKILL on the next `encr` command.
  Check: A test kills `encr run` with SIGKILL, and the next `encr` command restores the files.
  A unit test shows that a command does not restore the files of an `encr run` that continues to run.
- [x] Find the result and the test counts in the output of `cargo test` and `pytest`.
  Check: Unit tests for each output format, for two summaries and for a count that is too large.
- [x] Implement `encr ci --trusted` with `ENCRYPTEST_KEY` and the output modes `aggregated` and `result`.
  Check: On the Rust and Python fixture projects, the output of `encr ci --trusted` does not contain the plaintext of a test body.
  The test counts are correct.
  A test command that writes two summaries gives `unknown result`.

## Open questions

- A parametrized pytest test gives more passed tests than decrypted tests.
  Thus, `encr ci` gives `unknown result` for a project with parametrized tests.
  Which limit must replace the number of decrypted tests?
