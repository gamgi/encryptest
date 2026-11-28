# Patterns

This file gives the conventions for the code of encryptest.

## Structure

```
src/
  main.rs         # Parses Cli, makes a Reader, sends each command to its handler.
  config.rs       # Reads and writes encryptest.toml. Checks the maintainer names.
  envelope.rs     # Encrypts and decrypts one envelope: the marker line and the payload.
  keys.rs         # The keyring: makes the project key of an epoch and unlocks it with a personal key.
  crypt.rs        # encr encrypt and encr decrypt. Replaces the test bodies in a source.
  files.rs        # Finds the source files in the given paths.
  paths.rs        # The paths that contain the name of the tool. Use these paths and do not write the name.
  status.rs       # encr status.
  run.rs          # encr run. Decrypts on disk, runs the command and restores the files.
  sync.rs         # encr keys sync. Makes the keyring agree with [maintainers].
  cli/
    command.rs    # The clap definitions. No logic.
    reader.rs     # Reader
    init.rs       # encr init.
    maintainer.rs # encr maintainer add and encr maintainer remove.
    utils.rs      # Shared helpers
  lang/
    mod.rs        # The Test type, the language of a file, the envelope in a comment, indentation.
    rust.rs       # Tree-sitter grammar, finds the tests, writes and reads the encrypted body.
    python.rs     # The same as rust.rs, for Python.
tests/
  fixtures/rust/  # A Rust crate for snapshot tests and end-to-end tests.
  fixtures/python/ # A Python project for snapshot tests and end-to-end tests.
  fixtures/keys/  # Test keys only. See "Test keys".
  cli.rs          # The trycmd harness for the encr binary.
  cli/            # One <name>.toml file for each case.
  run.rs          # End-to-end tests for encr run on a copy of each fixture project.
  maintainers.rs  # End-to-end tests for maintainers with different key types and for key rotation.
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

### End-to-end tests

`tests/cli.rs` uses `trycmd` to test the `encr` binary.
Each case is a file `tests/cli/<name>.toml`.
Put the expected output in the `.toml` file, for example `stderr = '''...'''`, and not in `.stdout` or `.stderr` files.
Keep the number of cases small, and use unit tests to test the logic.

## Dependencies

Do not use git or a git crate to find the files.
Read the directories of the file system instead.

## Errors

The handlers return `anyhow::Result`.
`main` returns the error, and the process stops with exit code 1.
In `--repl` mode, `main` shows the error and reads the next command.

