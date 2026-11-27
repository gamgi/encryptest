# Patterns

This file gives the conventions for the code of encryptest.

## Structure

```
src/
  main.rs         # Parses Cli, makes a Reader, sends each command to its handler.
  cli/
    command.rs    # The clap definitions. No logic.
    reader.rs     # Reader
    types.rs      # Common types with little or no logic.
    utils.rs      # Shared helpers
    ...
  lang/
    mod.rs        # Language trait, body classification, indentation.
    python.rs
    rust.rs
    ...
  ...
tests/
  fixtures/{python,rust}/  # Source files for snapshot tests.
  fixtures/keys/           # SSH keys for unit tests only.
  cli.rs                   # The trycmd harness for the encr binary.
  cli/                     # One <name>.toml file for each case.
```

An envelope is the encrypted block: the marker line and the payload.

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

### End-to-end tests

`tests/cli.rs` uses `trycmd` to test the `encr` binary.
Each case is a file `tests/cli/<name>.toml`.
Put the expected output in the `.toml` file, for example `stderr = '''...'''`, and not in `.stdout` or `.stderr` files.
Keep the number of cases small, and use unit tests to test the logic.

## Errors

This section is not complete.
