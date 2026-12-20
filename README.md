# Encryptest

[![Build status](https://github.com/gamgi/encryptest/actions/workflows/ci.yml/badge.svg)](https://github.com/gamgi/encryptest/actions)
[![Crates.io](https://img.shields.io/crates/v/encryptest.svg)](https://crates.io/crates/encryptest)
[![AI: generated code](docs/img/ai-generated.png)](https://notbyhumans.fyi)

A language-agnostic CLI tool for [encrypting tests](src/example.rs) in open-source projects to obstruct clean-room license laundering.

Your tests are a compact specification for a clean-room recreation of your software project.
Encrypting them may obstruct code laundering (but won't guarantee anything).

**With Encryptest you can commit encrypted tests, run your CI in public, accept (limited) external contributions, and let your core maintainers read and write tests normally.**


## Disclaimer

This repository contains AI-generated code based on human crafted specifications.

## Installation

```shell
cargo install encryptest  # installs the `encr` command
```

## Usage

The project maintainer initializes the repository, and encrypts the unpublished tests:
```shell
# Initialize configuration and maintainer key (eg. using file or GitHub public keys)
encr init --name <your name> --key-file <public key path>
encr init --github <github nick>

# Encrypt the plain-text tests
encr encrypt

# Commit
git commit -am "Encrypt tests"
```

An encrypted test looks like this:
```rust
#[test]
fn example_encrypted_test() {
    /* encryptest 1e3 - see README.md
    YWdlLWVuY3J5cHRpb24ub3JnL3YxCi0+IFgyNTUxOSBq
    */
}
```

The project maintainer can run the tests (language-agnostic):
```shell
# Decrypt tests temporarily and start your runner
encr run -- pytest
encr run -- cargo test
```

External contributors can't run the encrypted tests locally, but a public CI can run the tests for them.
They can still contribute code and new tests, as those are encrypted using the public project key:

```shell
# Anyone can encrypt new tests
encr encrypt
encr status
```

Only `encr decrypt`, `encr run`, `encr keys sync` and the git diff driver (`encr textconv`) read your private key.
Other commands never read your private keys.

### Usage in CI

Generate a key pair for the CI, and add it as a maintainer:
```shell
encr keygen -o ci.key  # prints the public key (age1...)
encr maintainer add ci --key age1...
encr keys sync
```

Store the contents of `ci.key` as a repository secret named `ENCRYPTEST_KEY`, then delete `ci.key`.

To run the tests of pull requests from forks on GitHub, use a `pull_request_target` workflow with `encr ci --hardened`.
See the [sample workflow](https://github.com/gamgi/encryptest-example/blob/main/.github/workflows/ci.yml), and the [rules for the CI job](docs/design.md#ci) that keep your key safe.

## Threat model

Your best defense is always a proper license.

That said, encrypting your tests may obstruct clean-room recreation.
Encryptest is inteded for open source projects with a public CI.

### Overview

Encryptest protects your tests at rest: in the repository, on the remote, and in every clone and backup.
Once decrypted (data in use: `encr decrypt`, `encr run`, `encr ci`, `git diff` with the diff driver), the plaintext is protected only as described below.

Encryptest can run your tests locally and in CI (without exposing the encrypted tests).
There are two modes of operation: trusted and hardened mode.

| Threat | Trusted mode (use locally) | Hardened mode (use in CI) |
| -- | -- | -- |
| Accidental exposure of encrypted tests (PR) † | ☑ | ☑ |
| Malicious code under test (PR) |  | ☑ |
| Malicious changes to configuration files (PR) |  | ☑ |
| Malicious code that escapes sandbox (PR) |  |  |
| Side-channel attacks (PR) †† | N/A | partially |

† The output can be redacted or aggregated.  
†† The test summary is intended to leak as few bits of information as is practical.

Encrypted data files (snapshots, golden files, fixtures) keep their names and approximate sizes visible.
Don't use them to store secrets.

Encryptest can't protect you from:
* Malicious code that escapes sandbox (PR)
* Faked test results (PR)
* Incorrectly configured CI
* Former maintainers

### Trusted mode

Trusted `encr run --trusted` protects against accidental exposure of encrypted tests.
Intended for running trusted contributions in a CI with public logs.

In this mode, `encr ci` replaces the test output (stdout, stderr) with a summary (test counts, or only pass/fail) (see [Output](docs/design.md#output)).
Tests are decrypted on-disk and process interruption (SIGKILL) may leave un-encrypted data until the next `encr` command restores it.

### Hardened mode

Hardened mode (`--hardened`) protects against malicious code exposing encrypted tests.
Intended for running untrusted contributions locally and in a CI with public logs.

In this mode, tests are run within a [bubblewrap](https://github.com/containers/bubblewrap) sandbox (see [Sandbox](docs/design.md#sandbox)).
Tests are decrypted in-memory and process interruptions (SIGKILL) should not leave un-encrypted data.
In `encr ci`, test output (stdout, stderr) is replaced the same way as in trusted mode.
The tests have no network access by default (`--network allow` enables it, but then malicious code can send your tests anywhere).
To get dependencies, use `--setup`, which runs a command with network access before decryption (see [Setup command](docs/design.md#setup-command)):
```shell
encr run --hardened --setup "cargo fetch" -- cargo test
```

Hardened mode needs Linux and bubblewrap 0.10 or later.

Security settings (mode, output mode, network, sandbox backend) are only read from command-line options and environment variables, never from `encryptest.toml`.
This way, a pull request can't weaken them.

## Tips

Check the encryption status in a git pre-commit hook:
```shell
printf '#!/bin/sh\nexec encr status --check\n' > .git/hooks/pre-commit
chmod +x .git/hooks/pre-commit
```

Show the plaintext changes of encrypted tests and data files in `git diff`, `git log -p`, `git show` and `git blame` (see [Diff driver](docs/design.md#diff-driver)):
```shell
# Once per repository: match your [test-files] and [data-files]
printf '*.rs diff=encryptest\ntest_*.py diff=encryptest\n**/snapshots/*.snap diff=encryptest\n' >> .gitattributes

# Once per clone
git config diff.encryptest.textconv "encr textconv"
```

## Feature completeness

This is experimental software.
It runs on Unix only, and some features in this README are not available yet (see [Limitations](docs/design.md#limitations)).

<details>
<summary>Click here for the feature checklist</summary>

General:
- [x] Support for Rust
- [x] Support for Python
- [ ] Support for Javascript and Typescript
- [ ] Support for most common languages
- [ ] Configurable encryption level (test body, name)
- [x] Configurable file inclusion and exclusion
- [x] Excluding single tests with a comment
- [x] Automatically decrypting when running tests
- [x] Automatic restoration after interruption
- [x] Git diff driver for encrypted tests and data files
- [ ] Git merge driver for encrypted tests and data files
- [x] Guards against misuse in CI (`encr run` in CI, `--trusted` with `pull_request_target`)

Keys and encryption:
- [x] Encryption and decryption using project age key
- [x] Decrypting tests for editing (`encr decrypt`)
- [x] Keeping the ciphertext of unchanged tests after `encr decrypt` and `encr encrypt`
- [x] Restoring files after SIGKILL (on the next `encr` command)
- [x] Checking encryption status
- [ ] Configurable comment style for encrypted tests
- [ ] SPDX license for encrypted tests
- [x] Support for adding maintainer with public key (`--key`)
- [x] Support for adding maintainer with key file (`--key-file`, `age -R` format)
- [x] Support for adding maintainer with public github key (ed25519)
- [x] Support for adding maintainer with public github key (ssh-rsa)
- [x] Support for removing maintainer (`encr maintainer remove <name>`)
- [x] Generating age keys (`encr keygen`)
- [x] Project key rotation (`encr keys rotate`, and on `encr keys sync` after removing a maintainer)
- [x] SSH personal keys and passphrases (local)
- [x] Several age keys in one personal key file
- [x] Whole-file encryption (snapshots, golden files, fixtures)
- [ ] Encrypted test output for maintainers (`encr ci`)


Trusted mode:
- [x] On-disk decryption and restoration
- [x] Output aggregation (test counts, or only pass/fail)

Hardened mode:
- [x] In-memory decryption
- [x] Sandboxing
- [x] Capability dropping (network)
- [x] Setup command for dependencies (`--setup`)
- [ ] User-defined backend (firecracker, docker, ...)

Additional features:
- [ ] pyproject.toml support
- [ ] Cargo.toml support
- [ ] package.json support
- [ ] Steganographic encryption
- [ ] Fake tests
- [ ] Post-quantum project keys (ML-KEM hybrid)
- [x] Git worktree support
- [ ] Color output (for example `encr status`)

</details>

## License

Licensed under either of

* Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
* MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
