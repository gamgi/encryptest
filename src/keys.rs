use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::{self, BufRead, Read, Write},
    iter,
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::{Path, PathBuf},
};

use age::{
    armor::{ArmoredReader, ArmoredWriter, Format},
    secrecy::ExposeSecret,
    ssh, x25519,
};
use anyhow::{Context, Result, anyhow, bail};
use base64::{Engine, engine::general_purpose::STANDARD};

use crate::{config::Config, paths};

/// The personal key files after `paths::IDENTITY_FILE`, relative to the home directory.
const SSH_IDENTITY_FILES: [&str; 2] = [".ssh/id_ed25519", ".ssh/id_rsa"];

pub fn epoch_dir(project_dir: &Path, epoch: u32) -> PathBuf {
    project_dir.join(paths::KEYS_DIR).join(format!("e{epoch}"))
}

/// Gives the first key in an age identity file.
pub fn parse_identity(text: &str) -> Result<x25519::Identity> {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .ok_or_else(|| anyhow!("no key found"))?;
    line.parse()
        .map_err(|_| anyhow!("not an age key (AGE-SECRET-KEY-1...)"))
}

fn identity_file(identity: &x25519::Identity) -> String {
    format!(
        "# public key: {}\n{}\n",
        identity.to_public(),
        identity.to_string().expose_secret()
    )
}

/// Writes a new age identity to a new file with the permissions 0600, or to stdout if the path is `-`.
pub fn keygen(path: &Path) -> Result<()> {
    let identity = x25519::Identity::generate();
    let text = identity_file(&identity);
    if path == Path::new("-") {
        io::stdout().write_all(text.as_bytes())?;
    } else {
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .with_context(|| format!("cannot create {}", path.display()))?
            .write_all(text.as_bytes())?;
    }
    eprintln!("public key: {}", identity.to_public());
    eprintln!("keep a backup of the identity: without it, you cannot decrypt the tests");
    Ok(())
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

/// The keys of a personal key file.
pub struct PersonalKey {
    path: PathBuf,
    keys: Vec<FileKey>,
    passphrase: Box<dyn FnMut() -> Result<String>>,
    silent: bool,
    /// The maintainers that the command told the user about.
    told: BTreeSet<String>,
}

impl PersonalKey {
    /// Gives the key at the index, and decrypts an encrypted SSH key the first time.
    fn identity(&mut self, index: usize) -> Result<&dyn age::Identity> {
        let private_key = &mut self.keys[index].private_key;
        if let PrivateKey::Ssh(ssh::Identity::Encrypted(encrypted)) = private_key {
            let decrypted = encrypted
                .decrypt((self.passphrase)()?.into())
                .map_err(|_| anyhow!("wrong passphrase for key file {}", self.path.display()))?;
            *private_key = PrivateKey::Ssh(decrypted.into());
        }
        Ok(private_key.identity())
    }
}

/// A private key in a personal key file, and its public key without a comment.
struct FileKey {
    public_key: String,
    private_key: PrivateKey,
}

enum PrivateKey {
    Age(x25519::Identity),
    Ssh(ssh::Identity),
}

impl PrivateKey {
    fn identity(&self) -> &dyn age::Identity {
        match self {
            PrivateKey::Age(identity) => identity,
            PrivateKey::Ssh(identity) => identity,
        }
    }
}

/// Reads the personal key file. A key that matches tells its maintainer, and an encrypted SSH key reads its passphrase from the terminal.
pub fn read_personal_key(path: &Path) -> Result<PersonalKey> {
    let tty_path = path.to_path_buf();
    read_personal_key_with(path, move || read_passphrase_from_tty(&tty_path), false)
}

/// Reads the personal key file. A key that matches does not tell its maintainer, and an encrypted SSH key gives an error.
fn read_silent_personal_key(path: &Path) -> Result<PersonalKey> {
    let key_path = path.to_path_buf();
    let passphrase = move || bail!("key file {} has a passphrase", key_path.display());
    read_personal_key_with(path, passphrase, true)
}

/// Reads an age identity file or an SSH private key.
fn read_personal_key_with(
    path: &Path,
    passphrase: impl FnMut() -> Result<String> + 'static,
    silent: bool,
) -> Result<PersonalKey> {
    let text = fs::read_to_string(path)
        .with_context(|| format!("cannot read key file {}", path.display()))?;
    let keys = match parse_identities(&text) {
        Ok(identities) => identities
            .into_iter()
            .map(|identity| FileKey {
                public_key: identity.to_public().to_string(),
                private_key: PrivateKey::Age(identity),
            })
            .collect(),
        Err(_) => {
            let identity = match ssh::Identity::from_buffer(text.as_bytes(), None) {
                Ok(identity @ (ssh::Identity::Encrypted(_) | ssh::Identity::Unencrypted(_))) => {
                    identity
                }
                _ => bail!(
                    "cannot read key file {}: not an age key (AGE-SECRET-KEY-1...) or an SSH key",
                    path.display()
                ),
            };
            let public_key = ssh_public_key(&text).ok_or_else(|| {
                anyhow!("cannot read the public key in key file {}", path.display())
            })?;
            vec![FileKey {
                public_key,
                private_key: PrivateKey::Ssh(identity),
            }]
        }
    };
    Ok(PersonalKey {
        path: path.to_path_buf(),
        keys,
        passphrase: Box::new(passphrase),
        silent,
        told: BTreeSet::new(),
    })
}

/// Gives each key in an age identity file.
fn parse_identities(text: &str) -> Result<Vec<x25519::Identity>> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            line.parse()
                .map_err(|_| anyhow!("not an age key (AGE-SECRET-KEY-1...)"))
        })
        .collect()
}

