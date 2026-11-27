use std::{env, io};

use anyhow::anyhow;
use clap::Parser;

use super::command::{Cli, Command};

#[derive(Parser)]
struct Line {
    #[command(subcommand)]
    command: Command,
}

pub fn parse_line(line: &str) -> anyhow::Result<Command> {
    let words = shlex::split(line).ok_or_else(|| anyhow!("invalid quoting"))?;
    Ok(Line::try_parse_from(words)?.command)
}

pub fn chdir(cli: &Cli) -> io::Result<()> {
    match &cli.chdir {
        Some(dir) => env::set_current_dir(dir),
        None => Ok(()),
    }
}
