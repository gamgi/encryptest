use std::io::{BufRead, BufReader, Lines, Stdin, stdin};

use super::command::{Cli, Command};
use super::utils::parse_line;

struct CommandReader {
    lines: Lines<BufReader<Stdin>>,
}

impl CommandReader {
    fn new() -> Self {
        Self {
            lines: BufReader::new(stdin()).lines(),
        }
    }
}

impl Iterator for CommandReader {
    type Item = Command;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let line = self.lines.next()?.ok()?;
            let line = line.trim().to_owned();
            if line.is_empty() {
                continue;
            }

            match parse_line(&format!("encr {line}")) {
                Ok(cmd) => return Some(cmd),
                Err(e) => {
                    eprintln!("{e}");
                    continue;
                }
            }
        }
    }
}

pub struct Reader {
    inner: Box<dyn Iterator<Item = Command>>,
}

impl From<&Cli> for Reader {
    fn from(cli: &Cli) -> Self {
        let command = cli.command.clone().into_iter();

        let inner: Box<dyn Iterator<Item = Command>> = match cli.repl {
            true => Box::new(command.chain(CommandReader::new())),
            false => Box::new(command),
        };

        Self { inner }
    }
}

impl Iterator for Reader {
    type Item = Command;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }
}
