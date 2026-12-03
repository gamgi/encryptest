use std::{
    collections::{BTreeMap, btree_map::Entry},
    fs,
    path::{Path, PathBuf},
};

use age::x25519;
use anyhow::{Context, Result, bail};

use crate::{
    config::{self, Files},
    envelope, files, keys,
    lang::{Language, Test},
    paths,
};

/// Gives the source with each plain test body encrypted, and the number of changed tests.
pub fn encrypt_source(
    language: Language,
    source: &str,
    recipient: &x25519::Recipient,
    epoch: u32,
    note: Option<&str>,
) -> Result<(String, usize)> {
    replace_bodies(language, source, |test, body| {
        if language.is_encrypted(test, body) {
            return Ok(None);
        }
        if let Err(problem) = &test.last_line {
            bail!(
                "cannot encrypt test {}: {problem}. To keep this file in plain text, use files.extend-exclude",
                test.name
            );
        }
        let lines = envelope::encrypt(body, recipient, epoch, note)?;
        Ok(Some(language.render_body(test, &lines.join("\n"))))
    })
}

/// Gives the source with each encrypted test body decrypted, and the number of changed tests.
pub fn decrypt_source(
    language: Language,
    source: &str,
    mut identity: impl FnMut(u32) -> Result<x25519::Identity>,
) -> Result<(String, usize)> {
    replace_bodies(language, source, |test, body| {
        language
            .extract_envelope(test, body)
            .map(|envelope| envelope::decrypt(&envelope, &identity(envelope::epoch(&envelope)?)?))
            .transpose()
    })
}

pub fn encrypt(paths: &[PathBuf]) -> Result<()> {
    let config = config::load(Path::new(paths::CONFIG_FILE))?;
    let epoch = config.project.epoch;
    let recipient = keys::public_key(Path::new("."), epoch)?;
    let note = config.encrypt.unwrap_or_default().note;
    let settings = config.files.unwrap_or_default();
    rewrite(paths, &settings, "encrypted", |language, source| {
        encrypt_source(language, source, &recipient, epoch, note.as_deref())
    })
}

pub fn decrypt(paths: &[PathBuf], identity_path: Option<&Path>) -> Result<()> {
    let config = config::load(Path::new(paths::CONFIG_FILE))?;
    let settings = config.files.unwrap_or_default();
    let identity_path = keys::identity_path(identity_path)?;
    let mut project_keys =
        project_keys(move |epoch| keys::unlock(Path::new("."), epoch, &identity_path));
    rewrite(paths, &settings, "decrypted", |language, source| {
        decrypt_source(language, source, &mut project_keys)
    })
}

/// Gives a function that unlocks the project key of each epoch only one time.
pub fn project_keys(
    mut unlock: impl FnMut(u32) -> Result<x25519::Identity>,
) -> impl FnMut(u32) -> Result<x25519::Identity> {
    let mut project_keys = BTreeMap::new();
    move |epoch| {
        let key = match project_keys.entry(epoch) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => entry.insert(unlock(epoch)?),
        };
        Ok(key.clone())
    }
}

fn rewrite(
    paths: &[PathBuf],
    settings: &Files,
    verb: &str,
    mut change: impl FnMut(Language, &str) -> Result<(String, usize)>,
) -> Result<()> {
    for path in files::find(Path::new("."), paths, settings)? {
        let path = path.strip_prefix(".").unwrap_or(&path);
        let language = Language::of(path)?;
        let source =
            fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
        let (changed, count) =
            change(language, &source).with_context(|| path.display().to_string())?;
        if count > 0 {
            fs::write(path, changed).with_context(|| format!("cannot write {}", path.display()))?;
            eprintln!("{verb} {count} tests in {}", path.display());
        }
    }
    Ok(())
}

