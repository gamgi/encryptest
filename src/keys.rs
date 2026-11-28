use std::{
    collections::BTreeMap,
    env, fs,
    io::{Read, Write},
    iter,
    path::{Path, PathBuf},
};

use age::{
    armor::{ArmoredReader, ArmoredWriter, Format},
    secrecy::ExposeSecret,
    ssh, x25519,
};
use anyhow::{Context, Result, anyhow};

use crate::paths;

/// The personal key files after `paths::IDENTITY_FILE`, relative to the home directory.
const SSH_IDENTITY_FILES: [&str; 2] = [".ssh/id_ed25519", ".ssh/id_rsa"];

fn epoch_dir(project_dir: &Path, epoch: u32) -> PathBuf {
    project_dir.join(paths::KEYS_DIR).join(format!("e{epoch}"))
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

/// Parses a public key of a maintainer.
pub fn parse_recipient(key: &str) -> Result<Box<dyn age::Recipient + Send>> {
    if let Ok(recipient) = key.parse::<x25519::Recipient>() {
        return Ok(Box::new(recipient));
    }
    match key.parse::<ssh::Recipient>() {
        Ok(recipient) => Ok(Box::new(recipient)),
        Err(_) => Err(anyhow!(
            "not a supported key (age1..., ssh-ed25519 or ssh-rsa): {key}"
        )),
    }
}

/// Reads an age identity file or an unencrypted OpenSSH private key.
fn read_personal_key(path: &Path) -> Result<Box<dyn age::Identity>> {
    let text = fs::read_to_string(path)
        .with_context(|| format!("cannot read key file {}", path.display()))?;
    if let Ok(identity) = parse_identity(&text) {
        return Ok(Box::new(identity));
    }
    match ssh::Identity::from_buffer(text.as_bytes(), None) {
        Ok(ssh::Identity::Encrypted(_)) => Err(anyhow!(
            "key file {} is protected with a passphrase: this is not available yet",
            path.display()
        )),
        Ok(identity @ ssh::Identity::Unencrypted(_)) => Ok(Box::new(identity)),
        _ => Err(anyhow!(
            "cannot read key file {}: not an age key (AGE-SECRET-KEY-1...) or an SSH key",
            path.display()
        )),
    }
}

fn encrypt_armored(
    recipients: &[Box<dyn age::Recipient + Send>],
    plaintext: &[u8],
) -> Result<Vec<u8>> {
    let encryptor = age::Encryptor::with_recipients(
        recipients.iter().map(|r| r.as_ref() as &dyn age::Recipient),
    )?;
    let mut ciphertext = vec![];
    let mut writer = encryptor.wrap_output(ArmoredWriter::wrap_output(
        &mut ciphertext,
        Format::AsciiArmor,
    )?)?;
    writer.write_all(plaintext)?;
    writer.finish()?.finish()?;
    Ok(ciphertext)
}

fn decrypt_armored(identity: &dyn age::Identity, ciphertext: &[u8]) -> Result<Vec<u8>> {
    let decryptor = age::Decryptor::new_buffered(ArmoredReader::new(ciphertext))?;
    let mut plaintext = vec![];
    decryptor
        .decrypt(iter::once(identity))?
        .read_to_end(&mut plaintext)?;
    Ok(plaintext)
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
            let parsed = keys.iter().map(|key| {
                parse_recipient(key).with_context(|| format!("key of maintainer {name}"))
            });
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
    let identity = read_personal_key(identity_path)?;

    let dir = epoch_dir(project_dir, epoch);
    let mut paths: Vec<PathBuf> = fs::read_dir(&dir)
        .with_context(|| format!("cannot read {}", dir.display()))?
        .map(|entry| Ok(entry?.path()))
        .collect::<Result<_>>()?;
    paths.sort();
    for age_path in paths
        .into_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "age"))
    {
        let ciphertext =
            fs::read(&age_path).with_context(|| format!("cannot read {}", age_path.display()))?;
        if let Ok(plaintext) = decrypt_armored(identity.as_ref(), &ciphertext) {
            return parse_identity(&String::from_utf8(plaintext)?)
                .with_context(|| format!("{} does not contain a project key", age_path.display()));
        }
    }
    Err(anyhow!(
        "key file {} is not a key of a maintainer in e{epoch}",
        identity_path.display()
    ))
}

