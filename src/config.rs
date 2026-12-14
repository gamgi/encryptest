use std::{collections::BTreeMap, fs, path::Path};

use anyhow::{Context, Result, anyhow, bail};
use serde::Deserialize;
use toml_edit::{Array, DocumentMut, Table};

#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub project: Project,
    #[serde(rename = "test-files", alias = "files")]
    pub test_files: Option<Files>,
    #[serde(rename = "data-files")]
    pub data_files: Option<DataFiles>,
    pub encrypt: Option<Encrypt>,
    #[serde(default)]
    pub maintainers: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Project {
    pub epoch: u32,
}

impl Default for Project {
    fn default() -> Self {
        Self { epoch: 1 }
    }
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Files {
    pub include: Vec<String>,
    pub extend_include: Vec<String>,
    pub exclude: Vec<String>,
    pub extend_exclude: Vec<String>,
    pub respect_gitignore: bool,
}

impl Default for Files {
    fn default() -> Self {
        Self {
            include: vec!["*.rs".into(), "test_*.py".into(), "*_test.py".into()],
            extend_include: Vec::new(),
            exclude: vec![".*/".into(), "target/".into()],
            extend_exclude: Vec::new(),
            respect_gitignore: true,
        }
    }
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct DataFiles {
    pub include: Vec<String>,
    pub extend_include: Vec<String>,
    pub exclude: Vec<String>,
    pub extend_exclude: Vec<String>,
    pub respect_gitignore: bool,
    pub parts: Vec<DataPart>,
}

impl Default for DataFiles {
    fn default() -> Self {
        Self {
            include: Vec::new(),
            extend_include: Vec::new(),
            exclude: vec![".*/".into(), "target/".into()],
            extend_exclude: Vec::new(),
            respect_gitignore: true,
            parts: vec![DataPart::Content],
        }
    }
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DataPart {
    Content,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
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

#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    Body,
    Name,
}

pub fn load(path: &Path) -> Result<Config> {
    if !path.exists() {
        bail!(
            "{} not found: run encr init, or run encr in the project directory",
            path.display()
        );
    }
    fs::read_to_string(path)
        .map_err(anyhow::Error::from)
        .and_then(|text| parse(&text))
        .map_err(|e| anyhow!("{}: {e:#}", path.display()))
}

const NEW_FILE: &str = "# To add maintainers, run `encr maintainer add`.
[maintainers]
";

/// Writes a new file with the first maintainer.
pub fn create(path: &Path, name: &str, keys: &[String]) -> Result<()> {
    fs::write(path, NEW_FILE).with_context(|| format!("cannot write {}", path.display()))?;
    add_keys(path, name, keys)
}

const SECURITY_SETTINGS: [&str; 4] = ["mode", "output", "network", "sandbox"];

// A pull request can change encryptest.toml, so the file must not change the security settings.
fn check_security_settings(text: &str) -> Result<()> {
    let top: toml::Table = toml::from_str(text)?;
    let tables = top
        .iter()
        .filter(|(name, _)| *name != "maintainers")
        .filter_map(|(name, value)| Some((format!("{name}."), value.as_table()?)));
    for (prefix, table) in std::iter::once((String::new(), &top)).chain(tables) {
        if let Some(key) = SECURITY_SETTINGS.iter().find(|k| table.contains_key(**k)) {
            bail!(
                "`{prefix}{key}` is a security setting: give it as an option or as an environment variable"
            );
        }
    }
    Ok(())
}

fn parse(text: &str) -> Result<Config> {
    check_security_settings(text)?;
    let config: Config = toml::from_str(text)?;
    for name in config.maintainers.keys() {
        check_name(name)?;
    }
    Ok(config)
}

/// Adds the keys that `name` does not have yet, and adds `name` if it is not a maintainer.
pub fn add_keys(path: &Path, name: &str, keys: &[String]) -> Result<()> {
    check_name(name)?;
    for key in keys {
        crate::keys::parse_recipient(key)?;
    }
    let existing = load(path)?.maintainers.remove(name).unwrap_or_default();
    let new_keys: Vec<&String> = keys.iter().filter(|k| !existing.contains(k)).collect();
    if new_keys.is_empty() {
        bail!("maintainer {name} already has these keys");
    }
    edit(path, |maintainers| {
        match maintainers
            .get_mut(name)
            .and_then(|item| item.as_array_mut())
        {
            Some(array) => array.extend(new_keys),
            None => {
                maintainers.insert(name, toml_edit::value(Array::from_iter(new_keys)));
            }
        }
    })
}

pub fn remove_maintainer(path: &Path, name: &str) -> Result<()> {
    let maintainers = load(path)?.maintainers;
    if !maintainers.contains_key(name) {
        bail!("{name} is not a maintainer");
    }
    if maintainers.len() == 1 {
        bail!("cannot remove the last maintainer");
    }
    edit(path, |maintainers| {
        maintainers.remove(name);
    })
}

/// Changes `[maintainers]` and keeps the comments and the format of the file.
fn edit(path: &Path, change: impl FnOnce(&mut Table)) -> Result<()> {
    let mut doc: DocumentMut = fs::read_to_string(path)?.parse()?;
    let maintainers = doc["maintainers"]
        .or_insert(toml_edit::table())
        .as_table_mut()
        .with_context(|| {
            format!(
                "{}: write [maintainers] as a table, not as an inline table",
                path.display()
            )
        })?;
    change(maintainers);
    fs::write(path, doc.to_string()).with_context(|| format!("cannot write {}", path.display()))
}

// The name is also a file name in the keyring.
pub fn check_name(name: &str) -> Result<()> {
    let allowed = |c: char| matches!(c, 'a'..='z' | '0'..='9' | '_' | '-');
    if name.is_empty() || !name.chars().all(allowed) {
        bail!("maintainer name `{name}` is not valid: use only a-z, 0-9, _ and -");
    }
    Ok(())
}

/// Sets `project.epoch` in the file, and keeps the comments and the format.
pub fn set_epoch(path: &Path, epoch: u32) -> Result<()> {
    let text =
        fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    let mut document: DocumentMut = text
        .parse()
        .map_err(|e| anyhow!("{}: {e}", path.display()))?;
    let new_text = match document.get_mut("project") {
        // toml_edit puts a new table last, but [project] must be first.
        None => format!("[project]\nepoch = {epoch}\n\n{text}"),
        Some(project) => {
            let item = &mut project["epoch"];
            match item.as_value_mut() {
                Some(value) => {
                    let decor = value.decor().clone();
                    *value = i64::from(epoch).into();
                    *value.decor_mut() = decor;
                }
                None => *item = toml_edit::value(i64::from(epoch)),
            }
            document.to_string()
        }
    };
    fs::write(path, new_text).with_context(|| format!("cannot write {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use indoc::indoc;

    const EXAMPLE: &str = indoc! {r#"
        [project]
        epoch = 3                      # The epoch of the project key. The default is 1.

        [test-files]                   # Optional. The keys are the same as in ruff.
        include = ["*.rs", "test_*.py", "*_test.py"]  # The default is ["*.rs", "test_*.py", "*_test.py"].
        extend-include = ["*.pyw"]
        exclude = [".*/", "target/"]   # The default is [".*/", "target/"].
        extend-exclude = ["third_party", "examples/**/test_*.py"]
        respect-gitignore = true

        [data-files]                   # Optional. See "Data files". The keys are the same as in [test-files], and also parts.
        include = ["**/snapshots/*.snap", "tests/golden/**"]  # The default is [].
        exclude = [".*/", "target/"]   # The default is [".*/", "target/"].
        respect-gitignore = true
        parts = ["content"]            # The parts of each data file to encrypt. The default and the only value is ["content"].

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
    fn example_is_parsed() {
        let config = parse(EXAMPLE).unwrap();
        assert_eq!(config.project.epoch, 3);
        assert_eq!(config.maintainers["ci"], ["age1..."]);
    }

    const AGE_KEY: &str = "age10zvlwpuft3s9ak5ftzkymsspcgl3pzusmn8xhal4s7sfq60gtcvq2ls8e8";
    const SSH_KEY: &str = include_str!("../tests/fixtures/keys/carol.key.pub");

    fn example_file(name: &str) -> std::path::PathBuf {
        let path = crate::paths::temp(name);
        fs::write(&path, EXAMPLE).unwrap();
        path
    }

    #[test]
    fn add_keeps_the_comments() {
        let path = example_file("add.toml");
        add_keys(&path, "carol", &[SSH_KEY.trim().to_string()]).unwrap();
        let expected = format!("{EXAMPLE}carol = [\"{}\"]\n", SSH_KEY.trim());
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
    }

    #[test]
    fn add_appends_only_the_new_keys() {
        let path = example_file("append.toml");
        let ssh_key = SSH_KEY.trim().to_string();
        add_keys(&path, "ci", &[AGE_KEY.to_string()]).unwrap();
        add_keys(&path, "ci", &[AGE_KEY.to_string(), ssh_key.clone()]).unwrap();
        let expected = EXAMPLE.replace(
            r#"ci    = ["age1..."]"#,
            &format!(r#"ci    = ["age1...", "{AGE_KEY}", "{ssh_key}"]"#),
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
    }

    #[test]
    fn remove_keeps_the_comments() {
        let path = example_file("remove.toml");
        remove_maintainer(&path, "alice").unwrap();
        let expected = EXAMPLE.replace("alice = [\"ssh-ed25519 AAAA... alice@laptop\"]\n", "");
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
    }

    #[test]
    fn edit_errors_do_not_change_the_file() {
        let path = example_file("errors.toml");
        add_keys(&path, "ci", &[AGE_KEY.to_string()]).unwrap();
        let before = fs::read_to_string(&path).unwrap();
        let errors = [
            remove_maintainer(&path, "bob").unwrap_err(),
            add_keys(&path, "ci", &[AGE_KEY.to_string()]).unwrap_err(),
            add_keys(&path, "bob", &["age1bad".to_string()]).unwrap_err(),
            add_keys(&path, "Bob", &[AGE_KEY.to_string()]).unwrap_err(),
        ];
        let messages = errors.map(|e| e.to_string());
        assert_eq!(messages[0], "bob is not a maintainer");
        assert_eq!(messages[1], "maintainer ci already has these keys");
        assert!(messages[2].ends_with(": age1bad"), "{}", messages[2]);
        assert!(
            messages[3].contains("`Bob` is not valid"),
            "{}",
            messages[3]
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), before);
    }

    #[test]
    fn last_maintainer_cannot_be_removed() {
        let path = crate::paths::temp("last.toml");
        fs::write(&path, "[maintainers]\nalice = []\n").unwrap();
        let error = remove_maintainer(&path, "alice").unwrap_err();
        assert_eq!(error.to_string(), "cannot remove the last maintainer");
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
    fn test_files_has_an_old_name() {
        for table in ["test-files", "files"] {
            let config = parse(&format!("[{table}]\nextend-exclude = [\"x\"]")).unwrap();
            assert_eq!(config.test_files.unwrap().extend_exclude, ["x"]);
        }
    }

    #[test]
    fn data_files_has_defaults() {
        let config = parse("[data-files]").unwrap();
        let expected = DataFiles {
            include: vec![],
            extend_include: vec![],
            exclude: vec![".*/".into(), "target/".into()],
            extend_exclude: vec![],
            respect_gitignore: true,
            parts: vec![DataPart::Content],
        };
        assert_eq!(config.data_files.unwrap(), expected);
    }

    #[test]
    fn data_files_parts_accepts_only_content() {
        let error = parse("[data-files]\nparts = [\"name\"]").unwrap_err();
        assert!(
            error
                .to_string()
                .contains("unknown variant `name`, expected `content`"),
            "{error}"
        );
    }

    #[test]
    fn test_files_and_its_old_name_are_an_error() {
        let error = parse("[test-files]\n[files]").unwrap_err();
        assert!(
            error.to_string().contains("duplicate field `test-files`"),
            "{error}"
        );
    }

    #[test]
    fn set_epoch_keeps_the_comments() {
        let path = crate::paths::temp("epoch.toml");
        fs::write(&path, EXAMPLE).unwrap();
        set_epoch(&path, 4).unwrap();
        let expected = EXAMPLE.replace("epoch = 3 ", "epoch = 4 ");
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);

        fs::write(&path, NEW_FILE).unwrap();
        set_epoch(&path, 2).unwrap();
        let expected = format!("[project]\nepoch = 2\n\n{NEW_FILE}");
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
    }

    #[test]
    fn bad_maintainer_names_are_errors() {
        for name in ["../x", "Alice"] {
            let error = parse(&format!("[maintainers]\n\"{name}\" = []")).unwrap_err();
            assert!(error.to_string().contains(name), "{error}");
        }
    }

    #[test]
    fn security_settings_are_errors() {
        for key in SECURITY_SETTINGS {
            for (text, name) in [
                (format!("{key} = \"x\""), key.to_string()),
                (
                    format!("[test-files]\n{key} = \"x\""),
                    format!("test-files.{key}"),
                ),
            ] {
                let error = parse(&text).unwrap_err();
                assert_eq!(
                    error.to_string(),
                    format!(
                        "`{name}` is a security setting: give it as an option or as an environment variable"
                    )
                );
            }
        }
        let config = parse("[maintainers]\nmode = []").unwrap();
        assert!(config.maintainers.contains_key("mode"));
    }

    #[test]
    fn unknown_keys_are_errors() {
        for (text, key) in [
            ("[test-files]\nincludes = []", "includes"),
            ("[project]\nepochs = 2", "epochs"),
            ("[encrypt]\nnotes = \"x\"", "notes"),
            ("[file]", "file"),
        ] {
            let error = parse(text).unwrap_err();
            assert!(
                error
                    .to_string()
                    .contains(&format!("unknown field `{key}`")),
                "{error}"
            );
        }
    }
}
