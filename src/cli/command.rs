use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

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
    /// Create encryptest.toml and the project key
    Init {
        /// Your maintainer name [default: the GitHub handle]
        #[arg(long, required_unless_present = "github")]
        name: Option<String>,

        #[command(flatten)]
        keys: KeySource,
    },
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
