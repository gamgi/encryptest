use std::{collections::BTreeMap, fs, path::Path};

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Config {
    #[serde(default)]
    pub project: Project,
    pub files: Option<Files>,
    pub encrypt: Option<Encrypt>,
    #[serde(default)]
    pub maintainers: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Project {
    pub epoch: u32,
}

impl Default for Project {
    fn default() -> Self {
        Self { epoch: 1 }
    }
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Files {
    pub extend_include: Vec<String>,
    pub extend_exclude: Vec<String>,
    pub respect_gitignore: bool,
}

impl Default for Files {
    fn default() -> Self {
        Self {
            extend_include: Vec::new(),
            extend_exclude: Vec::new(),
            respect_gitignore: true,
        }
    }
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Encrypt {
    pub parts: Vec<Part>,
    pub style: String,
    pub note: Option<String>,
    pub license: Option<String>,
}

impl Default for Encrypt {
    fn default() -> Self {
        Self {
            parts: vec![Part::Body],
            style: "block".into(),
            note: Some("encrypted test".into()),
            license: None,
        }
    }
}

#[derive(Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    Body,
    Name,
}

pub fn load(path: &Path) -> Result<Config> {
    fs::read_to_string(path)
        .map_err(anyhow::Error::from)
        .and_then(|text| parse(&text))
        .map_err(|e| anyhow!("{}: {e:#}", path.display()))
}

pub fn write(path: &Path, config: &Config) -> Result<()> {
    let text = toml::to_string(config)?;
    fs::write(path, text).with_context(|| format!("cannot write {}", path.display()))
}

fn parse(text: &str) -> Result<Config> {
    let config: Config = toml::from_str(text)?;
    for name in config.maintainers.keys() {
        check_name(name)?;
    }
    Ok(config)
}

// The name is also a file name in the keyring.
pub fn check_name(name: &str) -> Result<()> {
    let allowed = |c: char| matches!(c, 'a'..='z' | '0'..='9' | '_' | '-');
    if name.is_empty() || !name.chars().all(allowed) {
        bail!("maintainer name `{name}` is not valid: use only a-z, 0-9, _ and -");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use indoc::indoc;

    const EXAMPLE: &str = indoc! {r#"
        [project]
        epoch = 3                      # The epoch of the project key. The default is 1.

        [files]                        # Optional. The keys are the same as in ruff.
        extend-include = ["*.pyw"]
        extend-exclude = ["third_party", "examples/**/test_*.py"]
        respect-gitignore = true

        [encrypt]                      # Optional. See "Encryption".
        parts = ["body"]               # The parts of each test to encrypt: "body" and "name". The default is ["body"].
        style = "block"                # The comment style of the encrypted block. The default is "block".
        note = "see README.md"         # Text to add after the marker. The default is "encrypted test".
        license = "LicenseRef-Tests"   # The SPDX license expression of the encrypted tests.

        # To add maintainers, run `encr maintainer add`.
        [maintainers]                  # name = [personal public keys]
        alice = ["ssh-ed25519 AAAA... alice@laptop"]
        ci    = ["age1..."]
    "#};

    #[test]
    fn example_is_same_after_write() {
        let config = parse(EXAMPLE).unwrap();
        assert_eq!(config.project.epoch, 3);
        assert_eq!(config.maintainers["ci"], ["age1..."]);

        let path = crate::paths::temp("config.toml");
        write(&path, &config).unwrap();
        assert_eq!(load(&path).unwrap(), config);
    }

    #[test]
    fn empty_config_has_defaults() {
        let config = parse("").unwrap();
        assert_eq!(config.project.epoch, 1);
        assert_eq!(config.encrypt, None);
    }

    #[test]
    fn note_has_a_default() {
        let config = parse("[encrypt]\nstyle = \"block\"").unwrap();
        assert_eq!(config.encrypt.unwrap().note.unwrap(), "encrypted test");
        let config = parse("[encrypt]\nnote = \"see README.md\"").unwrap();
        assert_eq!(config.encrypt.unwrap().note.unwrap(), "see README.md");
    }

    #[test]
    fn bad_maintainer_names_are_errors() {
        for name in ["../x", "Alice"] {
            let error = parse(&format!("[maintainers]\n\"{name}\" = []")).unwrap_err();
            assert!(error.to_string().contains(name), "{error}");
        }
    }
}