/// Gives the public key in an OpenSSH or RSA PEM private key file as `<type> <base64>`, also if the private key is encrypted.
fn ssh_public_key(text: &str) -> Option<String> {
    let body: String = text
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .collect();
    let bytes = STANDARD.decode(body).ok()?;
    let blob = match text
        .trim_start()
        .starts_with("-----BEGIN RSA PRIVATE KEY-----")
    {
        true => rsa_public_key_blob(&bytes)?,
        false => openssh_public_key_blob(&bytes)?.to_vec(),
    };
    let key_type = str::from_utf8(ssh_string(&mut blob.as_slice())?).ok()?;
    Some(format!("{key_type} {}", STANDARD.encode(&blob)))
}

/// Gives the public key blob, which is in the part of an `openssh-key-v1` file that is never encrypted.
fn openssh_public_key_blob(mut bytes: &[u8]) -> Option<&[u8]> {
    bytes = bytes.strip_prefix(b"openssh-key-v1\0")?;
    let _cipher = ssh_string(&mut bytes)?;
    let _kdf = ssh_string(&mut bytes)?;
    let _kdf_options = ssh_string(&mut bytes)?;
    let _key_count = bytes.split_off(..4)?;
    ssh_string(&mut bytes)
}

/// Makes the `ssh-rsa` public key blob from the modulus and the exponent of a PKCS#1 private key.
fn rsa_public_key_blob(der: &[u8]) -> Option<Vec<u8>> {
    let mut fields = der_content(&mut &der[..])?;
    let _version = der_content(&mut fields)?;
    let modulus = der_content(&mut fields)?;
    let exponent = der_content(&mut fields)?;
    // A DER integer and an SSH mpint have the same encoding.
    let mut blob = Vec::new();
    for part in [b"ssh-rsa".as_slice(), exponent, modulus] {
        blob.extend((part.len() as u32).to_be_bytes());
        blob.extend(part);
    }
    Some(blob)
}

fn ssh_string<'a>(bytes: &mut &'a [u8]) -> Option<&'a [u8]> {
    let len = u32::from_be_bytes(bytes.split_off(..4)?.try_into().ok()?);
    bytes.split_off(..len as usize)
}