// Replaces from the end of the source, so that the ranges of the earlier tests stay correct.
fn replace_bodies(
    language: Language,
    source: &str,
    mut new_body: impl FnMut(&Test, &str) -> Result<Option<String>>,
) -> Result<(String, usize)> {
    let mut changed = source.to_string();
    let mut count = 0;
    for test in language.find_tests(source)?.iter().rev() {
        if let Some(body) = new_body(test, &source[test.body.clone()])? {
            changed.replace_range(test.body.clone(), &body);
            count += 1;
        }
    }
    Ok((changed, count))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURES: [(Language, &str); 5] = [
        (
            Language::Rust,
            include_str!("../tests/fixtures/rust/src/lib.rs"),
        ),
        (
            Language::Rust,
            include_str!("../tests/fixtures/rust/tests/integration.rs"),
        ),
        (
            Language::Python,
            include_str!("../tests/fixtures/python/tests/test_calc.py"),
        ),
        (Language::Rust, RUST_CASES),
        (Language::Python, PYTHON_CASES),
    ];

    const RUST_CASES: &str = "#[tokio::test]\nasync fn waits() {\n    ready().await;\n}\n\n#[test]\nfn returns_result() -> Result<(), String> {\n    check()?;\n    Ok(())\n}\n";

    const PYTHON_CASES: &str = "async def test_async():\n    \"\"\"Docstring.\"\"\"\n    await f()\n\n@mark\nasync def test_decorated(): pass\n\nclass TestA:\n\tdef test_tabs(self):\n\t\t# Comment.\n\t\tassert x\n\t\t# Trailing comment.\n\n\tdef test_one_line(self): assert y  # Comment.\n";

    fn key_path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/keys/{name}.key"))
    }

    fn public_key_of(name: &str) -> String {
        let text = fs::read_to_string(key_path(name)).unwrap();
        let secret = text.lines().find(|l| l.starts_with("AGE-SECRET-KEY-"));
        let identity: x25519::Identity = secret.unwrap().parse().unwrap();
        identity.to_public().to_string()
    }

    fn alice_project(name: &str) -> (PathBuf, x25519::Recipient) {
        let dir = paths::temp(name);
        fs::remove_dir_all(&dir).ok();
        let maintainers = BTreeMap::from([("alice".to_string(), vec![public_key_of("alice")])]);
        let recipient = keys::create_epoch(&dir, 1, &maintainers).unwrap();
        (dir, recipient)
    }

    #[test]
    fn decrypt_after_encrypt_gives_the_same_bytes() {
        let (dir, recipient) = alice_project("round-trip");
        let identity = keys::unlock(&dir, 1, &key_path("alice")).unwrap();
        for (language, source) in FIXTURES {
            let (encrypted, count) =
                encrypt_source(language, source, &recipient, 1, Some("note")).unwrap();
            let tests = language.find_tests(&encrypted).unwrap();
            assert_eq!(count, tests.len());
            assert!(
                tests
                    .iter()
                    .all(|t| language.is_encrypted(t, &encrypted[t.body.clone()]))
            );

            let (decrypted, _) =
                decrypt_source(language, &encrypted, |_| Ok(identity.clone())).unwrap();
            assert_eq!(decrypted, source);
        }
    }

    #[test]
    fn encrypt_does_not_change_encrypted_source() {
        let (_, recipient) = alice_project("encrypt-twice");
        for (language, source) in FIXTURES {
            let (encrypted, _) = encrypt_source(language, source, &recipient, 1, None).unwrap();
            let (again, count) = encrypt_source(language, &encrypted, &recipient, 1, None).unwrap();
            assert_eq!(count, 0);
            assert_eq!(again, encrypted);
        }
    }

    #[test]
    fn non_maintainer_cannot_decrypt() {
        let (dir, recipient) = alice_project("bob");
        let (language, source) = FIXTURES[0];
        let (encrypted, _) = encrypt_source(language, source, &recipient, 1, None).unwrap();
        let result = decrypt_source(language, &encrypted, |epoch| {
            keys::unlock(&dir, epoch, &key_path("bob"))
        });
        assert!(result.is_err());
    }

    #[test]
    fn syntax_error_gives_an_error() {
        let (_, recipient) = alice_project("syntax");
        let rust = encrypt_source(Language::Rust, "#[test]\nfn a() {", &recipient, 1, None);
        assert!(rust.is_err());
        let python = encrypt_source(Language::Python, "def test_a(:\n", &recipient, 1, None);
        assert!(python.is_err());
    }

    #[test]
    fn unsupported_return_type_gives_an_error() {
        let (_, recipient) = alice_project("return-type");
        let source = "#[test_case(2 => 4)]\nfn double(x: i32) -> i32 {\n    x * 2\n}\n";
        let error = encrypt_source(Language::Rust, source, &recipient, 1, None).unwrap_err();
        assert_eq!(
            error.to_string(),
            "cannot encrypt test double: the return type i32 is not supported. To keep this file in plain text, use files.extend-exclude"
        );
    }
}
