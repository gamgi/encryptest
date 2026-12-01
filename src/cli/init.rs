use std::{collections::BTreeMap, path::Path};

use anyhow::{Result, bail};

use super::{command::KeySource, key_source};
use crate::{config, keys, paths};

pub fn init(name: Option<&str>, source: &KeySource) -> Result<()> {
    let name = match (name, &source.github) {
        (Some(name), _) => name.to_string(),
        (None, Some(handle)) => handle.to_lowercase(),
        (None, None) => unreachable!("clap requires --name without --github"),
    };
    let path = Path::new(paths::CONFIG_FILE);
    if path.exists() {
        bail!("{} exists", paths::CONFIG_FILE);
    }
    config::check_name(&name)?;

    let public_keys = key_source::public_keys(source)?;
    let maintainers = BTreeMap::from([(name.clone(), public_keys.clone())]);
    keys::create_epoch(
        Path::new("."),
        config::Project::default().epoch,
        &maintainers,
    )?;
    config::create(path, &name, &public_keys)
}
