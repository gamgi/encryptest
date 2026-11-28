use std::{collections::BTreeMap, path::Path};

use anyhow::{Result, bail};

use super::command::KeySource;
use crate::{config, keys, paths};

pub fn init(name: Option<&str>, keys: &KeySource) -> Result<()> {
    if keys.github.is_some() || keys.key_file.is_some() {
        bail!("--github and --key-file are not available yet: use --key");
    }
    let name = name.expect("clap requires --name without --github");
    let path = Path::new(paths::CONFIG_FILE);
    if path.exists() {
        bail!("{} exists", paths::CONFIG_FILE);
    }
    config::check_name(name)?;

    let config = config::Config {
        maintainers: BTreeMap::from([(name.to_string(), keys.key.clone())]),
        ..Default::default()
    };
    keys::create_epoch(Path::new("."), config.project.epoch, &config.maintainers)?;
    config::write(path, &config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_and_key_file_are_errors() {
        let keys = KeySource {
            github: Some("alice".into()),
            key: vec![],
            key_file: Some("keys.txt".into()),
        };
        let error = init(Some("alice"), &keys).unwrap_err();
        assert!(error.to_string().contains("use --key"), "{error}");
    }
}
