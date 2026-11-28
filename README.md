# Encryptest

[![Build status](https://github.com/gamgi/encryptest/actions/workflows/ci.yml/badge.svg)](https://github.com/gamgi/encryptest/actions)
[![AI: generated code](docs/img/ai-generated.png)](https://notbyhumans.fyi)

A language-agnostic CLI tool for encrypting tests in open-source projects to obstruct code laundering.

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
# Initialize config (encryptest.toml) and maintainer key (.encryptest/keys/)
# using --github public keys, a public --key, or a --key-file of public keys
encr init --github <github handle>

# Encrypt tests and commit
encr encrypt tests/
git commit -am "Encrypt tests"
```

An encrypted test looks like this:
```rust
#[test]
fn example_encrypted_test() {
    /* encrv0.1e3 - see README.md
    YWdlLWVuY3J5cHRpb24ub3JnL3YxCi0+IFgyNTUxOSBq
    */
}
```

The project maintainer can run the tests (language-agnostic):
```shell
encr run -- pytest
encr run -- cargo test
```

External contributors can't run encrypted tests locally, but a public CI can run the tests for them.
They can still contribute code and new tests, as those are encrypted using the public project key:

```shell
# Anyone can encrypt new tests
encr encrypt tests/
encr status
```

Only `encr decrypt`, `encr run` and `encr keys sync` read your private key.
Other commands never read your private keys.


## Threat model

Your best defense is always a proper license.

Encryptest can be run locally and in CI.
There are two modes of operation:

### Trusted mode

Trusted `encr run --trusted` protects against accidental exposure of encrypted tests.
Intended for running trusted contributions in a CI with public logs.

In this mode, `encr ci` replaces the test output (stdout, stderr) with a summary (test counts, or only pass/fail) (see [Output](docs/design.md#output)).
Tests are decrypted on-disk and process interruption (SIGKILL) may leave un-encrypted data until the next `encr` command restores it.
For now, the next `encr run` stops with an error instead, and you restore the files from the backup directory manually (see [Limitations](docs/design.md#limitations)).

Does not protect against:
* Malicious code under test (see [hardened mode](#hardened-mode))
* Malicious or former maintainers
* Malicious changes to encryptest configuration files

### Hardened mode

Hardened mode (planned) protects against malicious code exposing encrypted tests.
Intended for running untrusted contributions locally and in a CI with public logs.

In this mode, tests are run within a sandbox (Linux only).
Tests are decrypted in-memory and process interruptions (SIGKILL) should not leave un-encrypted data.
Test output (stdout, stderr) is replaced the same way as in trusted mode.
Network access is blocked by default.

Security settings (mode, network, sandbox backend) are only read from command-line options and environment variables, never from `encryptest.toml`.
This way, a pull request can't weaken them.

Does not protect against:
* Sandbox escaping
* Malicious or former maintainers
* Pull request code that runs outside the sandbox (for example in CI setup steps)
* Leaking a few bits per run through the test results
* Faked test results (run the tests locally before merging)

## Tips

Check the encryption status in a git pre-commit hook:
```shell
printf '#!/bin/sh\nexec encr status --check\n' > .git/hooks/pre-commit
chmod +x .git/hooks/pre-commit
```

## Feature completeness

This is experimental software.
It runs on Unix only, and many commands in this README are not available yet (see [Limitations](docs/design.md#limitations)).

<details>
<summary>Click here for the feature checklist</summary>

General:
- [ ] Support for Rust
- [ ] Support for Python
- [ ] Support for Javascript and Typescript
- [ ] Support for most common languages
- [ ] Configurable encryption level (test body, name)
- [x] Configurable file inclusion and exclusion
- [ ] Excluding single tests with a comment
- [ ] Automatically decrypting when running tests
- [ ] Recovery tools for interrupted operation
- [ ] Git integration (diff and merge drivers for encrypted tests)
- [ ] Guards against misuse in CI (`encr run` in CI, `--trusted` with `pull_request_target`)

Keys and encryption:
- [x] Encryption and decryption using project age key
- [x] Decrypting tests for editing (`encr decrypt`)
- [ ] Restoring files after SIGKILL (on the next `encr` command)
- [x] Checking encryption status
- [ ] Configurable comment style for encrypted tests
- [ ] SPDX license for encrypted tests
- [x] Support for adding maintainer with public key (`--key`)
- [x] Support for adding maintainer with key file (`--key-file`, `age -R` format)
- [x] Support for adding maintainer with public github key (ed25519)
- [x] Support for adding maintainer with public github key (ssh-rsa)
- [x] Support for removing maintainer (`encr maintainer remove <name>`)
- [ ] SSH personal keys and passphrases (local)
- [ ] Whole-file encryption (snapshots, golden files, fixtures)
- [ ] Encrypted test output for maintainers (`encr ci`)


Trusted mode:
- [ ] On-disk decryption and restoration
- [ ] Output aggregation (test counts, or only pass/fail)

Hardened mode:
- [ ] In-memory decryption
- [ ] Sandboxing
- [ ] Capability dropping (network)
- [ ] User-defined backend (firecracker, docker, ...)

Additional features:
- [ ] pyproject.toml support
- [ ] Cargo.toml support
- [ ] package.json support
- [ ] Steganographic encryption
- [ ] Fake tests
- [ ] Post-quantum project keys (ML-KEM hybrid)
- [ ] Git worktree support
- [ ] Color output (for example `encr status`)

</details>

## License

Licensed under either of

* Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
* MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
