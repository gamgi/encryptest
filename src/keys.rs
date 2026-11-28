use std::{
    collections::BTreeMap,
    env, fs,
    io::Write,
    path::{Path, PathBuf},
};

use age::{
    armor::{ArmoredWriter, Format},
    secrecy::ExposeSecret,
    x25519,
};
use anyhow::{Context, Result, anyhow};

fn epoch_dir(project_dir: &Path, epoch: u32) -> PathBuf {
    project_dir.join(format!(".encryptest/keys/e{epoch}"))
}

/// Gives the first key in an age identity file.
fn parse_identity(text: &str) -> Result<x25519::Identity> {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .ok_or_else(|| anyhow!("no key found"))?;
    line.parse()
        .map_err(|_| anyhow!("not an age key (AGE-SECRET-KEY-1...)"))
}

fn parse_recipient(name: &str, key: &str) -> Result<x25519::Recipient> {
    key.parse()
        .map_err(|_| anyhow!("key of maintainer {name} is not an age key (age1...): {key}"))
}

fn encrypt_armored(recipients: &[x25519::Recipient], plaintext: &[u8]) -> Result<Vec<u8>> {
    let encryptor =
        age::Encryptor::with_recipients(recipients.iter().map(|r| r as &dyn age::Recipient))?;
    let mut ciphertext = vec![];
    let mut writer = encryptor.wrap_output(ArmoredWriter::wrap_output(
        &mut ciphertext,
        Format::AsciiArmor,
    )?)?;
    writer.write_all(plaintext)?;
    writer.finish()?.finish()?;
    Ok(ciphertext)
}

/// Makes a new project key for the epoch, and encrypts it to the keys of each maintainer.
pub fn create_epoch(
    project_dir: &Path,
    epoch: u32,
    maintainers: &BTreeMap<String, Vec<String>>,
) -> Result<x25519::Recipient> {
    let recipients = maintainers
        .iter()
        .map(|(name, keys)| {
            let parsed = keys.iter().map(|key| parse_recipient(name, key));
            Ok((name, keys, parsed.collect::<Result<Vec<_>>>()?))
        })
        .collect::<Result<Vec<_>>>()?;

    let dir = epoch_dir(project_dir, epoch);
    fs::create_dir_all(dir.parent().unwrap())?;
    fs::create_dir(&dir).with_context(|| format!("cannot create {}", dir.display()))?;

    let identity = x25519::Identity::generate();
    let public_key = identity.to_public();
    fs::write(dir.join("public_key"), format!("{public_key}\n"))?;
    let identity_file = format!(
        "# public key: {public_key}\n{}\n",
        identity.to_string().expose_secret()
    );
    for (name, keys, recipients) in recipients {
        let age_file = encrypt_armored(&recipients, identity_file.as_bytes())?;
        fs::write(dir.join(format!("{name}.age")), age_file)?;
        fs::write(
            dir.join(format!("{name}.recipients")),
            keys.join("\n") + "\n",
        )?;
    }
    Ok(public_key)
}

/// Reads the public project key of the epoch.
pub fn public_key(project_dir: &Path, epoch: u32) -> Result<x25519::Recipient> {
    let path = epoch_dir(project_dir, epoch).join("public_key");
    let text =
        fs::read_to_string(&path).with_context(|| format!("cannot read {}", path.display()))?;
    text.trim()
        .parse()
        .map_err(|_| anyhow!("{} does not contain an age key (age1...)", path.display()))
}

/// Decrypts the project key of the epoch with the personal key file.
pub fn unlock(project_dir: &Path, epoch: u32, identity_path: &Path) -> Result<x25519::Identity> {
    eprintln!("using key file {}", identity_path.display());
    let text = fs::read_to_string(identity_path)
        .with_context(|| format!("cannot read key file {}", identity_path.display()))?;
    let identity = parse_identity(&text)
        .with_context(|| format!("cannot read key file {}", identity_path.display()))?;
    let public_key = identity.to_public().to_string();

    let dir = epoch_dir(project_dir, epoch);
    let mut recipients_paths: Vec<PathBuf> = fs::read_dir(&dir)
        .with_context(|| format!("cannot read {}", dir.display()))?
        .map(|entry| Ok(entry?.path()))
        .collect::<Result<_>>()?;
    recipients_paths.sort();
    let recipients_path = recipients_paths
        .into_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "recipients"))
        .find(|path| {
            fs::read_to_string(path)
                .is_ok_and(|keys| keys.lines().any(|key| key.trim() == public_key))
        })
        .ok_or_else(|| {
            anyhow!(
                "key file {} is not a key of a maintainer in e{epoch}",
                identity_path.display()
            )
        })?;

    let age_path = recipients_path.with_extension("age");
    let ciphertext =
        fs::read(&age_path).with_context(|| format!("cannot read {}", age_path.display()))?;
    let plaintext = age::decrypt(&identity, &ciphertext)
        .with_context(|| format!("cannot decrypt {}", age_path.display()))?;
    parse_identity(&String::from_utf8(plaintext)?)
        .with_context(|| format!("{} does not contain a project key", age_path.display()))
}

