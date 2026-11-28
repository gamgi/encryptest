mod cli;
#[allow(dead_code)]
mod config;
mod crypt;
#[allow(dead_code)]
mod envelope;
mod files;
#[allow(dead_code)]
mod keys;
#[allow(dead_code)]
mod lang;
mod run;
mod status;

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

    for cmd in Reader::from(&cli) {
        let result: Result<()> = match cmd {
            Command::Init { name, keys } => cli::init::init(name.as_deref(), &keys),
            Command::Encrypt { paths } => crypt::encrypt(&paths),
            Command::Decrypt { paths, identity } => {
                crypt::decrypt(&paths, identity.path.as_deref())
            }
            Command::Status { check } => status::status(check),
            Command::Run { identity, cmd, .. } => run::run(&cmd, identity.path.as_deref())
                .and_then(|code| match code {
                    0 => Ok(()),
                    code if cli.repl => Err(anyhow!("the command stopped with exit code {code}")),
                    code => std::process::exit(code),
                }),
        };
        match result {
            Err(e) if cli.repl => eprintln!("error: {e}"),
            result => result?,
        }
    }
    Ok(())
}
