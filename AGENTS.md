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