/// Reads one DER value and gives its content.
fn der_content<'a>(bytes: &mut &'a [u8]) -> Option<&'a [u8]> {
    let _tag = bytes.split_off_first()?;
    let first = *bytes.split_off_first()?;
    let len = match first < 0x80 {
        true => first as usize,
        false => bytes
            .split_off(..(first & 0x7f) as usize)?
            .iter()
            .fold(0, |len, byte| len << 8 | *byte as usize),
    };
    bytes.split_off(..len)
}

fn read_passphrase_from_tty(path: &Path) -> Result<String> {
    let tty = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .map_err(|_| {
            anyhow!(
                "cannot read the passphrase of key file {}: run the command in a terminal, or give a key without a passphrase with -i or ENCRYPTEST_IDENTITY",
                path.display()
            )
        })?;
    write!(&tty, "passphrase for key file {}: ", path.display())?;
    with_echo_off(&tty, || read_passphrase(io::BufReader::new(&tty)))?
}

/// Gives the first line of the reader without the line ending.
fn read_passphrase(mut reader: impl BufRead) -> Result<String> {
    let mut line = String::new();
    reader.read_line(&mut line)?;
    Ok(line.trim_end_matches(['\n', '\r']).to_string())
}

/// Sets the echo of the terminal off, except for the newline, while `read` runs.
fn with_echo_off<T>(tty: &fs::File, read: impl FnOnce() -> T) -> Result<T> {
    let fd = tty.as_raw_fd();
    // SAFETY: termios is a plain C struct, and tcgetattr fills it.
    let mut original: libc::termios = unsafe { std::mem::zeroed() };
    if unsafe { libc::tcgetattr(fd, &mut original) } != 0 {
        return Err(io::Error::last_os_error().into());
    }
    let mut silent = original;
    silent.c_lflag &= !libc::ECHO;
    silent.c_lflag |= libc::ECHONL;
    if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &silent) } != 0 {
        return Err(io::Error::last_os_error().into());
    }
    let result = read();
    unsafe { libc::tcsetattr(fd, libc::TCSANOW, &original) };
    Ok(result)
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

/// Parses the public keys of each maintainer.
pub fn parse_maintainers(
    maintainers: &BTreeMap<String, Vec<String>>,
) -> Result<BTreeMap<&str, Vec<Box<dyn age::Recipient + Send>>>> {
    maintainers
        .iter()
        .map(|(name, keys)| {
            let parsed = keys.iter().map(|key| {
                parse_recipient(key).with_context(|| format!("key of maintainer {name}"))
            });
            Ok((name.as_str(), parsed.collect::<Result<Vec<_>>>()?))
        })
        .collect()
}

/// Writes `<name>.age` and `<name>.recipients` of one maintainer in the epoch directory.
pub fn write_maintainer_files(
    dir: &Path,
    name: &str,
    keys: &[String],
    recipients: &[Box<dyn age::Recipient + Send>],
    project_key: &x25519::Identity,
) -> Result<()> {
    fs::write(
        dir.join(format!("{name}.age")),
        encrypt_armored(recipients, identity_file(project_key).as_bytes())?,
    )?;
    fs::write(
        dir.join(format!("{name}.recipients")),
        keys.join("\n") + "\n",
    )?;
    Ok(())
}

/// Makes a new project key for the epoch, and encrypts it to the keys of each maintainer.
pub fn create_epoch(
    project_dir: &Path,
    epoch: u32,
    maintainers: &BTreeMap<String, Vec<String>>,
) -> Result<x25519::Recipient> {
    let recipients = parse_maintainers(maintainers)?;

    let dir = epoch_dir(project_dir, epoch);
    fs::create_dir_all(dir.parent().unwrap())?;
    fs::create_dir(&dir).with_context(|| format!("cannot create {}", dir.display()))?;

    let identity = x25519::Identity::generate();
    let public_key = identity.to_public();
    fs::write(dir.join("public_key"), format!("{public_key}\n"))?;
    for (name, keys) in maintainers {
        write_maintainer_files(&dir, name, keys, &recipients[name.as_str()], &identity)?;
    }
    Ok(public_key)
}

