# Contributing

Obey these rules when you change this project.

## Branches and pull requests

- Use the format `TYPE-NAME` for branch names, for example `feat-github-keys`.
  `NAME` is a short description in lowercase letters, with a hyphen between the words.
  The types are `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `tests`, `chore` and `examples`.
- Use the format `TYPE: DESCRIPTION` for pull request titles, for example `Feature: Add GitHub keys`.
  The pull request type is the branch type with a capital letter, but `feat` becomes `Feature`.

## Checks

Before you open a pull request, make sure that these conditions are true:

- `cargo test` shows no failures.
- `cargo fmt --check` shows no changes.
- `cargo clippy -- -D warnings` shows no warnings.

## Writing style

Use ASD-STE100 Simplified Technical English (STE) for these items:

- Code comments.
- All Markdown files, but not `README.md`.

In all Markdown files, write complete sentences.
Put each sentence on a separate line.

Do not use emoji in code, commit messages, pull requests and documentation.
This rule does not apply to the last line of pull request descriptions and comments.
