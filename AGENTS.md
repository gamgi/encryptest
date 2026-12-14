# Agent instructions

Encryptest is a command-line tool that encrypts the tests of a software project.
The tool is written in Rust.
The tool can encrypt tests in all programming languages.

## Before you change the code

1. Read `README.md`.
   This file gives the usage, the threat model and the list of features.
2. Read `docs/design.md`.
   This file gives the configuration, the keys and the keyring.
3. If you change the function of the tool, update these two files.
4. Read `docs/patterns.md`.
   This file gives the structure of the code and the conventions.

## Plan and tasks

1. Read `docs/PLAN.md`.
   This file gives the increments of the project.
2. Read `docs/TODO.md`.
   This file gives the tasks of the current increment.
3. When you complete a task, update `docs/TODO.md` in the same commit.
4. When a feature works and has tests, mark it in "Feature completeness" in `README.md` in the same commit.
   Do not mark a feature that is only partly complete.
5. Do not do two tasks in parallel if they change the same source file, for example `src/crypt.rs`.
   Do these tasks one after the other.
   Parallel tasks all change `docs/TODO.md`.
   Thus, rebase on `main` before you merge, and keep the marks of the other tasks.

## Simplicity

Write simple and clear code.
Obey these rules:

- Write the simplest implementation that is correct.
  Do not add code or options for a possible future need.
- Fewer lines are better, but clarity is more important.
  If you can remove code and the tool still works, remove it.
- Use clear names instead of comments.
- Write a comment only if the code cannot show the reason.
  Do not write a comment that tells what the code does.
- Write `///` doc comments where they are usual in Rust, but only if they add to the name.
  Keep them to one line.
  The doc comments in `src/cli/command.rs` are the help text, so they are necessary.

## Contributing

Obey the rules in `CONTRIBUTING.md`.
Write code comments and Markdown files in ASD-STE100 Simplified Technical English, but not `README.md`.
Before you commit a change to these items, examine each new sentence for STE.
After you edit a Markdown file, read the diff.
Make sure that each sentence and each list item starts on a new line, and that the blank lines between paragraphs stay.

## Other rules

Obey these rules:

- Always add dependencies in a separate commit.
  This commit contains only the changes to `Cargo.toml` and `Cargo.lock`.
- Never run `cargo publish`.
  The user always publishes manually.
- After the user tags or publishes a commit, never change that commit.
  Add new commits on top of it.
- Write short and simple commit messages.
  Give more information only if it is necessary.
- In shell commands, do not use shell variables (also not `$?`), `$(...)`, backticks, heredocs or loops.
  Do not use `cd` before `git`.
  These commands stop for a permission prompt.
  Do not run the `encr` binary manually.
  The end-to-end tests are the evidence that a command works.
  Write files with the file tools.
  Put temporary files in `target/`, and give their full paths.
- Do not remove a git worktree.
  This operation goes out of the sandbox.
  The user removes the worktrees.
- A CI job that has `ENCRYPTEST_KEY` must never run code of the commit under test before `encr ci`.
  It must never build `encr` from that commit (see "CI" in `docs/design.md`).
  Do not add such a job to this repository.