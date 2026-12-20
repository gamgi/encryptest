# Patterns

This file gives the conventions for the code of encryptest.

## Structure

```
src/
  main.rs         # Parses Cli, makes a Reader, sends each command to its handler.
  example.rs      # The encrypted example tests that README.md links to.
  config.rs       # Reads and writes encryptest.toml. Checks the maintainer names.
  envelope.rs     # Encrypts and decrypts one envelope: the marker line and the payload. Finds an encrypted data file.
  keys.rs         # The keyring: makes the project key of an epoch, reads all the keys of a personal key file, and unlocks each epoch with the key of a maintainer. Checks the keyring. encr keygen.
  crypt.rs        # encr encrypt, encr decrypt and encr textconv. Replaces the test bodies in a source, and encrypts the data files. The cache.
  files.rs        # Finds the test files and the data files in the given paths, with the [test-files] and [data-files] settings. Gives the kind of each file.
  paths.rs        # The paths that contain the name of the tool, the git directory and the run directory. Use these paths and do not write the name.
  status.rs       # encr status. Also shows the problems of the keyring.
  run.rs          # encr run and encr ci. Trusted mode decrypts the tests and the data files on disk, runs the command and restores the files. Hardened mode runs the setup command, decrypts the files in memory and runs the command in the sandbox.
  sandbox.rs      # Linux only. Checks that bubblewrap is available, starts the setup command in a sandbox and keeps its files, and starts the test command in a sandbox with the decrypted files in memfds.
  summary.rs      # Finds the result and the test counts in the output of cargo test and pytest.
  sync.rs         # encr keys sync and encr keys rotate. Makes the keyring agree with [maintainers], and rotates the project key.
  cli/
    mod.rs        # The modules of cli.
    command.rs    # The clap definitions. No logic.
    reader.rs     # Reader
    init.rs       # encr init.
    key_source.rs # Reads the public keys of --key, --key-file and --github.
    maintainer.rs # encr maintainer add and encr maintainer remove.
    utils.rs      # Shared helpers
  lang/
    mod.rs        # The Test type, the language of a file, the envelope in a comment, indentation.
    rust.rs       # Tree-sitter grammar, finds the tests, writes and reads the encrypted body.
    python.rs     # The same as rust.rs, for Python.
    snapshots/    # The insta snapshots of the parsers.
tests/
  fixtures/rust/   # A Rust crate for snapshot tests and end-to-end tests. data/ has a text data file and a binary data file.
  fixtures/python/ # A Python project with pytest tests, for snapshot tests and end-to-end tests. data/ is the same as in the Rust crate.
  fixtures/keys/   # Test keys only. See "Test keys".
  cli.rs           # The trycmd harness for the encr binary.
  cli/             # One <name>.toml file for each case, and <name>.in and <name>.out directories if the case needs files.
  common/mod.rs    # The shared helpers of run.rs, ci.rs, hardened.rs, maintainers.rs and crypt.rs: copy and encrypt a fixture project, run encr, encr ci and git.
  run.rs           # End-to-end tests for encr run on a copy of each fixture project. If the operating system is not Linux, --hardened stops with an error.
  ci.rs            # End-to-end tests for encr ci on a copy of each fixture project. If the operating system is not Linux, --hardened stops with an error.
  hardened.rs      # Linux only. End-to-end tests for encr run --hardened and encr ci --hardened, and the attacks of malicious code under test on the sandbox.
  maintainers.rs   # End-to-end tests for maintainers with different key types, for key rotation, for a passphrase key without a terminal, and for two keys in the default personal key file.
  crypt.rs         # End-to-end tests for encr decrypt and encr encrypt in a git repository, and for the git diff driver.
```

## CLI

`src/cli/command.rs` declares all arguments with the derive API of clap.
The doc comments become the help text.

```rust
#[derive(Parser)]
#[command(name = "encr", version)]
#[command(about = "Test encryption tool.")]
pub struct Cli {
    /// Run as if encr was started in <dir>
    #[arg(short = 'C', long = "chdir", value_name = "dir")]
    pub chdir: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Clone, Debug, Subcommand)]
pub enum Command {
    /// Initialize the project
    Init { name: String },
}
```

## Reader

`main` does not match on `cli.command`.
It makes a `Reader` from `Cli` and handles each command that the `Reader` gives:

```rust
fn main() {
    let cli = Cli::parse();
    for cmd in Reader::from(&cli) {
        match cmd {
            Command::Init { name } => ...,
        }
    }
}
```


## Tests

Put unit tests in a `#[cfg(test)] mod tests` block in the same file as the code.
Use `insta` for snapshot tests.
Snapshots replace each random payload with one `<payload>` line.

### Test keys

It is correct to commit public and private keys for tests.
These keys protect nothing.
Put all test keys in `tests/fixtures/keys/`.
The unit tests and the `trycmd` cases use the same keys.

These are the keys:

- `alice.key` and `bob.key` are age identity files.
- `carol.key` is an `ssh-ed25519` key, and `dave.key` is an `ssh-rsa` key.
- `dave.pem` is `dave.key` in the RSA PEM format.
- `erin.key` is an `ssh-ed25519` key with the passphrase `erin`.
- Each `.pub` file is the public key of an SSH key.

### End-to-end tests

`tests/cli.rs` uses `trycmd` to test the `encr` binary.
Each case is a file `tests/cli/<name>.toml`.
Put the expected output in the `.toml` file, for example `stderr = '''...'''`, and not in `.stdout` or `.stderr` files.
Keep the number of cases small, and use unit tests to test the logic.

A `decrypt_*` case needs a personal key.
`tests/cli.rs` runs each of these cases with `ENCRYPTEST_IDENTITY` set to a key in `tests/fixtures/keys/`.
To add a `decrypt_*` case, add it and its key to the list in `tests/cli.rs`.

`tests/run.rs`, `tests/ci.rs`, `tests/hardened.rs`, `tests/maintainers.rs` and `tests/crypt.rs` run the `encr` binary on a copy of a fixture project.
`tests/run.rs` and `tests/ci.rs` run the Python tests with `uv run --no-project --with pytest pytest`.
`tests/hardened.rs` uses only the Rust fixture project, because it has no dependencies, and the test command has no network access by default.
The test of `--setup "cargo fetch"` adds a dependency to a copy of this project, and downloads it.

### Tests on Linux

Agents write the code on macOS.
The tests of the sandbox have `#[cfg(target_os = "linux")]`.
On Linux, they fail if the sandbox is not available.
They do not skip.
Run them in the Linux VM with Ubuntu 24.04.
In the Linux VM, build with `CARGO_TARGET_DIR=target/linux`, so that the Linux build does not change the macOS build.
Each change to the Rust code must pass `cargo test` on macOS and in the Linux VM.

## Dependencies

Do not use git or a git crate to find the files.
Read the directories of the file system instead.

## Errors

The handlers return `anyhow::Result`.
`main` returns the error, and the process stops with exit code 1.
In `--repl` mode, `main` shows the error and reads the next command.

