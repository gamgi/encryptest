mod cli;
mod config;
mod crypt;
mod envelope;
mod example;
mod files;
mod keys;
mod lang;
mod paths;
mod run;
#[cfg(target_os = "linux")]
mod sandbox;
mod status;
mod summary;
mod sync;

use std::path::Path;

use anyhow::{Result, anyhow};
use clap::{CommandFactory, Parser};

use cli::{
    command::{Cli, Command},
    reader::Reader,
    utils,
};

fn main() -> Result<()> {
    let cli = Cli::parse();
    if cli.command.is_none() && !cli.repl {
        Cli::command().print_help().ok();
        return Ok(());
    }

    utils::chdir(&cli)?;
    // Git runs the diff driver also while encr run changes the files.
    if !matches!(cli.command, Some(Command::Textconv { .. })) {
        run::restore(Path::new("."))?;
    }

    for cmd in Reader::from(&cli) {
        let result: Result<()> = match cmd {
            Command::Init { name, keys } => cli::init::init(name.as_deref(), &keys),
            Command::Encrypt { paths, .. } => crypt::encrypt(Path::new("."), &paths),
            Command::Decrypt { paths, identity } => {
                crypt::decrypt(Path::new("."), &paths, identity.path.as_deref())
            }
            Command::Status { check } => status::status(check),
            Command::Run {
                hardened,
                sandbox,
                identity,
                cmd,
                ..
            } => run::run(&cmd, hardened.then_some(sandbox), identity.path.as_deref()).and_then(
                |code| match code {
                    0 => Ok(()),
                    code if cli.repl => Err(anyhow!("the command stopped with exit code {code}")),
                    code => std::process::exit(code),
                },
            ),
            Command::Ci {
                hardened,
                sandbox,
                output,
                cmd,
                ..
            } => run::ci(&cmd, hardened.then_some(sandbox), output).and_then(|code| match code {
                0 => Ok(()),
                _ if cli.repl => Err(anyhow!("the tests did not pass")),
                code => std::process::exit(code),
            }),
            Command::Textconv { file, identity } => {
                crypt::textconv(Path::new("."), &file, identity.path.as_deref())
            }
            Command::Keygen { output } => keys::keygen(&output),
            Command::Maintainer { command } => cli::maintainer::maintainer(&command),
            Command::Keys {
                command: cli::command::KeysCommand::Sync { identity },
            } => sync::sync(identity.path.as_deref()),
            Command::Keys {
                command: cli::command::KeysCommand::Rotate,
            } => sync::rotate(),
        };
        match result {
            Err(e) if cli.repl => eprintln!("error: {e:#}"),
            result => result?,
        }
    }
    Ok(())
}