/// Gives the path of the personal key file.
pub fn identity_path(given: Option<&Path>) -> Result<PathBuf> {
    match given {
        Some(path) => Ok(path.to_path_buf()),
        None => {
            let home = env::var_os("HOME").ok_or_else(|| anyhow!("HOME is not set"))?;
            default_identity_path(Path::new(&home))
        }
    }
}

fn default_identity_path(home: &Path) -> Result<PathBuf> {
    iter::once(paths::IDENTITY_FILE)
        .chain(SSH_IDENTITY_FILES)
        .map(|file| home.join(file))
        .find(|path| path.exists())
        .ok_or_else(|| anyhow!("no personal key found: use -i <path> to give the key file"))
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

    fn ssh_public_key_of(name: &str) -> String {
        let text = fs::read_to_string(key_path(name).with_extension("key.pub")).unwrap();
        text.trim().to_string()
    }

    fn temp_project(name: &str) -> PathBuf {
        let dir = paths::temp(name);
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
        let recipients = fs::read_to_string(epoch_dir(&project_dir, 1).join("bob.recipients"));
        assert_eq!(recipients.unwrap(), public_key_of("bob") + "\n");
    }

    #[test]
    fn age_and_ssh_keys_unlock_the_same_project_key() {
        let project_dir = temp_project("ssh");
        let maintainers = BTreeMap::from([
            ("alice".to_string(), vec![public_key_of("alice")]),
            ("carol".to_string(), vec![ssh_public_key_of("carol")]),
            ("dave".to_string(), vec![ssh_public_key_of("dave")]),
        ]);
        let created = create_epoch(&project_dir, 1, &maintainers).unwrap();
        let lines = envelope::encrypt("assert!(true);\n", &created, 1, None).unwrap();
        for name in ["alice", "carol", "dave"] {
            let identity = unlock(&project_dir, 1, &key_path(name)).unwrap();
            assert_eq!(identity.to_public().to_string(), created.to_string());
            let body = envelope::decrypt(&lines.join("\n"), &identity).unwrap();
            assert_eq!(body, "assert!(true);\n");
        }
    }

    #[test]
    fn unknown_key_gives_an_error() {
        let project_dir = temp_project("unknown");
        create_alice_and_bob(&project_dir);
        let unknown = project_dir.join("unknown.key");
        let identity = x25519::Identity::generate();
        fs::write(&unknown, identity.to_string().expose_secret()).unwrap();
        let error = unlock(&project_dir, 1, &unknown).err().unwrap();
        assert_eq!(
            error.to_string(),
            format!(
                "key file {} is not a key of a maintainer in e1",
                unknown.display()
            )
        );
    }

    #[test]
    fn unsupported_key_gives_an_error() {
        let project_dir = temp_project("unsupported");
        let key = "ecdsa-sha2-nistp256 AAAAE2VjZHNhLXNoYTItbmlzdHAyNTY alice";
        let maintainers = BTreeMap::from([("alice".to_string(), vec![key.to_string()])]);
        let error = create_epoch(&project_dir, 1, &maintainers).unwrap_err();
        assert_eq!(
            format!("{error:#}"),
            format!(
                "key of maintainer alice: not a supported key (age1..., ssh-ed25519 or ssh-rsa): {key}"
            )
        );
        assert!(!project_dir.join(paths::KEYS_DIR).exists());
    }

    #[test]
    fn passphrase_key_gives_an_error() {
        let project_dir = temp_project("passphrase");
        create_alice_and_bob(&project_dir);
        let error = unlock(&project_dir, 1, &key_path("erin")).err().unwrap();
        assert_eq!(
            error.to_string(),
            format!(
                "key file {} is protected with a passphrase: this is not available yet",
                key_path("erin").display()
            )
        );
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
    }

    #[test]
    fn default_identity_path_uses_the_first_file_that_exists() {
        let home = temp_project("home");
        let error = default_identity_path(&home).unwrap_err();
        assert!(error.to_string().contains("use -i <path>"));
        for file in [".ssh/id_rsa", ".ssh/id_ed25519", paths::IDENTITY_FILE] {
            let path = home.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, "").unwrap();
            assert_eq!(default_identity_path(&home).unwrap(), path);
        }
    }
}