/// Gives the file names in the directory, or no names if the directory cannot be read.
pub fn file_names(dir: &Path) -> BTreeSet<String> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

/// Reads the keys in `<name>.recipients` of the epoch.
pub fn read_recipients(project_dir: &Path, epoch: u32, name: &str) -> Option<BTreeSet<String>> {
    let path = epoch_dir(project_dir, epoch).join(format!("{name}.recipients"));
    let text = fs::read_to_string(path).ok()?;
    Some(trimmed_keys(text.lines()))
}

pub fn trimmed_keys<'a>(keys: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    keys.into_iter()
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .map(String::from)
        .collect()
}

/// Gives the problems of the keyring that do not need a private key, with paths relative to the project directory.
pub fn check(project_dir: &Path, config: &Config) -> Vec<String> {
    let epochs = 1..=config.project.epoch;
    let epoch_names: BTreeSet<String> = epochs.clone().map(|epoch| format!("e{epoch}")).collect();
    let mut problems: Vec<String> = file_names(&project_dir.join(paths::KEYS_DIR))
        .difference(&epoch_names)
        .map(|name| format!("{name} is not an epoch of the project"))
        .collect();
    for epoch in epochs {
        let dir = epoch_dir(project_dir, epoch);
        if !dir.is_dir() {
            problems.push(format!("e{epoch} is missing"));
            continue;
        }
        let mut expected = BTreeSet::from(["public_key".to_string()]);
        if !dir.join("public_key").is_file() {
            problems.push(format!("e{epoch}/public_key is missing"));
        } else if public_key(project_dir, epoch).is_err() {
            problems.push(format!("e{epoch}/public_key does not contain an age key"));
        }
        for (name, keys) in &config.maintainers {
            for file in [format!("{name}.age"), format!("{name}.recipients")] {
                if !dir.join(&file).is_file() {
                    problems.push(format!("e{epoch}/{file} is missing"));
                }
                expected.insert(file);
            }
            let recipients = read_recipients(project_dir, epoch, name);
            if recipients
                .is_some_and(|found| found != trimmed_keys(keys.iter().map(String::as_str)))
            {
                problems.push(format!(
                    "e{epoch}/{name}.recipients does not contain the keys of {name} in [maintainers]"
                ));
            }
        }
        for file in file_names(&dir).difference(&expected) {
            problems.push(format!("e{epoch}/{file} is not a file of a maintainer"));
        }
    }
    problems
        .into_iter()
        .map(|problem| format!("{}/{problem}", paths::KEYS_DIR))
        .collect()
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

/// Decrypts the project key of the epoch with the key in the file that matches a maintainer.
pub fn unlock(project_dir: &Path, epoch: u32, key: &mut PersonalKey) -> Result<x25519::Identity> {
    try_unlock(project_dir, epoch, key)?.ok_or_else(|| no_maintainer_error(key, epoch))
}

fn no_maintainer_error(key: &PersonalKey, epoch: u32) -> anyhow::Error {
    let public_keys: Vec<&str> = key.keys.iter().map(|key| key.public_key.as_str()).collect();
    anyhow!(
        "no key in key file {} is a key of a maintainer in e{epoch}\n\
         public keys in the file:\n  {}\n\
         ask a maintainer to add one of these keys with encr maintainer add <name> --key <public key>, and then run encr keys sync",
        key.path.display(),
        public_keys.join("\n  ")
    )
}

/// Gives a function that unlocks the project key of an epoch, and reads the personal key only at the first call.
pub fn unlocker(
    project_dir: PathBuf,
    identity_path: PathBuf,
) -> impl FnMut(u32) -> Result<x25519::Identity> {
    unlock_each_epoch(project_dir, move || read_personal_key(&identity_path))
}

/// The same as `unlocker`, but finds the key file only at the first call, does not tell the key file and does not ask for a passphrase.
pub fn silent_unlocker(
    project_dir: PathBuf,
    given: Option<PathBuf>,
) -> impl FnMut(u32) -> Result<x25519::Identity> {
    unlock_each_epoch(project_dir, move || {
        read_silent_personal_key(&identity_path(given.as_deref())?)
    })
}

fn unlock_each_epoch(
    project_dir: PathBuf,
    mut read_key: impl FnMut() -> Result<PersonalKey>,
) -> impl FnMut(u32) -> Result<x25519::Identity> {
    let mut personal_key = None;
    move |epoch| {
        if personal_key.is_none() {
            personal_key = Some(read_key()?);
        }
        unlock(&project_dir, epoch, personal_key.as_mut().unwrap())
    }
}

/// Decrypts the project key of the epoch, or gives an error that contains `key_name`.
pub fn unlock_with(
    project_dir: &Path,
    epoch: u32,
    identity: &dyn age::Identity,
    key_name: &str,
) -> Result<x25519::Identity> {
    try_unlock_with(project_dir, epoch, identity)?
        .ok_or_else(|| anyhow!("{key_name} is not a key of a maintainer in e{epoch}"))
}

/// Decrypts the project key of the epoch with the key in the file that matches a maintainer, if a key matches.
pub fn try_unlock(
    project_dir: &Path,
    epoch: u32,
    key: &mut PersonalKey,
) -> Result<Option<x25519::Identity>> {
    let public_key = public_key(project_dir, epoch)?.to_string();
    let Some((name, index)) = matching_maintainer(project_dir, epoch, &key.keys) else {
        return Ok(None);
    };
    if !key.silent && key.told.insert(name.clone()) {
        eprintln!("using key file {} ({name})", key.path.display());
    }
    let age_path = epoch_dir(project_dir, epoch).join(format!("{name}.age"));
    let ciphertext =
        fs::read(&age_path).with_context(|| format!("cannot read {}", age_path.display()))?;
    let plaintext = decrypt_armored(key.identity(index)?, &ciphertext)
        .with_context(|| format!("cannot decrypt {}", age_path.display()))?;
    project_key_in(&age_path, plaintext, &public_key).map(Some)
}

/// Gives the first maintainer of the epoch in alphabetical order whose `<name>.recipients` contains a key of the file, and the index of that key.
fn matching_maintainer(
    project_dir: &Path,
    epoch: u32,
    keys: &[FileKey],
) -> Option<(String, usize)> {
    file_names(&epoch_dir(project_dir, epoch))
        .iter()
        .filter_map(|file| file.strip_suffix(".recipients"))
        .find_map(|name| {
            let recipients: BTreeSet<String> = read_recipients(project_dir, epoch, name)?
                .iter()
                .map(|key| without_comment(key))
                .collect();
            let index = keys
                .iter()
                .position(|key| recipients.contains(&key.public_key))?;
            Some((name.to_string(), index))
        })
}

/// Gives the type and the key of an SSH public key, or an age public key without changes.
fn without_comment(public_key: &str) -> String {
    public_key
        .split_whitespace()
        .take(2)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Checks that the plaintext of a `<name>.age` file contains the private key of `public_key`.
fn project_key_in(
    age_path: &Path,
    plaintext: Vec<u8>,
    public_key: &str,
) -> Result<x25519::Identity> {
    parse_identity(&String::from_utf8(plaintext)?)
        .ok()
        .filter(|key| key.to_public().to_string() == public_key)
        .ok_or_else(|| {
            anyhow!(
                "{} does not contain the private key of {public_key}",
                age_path.display()
            )
        })
}

/// Decrypts each `.age` file of the epoch that the personal key can decrypt, and checks that it contains the project key.
fn try_unlock_with(
    project_dir: &Path,
    epoch: u32,
    identity: &dyn age::Identity,
) -> Result<Option<x25519::Identity>> {
    let public_key = public_key(project_dir, epoch)?.to_string();

    let dir = epoch_dir(project_dir, epoch);
    let mut paths: Vec<PathBuf> = fs::read_dir(&dir)
        .with_context(|| format!("cannot read {}", dir.display()))?
        .map(|entry| Ok(entry?.path()))
        .collect::<Result<_>>()?;
    paths.sort();
    let mut project_key = None;
    for age_path in paths
        .into_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "age"))
    {
        let ciphertext =
            fs::read(&age_path).with_context(|| format!("cannot read {}", age_path.display()))?;
        if let Ok(plaintext) = decrypt_armored(identity, &ciphertext) {
            project_key = Some(project_key_in(&age_path, plaintext, &public_key)?);
        }
    }
    Ok(project_key)
}

