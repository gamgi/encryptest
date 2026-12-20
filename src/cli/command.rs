use std::path::PathBuf;

use clap::{ArgGroup, Args, Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(name = "encr", version)]
#[command(about = "Test encryption tool.")]
pub struct Cli {
    /// Start an interactive session
    #[arg(long)]
    pub repl: bool,

    /// Run as if encr was started in <dir>
    #[arg(short = 'C', long = "chdir", value_name = "dir")]
    pub chdir: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Clone, Debug, Subcommand)]
pub enum Command {
    #[command(about = format!("Create {} and the project key", crate::paths::CONFIG_FILE))]
    Init {
        /// Your maintainer name [default: the GitHub handle]
        #[arg(long, required_unless_present = "github")]
        name: Option<String>,

        #[command(flatten)]
        keys: KeySource,
    },

    /// Encrypt the tests in the files
    Encrypt {
        /// The files or directories
        #[arg(value_name = "path", default_value = ".")]
        paths: Vec<PathBuf>,

        // Guide users not to pass a personal key
        #[arg(short = 'i', long = "identity", hide = true, value_name = "path", value_parser = no_identity_for_encrypt)]
        identity: Option<String>,
    },

    /// Decrypt the tests in the files
    Decrypt {
        /// The files or directories
        #[arg(value_name = "path", default_value = ".")]
        paths: Vec<PathBuf>,

        #[command(flatten)]
        identity: Identity,
    },

    /// Show the encryption status of the tests
    Status {
        /// Stop with an error if a test is not encrypted
        #[arg(long)]
        check: bool,
    },

    /// Decrypt the tests, run the command and restore the files
    Run {
        /// Run in a sandbox (Linux only)
        #[arg(long, conflicts_with = "trusted")]
        hardened: bool,

        /// Run without a sandbox [default]
        #[arg(long)]
        trusted: bool,

        #[command(flatten)]
        sandbox: SandboxOptions,

        #[command(flatten)]
        identity: Identity,

        /// The test command
        #[arg(last = true, required = true, value_name = "cmd")]
        cmd: Vec<String>,
    },

    /// Decrypt the tests with ENCRYPTEST_KEY, run the command, restore the files and show only a summary
    #[command(group(ArgGroup::new("mode").required(true)))]
    Ci {
        /// Run in a sandbox (Linux only)
        #[arg(long, group = "mode")]
        hardened: bool,

        /// Run without a sandbox
        #[arg(long, group = "mode")]
        trusted: bool,

        #[command(flatten)]
        sandbox: SandboxOptions,

        /// The summary
        #[arg(
            long,
            env = "ENCRYPTEST_OUTPUT",
            value_name = "mode",
            default_value = "aggregated"
        )]
        output: Output,

        // Guide users not to pass --key
        #[arg(long, hide = true, value_parser = no_key_use_env)]
        key: Option<String>,

        /// The test command
        #[arg(last = true, required = true, value_name = "cmd")]
        cmd: Vec<String>,
    },

    /// Write the decrypted file to stdout, for the git diff driver
    #[command(hide = true)]
    Textconv {
        /// The file
        #[arg(value_name = "path")]
        file: PathBuf,

        #[command(flatten)]
        identity: Identity,
    },

    /// Make a new age identity file
    Keygen {
        /// Write the identity to <path> (- for stdout)
        #[arg(short = 'o', value_name = "path")]
        output: PathBuf,
    },

    /// Add or remove maintainers
    Maintainer {
        #[command(subcommand)]
        command: MaintainerCommand,
    },

    /// Manage the keyring
    Keys {
        #[command(subcommand)]
        command: KeysCommand,
    },
}

#[derive(Clone, Debug, Subcommand)]
pub enum MaintainerCommand {
    /// Add a maintainer or add keys to a maintainer
    Add {
        /// The maintainer name
        #[arg(value_name = "name")]
        name: String,

        #[command(flatten)]
        keys: KeySource,
    },

    /// Remove a maintainer
    Remove {
        /// The maintainer name
        #[arg(value_name = "name")]
        name: String,
    },
}

#[derive(Clone, Debug, Subcommand)]
pub enum KeysCommand {
    /// Encrypt the project keys to the keys in [maintainers], and rotate if a key was removed
    Sync {
        #[command(flatten)]
        identity: Identity,
    },

    /// Make a new project key for the current maintainers
    Rotate,
}

fn no_key_use_identity(_: &str) -> Result<String, String> {
    Err("there is no --key: give your private key file with -i/--identity".into())
}

fn no_identity_for_encrypt(_: &str) -> Result<String, String> {
    Err("encr encrypt does not use a personal key: it encrypts to .encryptest/keys/e<epoch>/public_key\n\
         these commands read a personal key: encr decrypt, encr run, encr keys sync and encr textconv"
        .into())
}

fn no_key_use_env(_: &str) -> Result<String, String> {
    Err("there is no --key: set ENCRYPTEST_KEY".into())
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Output {
    /// The result and the test counts
    Aggregated,
    /// Only the result
    Result,
}

#[derive(Clone, Copy, Debug, PartialEq, ValueEnum)]
pub enum Network {
    /// No network access
    None,
    /// The network of the host: the test command can send the decrypted tests to the internet
    Allow,
}

/// The options of hardened mode
#[derive(Clone, Debug, Args)]
pub struct SandboxOptions {
    /// The network access of the test command, only with --hardened
    #[arg(
        long,
        value_name = "access",
        default_value = "none",
        requires = "hardened",
        conflicts_with = "trusted"
    )]
    pub network: Network,

    /// Run <cmd> before decryption with network access, for example "cargo fetch", only with --hardened
    #[arg(
        long,
        value_name = "cmd",
        requires = "hardened",
        conflicts_with = "trusted"
    )]
    #[cfg_attr(not(target_os = "linux"), expect(dead_code))]
    pub setup: Option<String>,
}

/// The private personal key
#[derive(Clone, Debug, Args)]
pub struct Identity {
    /// Use the personal key in <path>
    #[arg(
        short = 'i',
        long = "identity",
        env = "ENCRYPTEST_IDENTITY",
        value_name = "path"
    )]
    pub path: Option<PathBuf>,

    // Guide users not to pass --key
    #[arg(long, hide = true, value_parser = no_key_use_identity)]
    key: Option<String>,
}

/// The public keys of a maintainer
#[derive(Clone, Debug, Args)]
#[group(required = true, multiple = true)]
pub struct KeySource {
    /// Add the public SSH keys of a GitHub user
    #[arg(long, value_name = "handle")]
    pub github: Option<String>,

    /// Add a public key (age1..., ssh-ed25519 or ssh-rsa)
    #[arg(long, value_name = "public key")]
    pub key: Vec<String>,

    /// Add the public keys in a file (age -R format, - for stdin)
    #[arg(long, value_name = "path")]
    pub key_file: Option<PathBuf>,
}
