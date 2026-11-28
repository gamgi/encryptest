use std::{
    collections::{BTreeMap, btree_map::Entry},
    fs,
    path::{Path, PathBuf},
};

use age::x25519;
use anyhow::{Context, Result};

use crate::{
    config, envelope, files, keys,
    lang::{Test, rust},
};

/// Gives the source with each plain test body encrypted, and the number of changed tests.
pub fn encrypt_source(
    source: &str,
    recipient: &x25519::Recipient,
    epoch: u32,
    note: Option<&str>,
) -> Result<(String, usize)> {
    replace_bodies(source, |test, body| {
        if rust::is_encrypted(body) {
            return Ok(None);
        }
        let lines = envelope::encrypt(body, recipient, epoch, note)?;
        Ok(Some(rust::render_body(&lines.join("\n"), &test.indent)))
    })
}

/// Gives the source with each encrypted test body decrypted, and the number of changed tests.
pub fn decrypt_source(
    source: &str,
    mut identity: impl FnMut(u32) -> Result<x25519::Identity>,
) -> Result<(String, usize)> {
    replace_bodies(source, |_, body| {
        rust::extract_envelope(body)
            .map(|envelope| envelope::decrypt(&envelope, &identity(envelope::epoch(&envelope)?)?))
            .transpose()
    })
}

pub fn encrypt(paths: &[PathBuf]) -> Result<()> {
    let config = config::load(Path::new(config::FILE_NAME))?;
    let epoch = config.project.epoch;
    let recipient = keys::public_key(Path::new("."), epoch)?;
    let note = config.encrypt.as_ref().and_then(|e| e.note.as_deref());
    rewrite(paths, "encrypted", |source| {
        encrypt_source(source, &recipient, epoch, note)
    })
}

pub fn decrypt(paths: &[PathBuf], identity_path: Option<&Path>) -> Result<()> {
    let mut project_keys = project_keys(keys::identity_path(identity_path)?);
    rewrite(paths, "decrypted", |source| {
        decrypt_source(source, &mut project_keys)
    })
}

/// Gives a function that unlocks the project key of each epoch only one time.
pub fn project_keys(identity_path: PathBuf) -> impl FnMut(u32) -> Result<x25519::Identity> {
    let mut project_keys = BTreeMap::new();
    move |epoch| {
        let key = match project_keys.entry(epoch) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                entry.insert(keys::unlock(Path::new("."), epoch, &identity_path)?)
            }
        };
        Ok(key.clone())
    }
}

fn rewrite(
    paths: &[PathBuf],
    verb: &str,
    mut change: impl FnMut(&str) -> Result<(String, usize)>,
) -> Result<()> {
    for path in files::find(paths)? {
        let source =
            fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
        let (changed, count) = change(&source).with_context(|| path.display().to_string())?;
        if count > 0 {
            fs::write(&path, changed)
                .with_context(|| format!("cannot write {}", path.display()))?;
            eprintln!("{verb} {count} tests in {}", path.display());
        }
    }
    Ok(())
}

// Replaces from the end of the source, so that the ranges of the earlier tests stay correct.
fn replace_bodies(
    source: &str,
    mut new_body: impl FnMut(&Test, &str) -> Result<Option<String>>,
) -> Result<(String, usize)> {
    let mut changed = source.to_string();
    let mut count = 0;
    for test in rust::find_tests(source)?.iter().rev() {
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

    const FIXTURES: [&str; 2] = [
        include_str!("../tests/fixtures/rust/src/lib.rs"),
        include_str!("../tests/fixtures/rust/tests/integration.rs"),
    ];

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
        let dir = std::env::temp_dir().join(format!("encryptest-{}-{name}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        let maintainers = BTreeMap::from([("alice".to_string(), vec![public_key_of("alice")])]);
        let recipient = keys::create_epoch(&dir, 1, &maintainers).unwrap();
        (dir, recipient)
    }

    #[test]
    fn decrypt_after_encrypt_gives_the_same_bytes() {
        let (dir, recipient) = alice_project("round-trip");
        let identity = keys::unlock(&dir, 1, &key_path("alice")).unwrap();
        for source in FIXTURES {
            let (encrypted, count) = encrypt_source(source, &recipient, 1, Some("note")).unwrap();
            let tests = rust::find_tests(&encrypted).unwrap();
            assert_eq!(count, tests.len());
            assert!(
                tests
                    .iter()
                    .all(|t| rust::is_encrypted(&encrypted[t.body.clone()]))
            );

            let (decrypted, _) = decrypt_source(&encrypted, |_| Ok(identity.clone())).unwrap();
            assert_eq!(decrypted, source);
        }
    }

    #[test]
    fn encrypt_does_not_change_encrypted_source() {
        let (_, recipient) = alice_project("encrypt-twice");
        let (encrypted, _) = encrypt_source(FIXTURES[0], &recipient, 1, None).unwrap();
        let (again, count) = encrypt_source(&encrypted, &recipient, 1, None).unwrap();
        assert_eq!(count, 0);
        assert_eq!(again, encrypted);
    }

    #[test]
    fn non_maintainer_cannot_decrypt() {
        let (dir, recipient) = alice_project("bob");
        let (encrypted, _) = encrypt_source(FIXTURES[0], &recipient, 1, None).unwrap();
        let result = decrypt_source(&encrypted, |epoch| {
            keys::unlock(&dir, epoch, &key_path("bob"))
        });
        assert!(result.is_err());
    }

    #[test]
    fn syntax_error_gives_an_error() {
        let (_, recipient) = alice_project("syntax");
        assert!(encrypt_source("#[test]\nfn a() {", &recipient, 1, None).is_err());
    }
}