/// Gives the path of the personal key file.
pub fn identity_path(given: Option<&Path>) -> Result<PathBuf> {
    match given {
        Some(path) => Ok(path.to_path_buf()),
        None => {
            let home = env::var_os("HOME")
                .ok_or_else(|| anyhow!("HOME is not set: use -i <path> to give the key file"))?;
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

    fn personal_key(name: &str) -> PersonalKey {
        read_personal_key(&key_path(name)).unwrap()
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
            let identity = unlock(&project_dir, 1, &mut personal_key(name)).unwrap();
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
        let lines = envelope::encrypt(b"assert!(true);\n", &created, 1, None).unwrap();
        let dave_pem = key_path("dave").with_extension("pem");
        for path in [
            key_path("alice"),
            key_path("carol"),
            key_path("dave"),
            dave_pem,
        ] {
            let mut key = read_personal_key(&path).unwrap();
            let identity = unlock(&project_dir, 1, &mut key).unwrap();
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
        let error = unlock(&project_dir, 1, &mut read_personal_key(&unknown).unwrap())
            .err()
            .unwrap();
        assert_eq!(
            error.to_string(),
            format!(
                "no key in key file {} is a key of a maintainer in e1\n\
                 public keys in the file:\n  {}\n\
                 ask a maintainer to add one of these keys with encr maintainer add <name> --key <public key>, and then run encr keys sync",
                unknown.display(),
                identity.to_public()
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

    fn erin_key(typed: &str) -> Result<PersonalKey> {
        let typed = typed.to_string();
        read_personal_key_with(
            &key_path("erin"),
            move || read_passphrase(typed.as_bytes()),
            false,
        )
    }

    fn erin_key_without_passphrase() -> PersonalKey {
        read_personal_key_with(
            &key_path("erin"),
            || panic!("the passphrase was read"),
            false,
        )
        .unwrap()
    }

    fn create_erin(project_dir: &Path, epoch: u32) -> x25519::Recipient {
        let maintainers = BTreeMap::from([("erin".to_string(), vec![ssh_public_key_of("erin")])]);
        create_epoch(project_dir, epoch, &maintainers).unwrap()
    }

    #[test]
    fn passphrase_key_unlocks_the_project_key() {
        let project_dir = temp_project("passphrase");
        let created = create_erin(&project_dir, 1);
        let identity = unlock(&project_dir, 1, &mut erin_key("erin\n").unwrap()).unwrap();
        assert_eq!(identity.to_public().to_string(), created.to_string());
    }

    fn public_keys(key: &PersonalKey) -> Vec<&str> {
        key.keys.iter().map(|key| key.public_key.as_str()).collect()
    }

    #[test]
    fn identity_file_gives_each_key_and_its_public_key() {
        let dir = temp_project("two-keys");
        let path = dir.join("identity");
        let alice = fs::read_to_string(key_path("alice")).unwrap();
        let bob = fs::read_to_string(key_path("bob")).unwrap();
        fs::write(&path, alice + "\n" + &bob).unwrap();
        let key = read_personal_key(&path).unwrap();
        assert_eq!(
            public_keys(&key),
            [public_key_of("alice"), public_key_of("bob")]
        );
    }

    #[test]
    fn ssh_key_file_gives_the_public_key_without_the_comment() {
        let erin = erin_key_without_passphrase();
        let dave_pem = read_personal_key(&key_path("dave").with_extension("pem")).unwrap();
        for (key, name) in [
            (&erin, "erin"),
            (&personal_key("carol"), "carol"),
            (&dave_pem, "dave"),
        ] {
            let public_key = ssh_public_key_of(name);
            let without_comment = public_key.rsplit_once(' ').unwrap().0;
            assert_eq!(public_keys(key), [without_comment]);
        }
        let text = fs::read_to_string(key_path("erin")).unwrap();
        assert_eq!(
            ssh_public_key(&text).unwrap(),
            public_keys(&erin)[0],
            "the public key of erin.key without the passphrase"
        );
    }

    #[test]
    fn wrong_passphrase_gives_an_error() {
        let project_dir = temp_project("wrong-passphrase");
        create_erin(&project_dir, 1);
        let error = unlock(&project_dir, 1, &mut erin_key("wrong\n").unwrap())
            .err()
            .unwrap();
        assert_eq!(
            error.to_string(),
            format!(
                "wrong passphrase for key file {}",
                key_path("erin").display()
            )
        );
    }

    #[test]
    fn ssh_key_that_does_not_match_does_not_ask_for_the_passphrase() {
        let project_dir = temp_project("erin-no-match");
        create_alice_and_bob(&project_dir);
        let error = unlock(&project_dir, 1, &mut erin_key_without_passphrase())
            .err()
            .unwrap();
        let public_key = ssh_public_key_of("erin");
        let without_comment = public_key.rsplit_once(' ').unwrap().0;
        assert!(
            error
                .to_string()
                .contains(&format!("\n  {without_comment}\n")),
            "{error}"
        );
    }

    #[test]
    fn silent_key_gives_an_error_for_a_passphrase() {
        let project_dir = temp_project("erin-silent");
        create_erin(&project_dir, 1);
        let mut key = read_silent_personal_key(&key_path("erin")).unwrap();
        let error = unlock(&project_dir, 1, &mut key).err().unwrap();
        assert_eq!(
            error.to_string(),
            format!("key file {} has a passphrase", key_path("erin").display())
        );
        assert!(key.told.is_empty());
    }

    #[test]
    fn file_with_two_keys_unlocks_the_epochs_of_two_maintainers() {
        let project_dir = temp_project("two-keys-two-epochs");
        let mut created = Vec::new();
        for (epoch, name) in [(1, "bob"), (2, "alice")] {
            let maintainers = BTreeMap::from([(name.to_string(), vec![public_key_of(name)])]);
            created.push(create_epoch(&project_dir, epoch, &maintainers).unwrap());
        }
        let path = project_dir.join("identity");
        let alice = fs::read_to_string(key_path("alice")).unwrap();
        let bob = fs::read_to_string(key_path("bob")).unwrap();
        fs::write(&path, alice + "\n" + &bob).unwrap();
        let mut key = read_personal_key(&path).unwrap();
        for (epoch, created) in [1, 2].into_iter().zip(created) {
            let identity = unlock(&project_dir, epoch, &mut key).unwrap();
            assert_eq!(identity.to_public().to_string(), created.to_string());
        }
        assert_eq!(key.told, BTreeSet::from(["alice".into(), "bob".into()]));
    }

    #[test]
    fn first_maintainer_in_alphabetical_order_matches() {
        let project_dir = temp_project("two-names");
        let maintainers = BTreeMap::from([
            ("carol".to_string(), vec![public_key_of("alice")]),
            ("bob".to_string(), vec![public_key_of("alice")]),
        ]);
        create_epoch(&project_dir, 1, &maintainers).unwrap();
        let mut key = personal_key("alice");
        unlock(&project_dir, 1, &mut key).unwrap();
        assert_eq!(key.told, BTreeSet::from(["bob".into()]));
    }

    #[test]
    fn personal_key_is_read_one_time_for_two_epochs() {
        let project_dir = temp_project("passphrase-epochs");
        let created = [create_erin(&project_dir, 1), create_erin(&project_dir, 2)];
        let mut reads = 0;
        let mut unlock_epoch = unlock_each_epoch(project_dir, || {
            reads += 1;
            erin_key("erin\n")
        });
        for (epoch, created) in [1, 2].into_iter().zip(created) {
            let identity = unlock_epoch(epoch).unwrap();
            assert_eq!(identity.to_public().to_string(), created.to_string());
        }
        drop(unlock_epoch);
        assert_eq!(reads, 1);
    }

    #[test]
    fn envelope_round_trip_with_the_keyring() {
        let project_dir = temp_project("envelope");
        create_alice_and_bob(&project_dir);
        let lines = envelope::encrypt(
            b"assert!(true);\n",
            &public_key(&project_dir, 1).unwrap(),
            1,
            None,
        );
        let identity = unlock(&project_dir, 1, &mut personal_key("alice")).unwrap();
        let body = envelope::decrypt(&lines.unwrap().join("\n"), &identity).unwrap();
        assert_eq!(body, "assert!(true);\n");
    }

    fn alice_and_bob_config() -> Config {
        Config {
            maintainers: BTreeMap::from([
                ("alice".to_string(), vec![public_key_of("alice")]),
                ("bob".to_string(), vec![public_key_of("bob")]),
            ]),
            ..Default::default()
        }
    }

    #[test]
    fn check_finds_no_problems_in_a_correct_keyring() {
        let project_dir = temp_project("check-correct");
        create_alice_and_bob(&project_dir);
        assert_eq!(
            check(&project_dir, &alice_and_bob_config()),
            Vec::<String>::new()
        );
    }

    #[test]
    fn check_finds_a_missing_recipients_file() {
        let project_dir = temp_project("check-missing");
        create_alice_and_bob(&project_dir);
        fs::remove_file(epoch_dir(&project_dir, 1).join("bob.recipients")).unwrap();
        assert_eq!(
            check(&project_dir, &alice_and_bob_config()),
            [format!("{}/e1/bob.recipients is missing", paths::KEYS_DIR)]
        );
    }

    #[test]
    fn check_finds_an_extra_name() {
        let project_dir = temp_project("check-extra-name");
        create_alice_and_bob(&project_dir);
        let mut config = alice_and_bob_config();
        config.maintainers.remove("bob");
        assert_eq!(
            check(&project_dir, &config),
            [
                format!(
                    "{}/e1/bob.age is not a file of a maintainer",
                    paths::KEYS_DIR
                ),
                format!(
                    "{}/e1/bob.recipients is not a file of a maintainer",
                    paths::KEYS_DIR
                )
            ]
        );
    }

    #[test]
    fn check_finds_a_changed_key() {
        let project_dir = temp_project("check-changed");
        create_alice_and_bob(&project_dir);
        let mut config = alice_and_bob_config();
        config
            .maintainers
            .insert("bob".into(), vec![ssh_public_key_of("carol")]);
        assert_eq!(
            check(&project_dir, &config),
            [format!(
                "{}/e1/bob.recipients does not contain the keys of bob in [maintainers]",
                paths::KEYS_DIR
            )]
        );
    }

    #[test]
    fn check_finds_an_extra_directory() {
        let project_dir = temp_project("check-extra-dir");
        create_alice_and_bob(&project_dir);
        fs::create_dir(epoch_dir(&project_dir, 2)).unwrap();
        assert_eq!(
            check(&project_dir, &alice_and_bob_config()),
            [format!(
                "{}/e2 is not an epoch of the project",
                paths::KEYS_DIR
            )]
        );
    }

    #[test]
    fn keygen_writes_a_new_identity_file() {
        use std::os::unix::fs::PermissionsExt;

        let dir = temp_project("keygen");
        let path = dir.join("identity");
        keygen(&path).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        parse_identity(&text).unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);

        let error = keygen(&path).unwrap_err();
        assert!(error.to_string().starts_with("cannot create"));
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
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
