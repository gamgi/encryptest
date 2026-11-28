use std::path::Path;

use anyhow::Result;

use super::{command::MaintainerCommand, key_source};
use crate::{config, paths};

pub fn maintainer(command: &MaintainerCommand) -> Result<()> {
    let path = Path::new(paths::CONFIG_FILE);
    match command {
        MaintainerCommand::Add { name, keys } => {
            config::add_keys(path, name, &key_source::public_keys(keys)?)?
        }
        MaintainerCommand::Remove { name } => config::remove_maintainer(path, name)?,
    }
    eprintln!("run encr keys sync to update the keyring");
    Ok(())
}
