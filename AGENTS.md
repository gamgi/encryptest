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
This file also gives the writing style.

## Other rules

Obey these rules:

- Always add dependencies in a separate commit.
  This commit contains only the changes to `Cargo.toml` and `Cargo.lock`.
- Never run `cargo publish`.
  The user always publishes manually.
- Write short and simple commit messages.
  Give more information only if it is necessary.