/// Gives the path of the personal key file.
pub fn identity_path(given: Option<&Path>) -> Result<PathBuf> {
    match given {
        Some(path) => Ok(path.to_path_buf()),
        None => {
            let home = env::var_os("HOME").ok_or_else(|| anyhow!("HOME is not set"))?;
            Ok(Path::new(&home).join(".config/encryptest/identity"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envelope;

    fn key_path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/keys/{name}.key"))
    }

    fn public_key_of(name: &str) -> String {
        let text = fs::read_to_string(key_path(name)).unwrap();
        parse_identity(&text).unwrap().to_public().to_string()
    }

    fn temp_project(name: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("encryptest-{}-{name}", std::process::id()));
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn create_alice_and_bob(project_dir: &Path) -> x25519::Recipient {
        let maintainers = BTreeMap::from([
            ("alice".to_string(), vec![public_key_of("alice")]),
            ("bob".to_string(), vec![public_key_of("bob")]),
        ]);
        create_epoch(project_dir, 1, &maintainers).unwrap()
    }

    #[test]
    fn each_maintainer_unlocks_the_project_key() {
        let project_dir = temp_project("unlock");
        let created = create_alice_and_bob(&project_dir);
        assert_eq!(
            public_key(&project_dir, 1).unwrap().to_string(),
            created.to_string()
        );
        for name in ["alice", "bob"] {
            let identity = unlock(&project_dir, 1, &key_path(name)).unwrap();
            assert_eq!(identity.to_public().to_string(), created.to_string());
        }
        let recipients = fs::read_to_string(project_dir.join(".encryptest/keys/e1/bob.recipients"));
        assert_eq!(recipients.unwrap(), public_key_of("bob") + "\n");
    }

    #[test]
    fn unknown_key_gives_an_error() {
        let project_dir = temp_project("unknown");
        create_alice_and_bob(&project_dir);
        let unknown = project_dir.join("unknown.key");
        let identity = x25519::Identity::generate();
        fs::write(&unknown, identity.to_string().expose_secret()).unwrap();
        let error = unlock(&project_dir, 1, &unknown).err().unwrap();
        assert!(error.to_string().contains("is not a key of a maintainer"));
    }

    #[test]
    fn ssh_key_gives_an_error() {
        let project_dir = temp_project("ssh");
        let maintainers = BTreeMap::from([(
            "alice".to_string(),
            vec!["ssh-ed25519 AAAA alice".to_string()],
        )]);
        let error = create_epoch(&project_dir, 1, &maintainers).unwrap_err();
        assert!(error.to_string().contains("not an age key"));
        assert!(!project_dir.join(".encryptest").exists());
    }

    #[test]
    fn envelope_round_trip_with_the_keyring() {
        let project_dir = temp_project("envelope");
        create_alice_and_bob(&project_dir);
        let lines = envelope::encrypt(
            "assert!(true);\n",
            &public_key(&project_dir, 1).unwrap(),
            1,
            None,
        );
        let identity = unlock(&project_dir, 1, &key_path("alice")).unwrap();
        let body = envelope::decrypt(&lines.unwrap().join("\n"), &identity).unwrap();
        assert_eq!(body, "assert!(true);\n");
    }

    #[test]
    fn identity_path_uses_the_given_path() {
        let given = Path::new("my.key");
        assert_eq!(identity_path(Some(given)).unwrap(), given);
        assert!(
            identity_path(None)
                .unwrap()
                .ends_with(".config/encryptest/identity")
        );
    }
}
