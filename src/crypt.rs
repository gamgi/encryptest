use std::{
    collections::{BTreeMap, btree_map::Entry},
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use age::x25519;
use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};

use crate::{
    config::{self, Config},
    envelope,
    files::{self, Kind},
    keys,
    lang::{Language, Test},
    paths,
};

/// The saved payload of a decrypted test or data file, so that `encr encrypt` can write the same ciphertext again.
#[derive(Debug)]
pub struct CacheEntry {
    hash: String,
    epoch: u32,
    payload: String,
}

/// Gives the source with each plain test body encrypted, and the number of changed tests.
/// Uses each matching entry of the cache one time, and removes it.
pub fn encrypt_source(
    language: Language,
    source: &str,
    recipient: &x25519::Recipient,
    epoch: u32,
    note: Option<&str>,
    cache: &mut Vec<CacheEntry>,
) -> Result<(String, usize)> {
    replace_bodies(language, source, |test, body| {
        if test.excluded || language.is_encrypted(test, body) {
            return Ok(None);
        }
        if let Err(problem) = &test.last_line {
            bail!(
                "cannot encrypt test {}: {problem}: to keep the file in plain text, add it to test-files.extend-exclude",
                test.name
            );
        }
        let lines = envelope_lines(body.as_bytes(), recipient, epoch, note, cache)?;
        Ok(Some(language.render_body(test, &lines.join("\n"))))
    })
}

/// Gives the envelope lines of the plaintext.
/// Uses the payload of the first matching entry of the cache, and removes the entry.
fn envelope_lines(
    plaintext: &[u8],
    recipient: &x25519::Recipient,
    epoch: u32,
    note: Option<&str>,
    cache: &mut Vec<CacheEntry>,
) -> Result<Vec<String>> {
    let hash = hash(plaintext);
    match cache
        .iter()
        .position(|entry| entry.hash == hash && entry.epoch == epoch)
    {
        Some(i) => Ok(envelope::lines(&cache.remove(i).payload, epoch, note)),
        None => envelope::encrypt(plaintext, recipient, epoch, note),
    }
}

fn cache_entry(plaintext: &[u8], epoch: u32, envelope: &str) -> CacheEntry {
    CacheEntry {
        hash: hash(plaintext),
        epoch,
        payload: envelope::payload(envelope),
    }
}

/// Gives the source with each encrypted test body decrypted, and the number of changed tests.
/// Adds an entry to the cache for each decrypted test.
fn decrypt_source(
    language: Language,
    source: &str,
    mut identity: impl FnMut(u32) -> Result<x25519::Identity>,
    cache: &mut Vec<CacheEntry>,
) -> Result<(String, usize)> {
    replace_bodies(language, source, |test, body| {
        let Some(envelope) = language.extract_envelope(test, body) else {
            return Ok(None);
        };
        let epoch = envelope::epoch(&envelope)?;
        let body = envelope::decrypt(&envelope, &identity(epoch)?)?;
        cache.push(cache_entry(body.as_bytes(), epoch, &envelope));
        Ok(Some(body))
    })
}

pub fn hash(plaintext: &[u8]) -> String {
    Sha256::digest(plaintext)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Gives the encrypted data file: the marker line and the payload lines, and a final newline.
fn encrypt_data(
    content: &[u8],
    recipient: &x25519::Recipient,
    epoch: u32,
    note: Option<&str>,
    cache: &mut Vec<CacheEntry>,
) -> Result<Vec<u8>> {
    let lines = envelope_lines(content, recipient, epoch, note, cache)?;
    Ok((lines.join("\n") + "\n").into_bytes())
}

/// Gives the plaintext of an encrypted data file, and adds an entry to the cache.
fn decrypt_data(
    content: &[u8],
    mut identity: impl FnMut(u32) -> Result<x25519::Identity>,
    cache: &mut Vec<CacheEntry>,
) -> Result<Vec<u8>> {
    let envelope = str::from_utf8(content)?;
    let epoch = envelope::epoch(envelope)?;
    let plaintext = envelope::decrypt_bytes(envelope, &identity(epoch)?)?;
    cache.push(cache_entry(&plaintext, epoch, envelope));
    Ok(plaintext)
}

pub fn encrypt(project_dir: &Path, paths: &[PathBuf]) -> Result<()> {
    let mut config = config::load(&project_dir.join(paths::CONFIG_FILE))?;
    let epoch = config.project.epoch;
    let recipient = keys::public_key(project_dir, epoch)?;
    let note = config.encrypt.take().unwrap_or_default().note;
    let cache_dir = paths::run_dir(project_dir)?.join("cache");
    rewrite(
        project_dir,
        paths,
        config,
        "encrypted",
        |path, kind, content| {
            if envelope::is_encrypted_data(content) {
                return Ok(None);
            }
            let cache_file = cache_file(&cache_dir, project_dir, path)?;
            let mut cache = match &cache_file {
                Some(file) => read_cache(file)?,
                None => Vec::new(),
            };
            let changed = match kind {
                Kind::Data => Changed::Data(encrypt_data(
                    content,
                    &recipient,
                    epoch,
                    note.as_deref(),
                    &mut cache,
                )?),
                Kind::Test => {
                    let language = Language::of(path)?;
                    let source = str::from_utf8(content)?;
                    if paths.iter().any(|given| given == path)
                        && language.find_tests(source)?.is_empty()
                    {
                        bail!(
                            "the file contains no tests: to encrypt the whole file, add it to data-files.include"
                        );
                    }
                    let (source, count) = encrypt_source(
                        language,
                        source,
                        &recipient,
                        epoch,
                        note.as_deref(),
                        &mut cache,
                    )?;
                    Changed::Tests(source, count)
                }
            };
            if let Some(file) = cache_file {
                ignore_not_found(fs::remove_file(&file))
                    .with_context(|| format!("cannot delete {}", file.display()))?;
            }
            Ok(Some(changed))
        },
    )?;
    if paths == [project_dir.to_path_buf()] {
        ignore_not_found(fs::remove_dir_all(&cache_dir))
            .with_context(|| format!("cannot delete {}", cache_dir.display()))?;
    }
    Ok(())
}

pub fn decrypt(project_dir: &Path, paths: &[PathBuf], identity_path: Option<&Path>) -> Result<()> {
    let config = config::load(&project_dir.join(paths::CONFIG_FILE))?;
    let identity_path = keys::identity_path(identity_path)?;
    let mut project_keys = project_keys(keys::unlocker(project_dir.to_path_buf(), identity_path));
    let run_dir = paths::run_dir(project_dir)?;
    let cache_dir = run_dir.join("cache");
    rewrite(
        project_dir,
        paths,
        config,
        "decrypted",
        |path, kind, content| {
            let mut cache = Vec::new();
            let Some(changed) = decrypt_file(path, kind, content, &mut project_keys, &mut cache)?
            else {
                return Ok(None);
            };
            if let Some(file) = cache_file(&cache_dir, project_dir, path)?
                && !cache.is_empty()
            {
                paths::create_run_dir(&run_dir)?;
                append_cache(&file, &cache)
                    .with_context(|| format!("cannot write {}", file.display()))?;
            }
            Ok(Some(changed))
        },
    )
}

/// Gives the decrypted content of a file, and adds an entry to the cache for each decryption.
/// The content tells if the file is an encrypted data file.
pub fn decrypt_file(
    path: &Path,
    kind: Kind,
    content: &[u8],
    mut identity: impl FnMut(u32) -> Result<x25519::Identity>,
    cache: &mut Vec<CacheEntry>,
) -> Result<Option<Changed>> {
    if envelope::is_encrypted_data(content) {
        Ok(Some(Changed::Data(decrypt_data(content, identity, cache)?)))
    } else if kind == Kind::Test {
        let language = Language::of(path)?;
        let source = str::from_utf8(content)?;
        let (source, count) = decrypt_source(language, source, &mut identity, cache)?;
        Ok(Some(Changed::Tests(source, count)))
    } else {
        Ok(None)
    }
}

/// Gives the cache file of the source file, or `None` if the source file is not in the project directory.
fn cache_file(cache_dir: &Path, project_dir: &Path, path: &Path) -> Result<Option<PathBuf>> {
    let path = path
        .canonicalize()
        .with_context(|| format!("cannot read {}", path.display()))?;
    let project_dir = project_dir
        .canonicalize()
        .with_context(|| format!("cannot read {}", project_dir.display()))?;
    Ok(path
        .strip_prefix(project_dir)
        .ok()
        .map(|relative| cache_dir.join(relative)))
}

/// Gives the entries in the cache file, and ignores the lines that are not valid.
fn read_cache(file: &Path) -> Result<Vec<CacheEntry>> {
    let text = match fs::read_to_string(file) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        result => result.with_context(|| format!("cannot read {}", file.display()))?,
    };
    Ok(text
        .lines()
        .filter_map(|line| {
            let mut fields = line.split(' ');
            Some(CacheEntry {
                hash: fields.next()?.to_string(),
                epoch: fields.next()?.parse().ok()?,
                payload: fields.next()?.to_string(),
            })
        })
        .collect())
}

fn append_cache(file: &Path, cache: &[CacheEntry]) -> io::Result<()> {
    fs::create_dir_all(file.parent().unwrap())?;
    let text: String = cache
        .iter()
        .map(|entry| format!("{} {} {}\n", entry.hash, entry.epoch, entry.payload))
        .collect();
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)?
        .write_all(text.as_bytes())
}

fn ignore_not_found(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// Writes the file to stdout as `encr decrypt` decrypts it, or without changes and the reason on stderr.
pub fn textconv(project_dir: &Path, path: &Path, identity_path: Option<&Path>) -> Result<()> {
    let content = fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    let unlock = keys::silent_unlocker(project_dir.to_path_buf(), identity_path.map(Into::into));
    let output = plaintext(path, &content, unlock).unwrap_or_else(|e| {
        eprintln!("cannot decrypt {}: {e:#}", path.display());
        content
    });
    io::stdout().write_all(&output)?;
    Ok(())
}

/// Gives the content of a file as `encr decrypt` decrypts it, or the content without changes if it is not encrypted.
fn plaintext(
    path: &Path,
    content: &[u8],
    identity: impl FnMut(u32) -> Result<x25519::Identity>,
) -> Result<Vec<u8>> {
    if envelope::is_encrypted_data(content) {
        let plaintext = decrypt_data(content, identity, &mut Vec::new())?;
        if str::from_utf8(&plaintext).is_ok() {
            return Ok(plaintext);
        }
        let summary = format!(
            "binary data, {} bytes, sha256 {}\n",
            plaintext.len(),
            hash(&plaintext)
        );
        return Ok(summary.into_bytes());
    }
    let Ok(language) = Language::of(path) else {
        return Ok(content.to_vec());
    };
    let (source, _) = decrypt_source(
        language,
        str::from_utf8(content)?,
        identity,
        &mut Vec::new(),
    )?;
    Ok(source.into_bytes())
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

/// The new content of a file.
pub enum Changed {
    Tests(String, usize),
    Data(Vec<u8>),
}

/// Calls `change` with the path, the kind and the content of each file, and writes the changed files.
fn rewrite(
    project_dir: &Path,
    paths: &[PathBuf],
    config: Config,
    verb: &str,
    mut change: impl FnMut(&Path, Kind, &[u8]) -> Result<Option<Changed>>,
) -> Result<()> {
    let test_files = config.test_files.unwrap_or_default();
    let data_files = config.data_files.unwrap_or_default();
    for (found, kind) in files::find(project_dir, paths, &test_files, &data_files)? {
        let path = found.strip_prefix(".").unwrap_or(&found);
        let content = fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
        let changed = change(&found, kind, &content).with_context(|| path.display().to_string())?;
        let (content, message) = match changed {
            Some(Changed::Tests(source, count)) if count > 0 => (
                source.into_bytes(),
                format!("{count} tests in {}", path.display()),
            ),
            Some(Changed::Data(content)) => (content, path.display().to_string()),
            _ => continue,
        };
        fs::write(path, content).with_context(|| format!("cannot write {}", path.display()))?;
        eprintln!("{verb} {message}");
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
        let identity = keys::unlocker(dir.clone(), key_path("alice"))(1).unwrap();
        for (language, source) in FIXTURES {
            let (encrypted, count) = encrypt_source(
                language,
                source,
                &recipient,
                1,
                Some("note"),
                &mut Vec::new(),
            )
            .unwrap();
            let tests = language.find_tests(&encrypted).unwrap();
            assert_eq!(count, tests.len());
            assert!(
                tests
                    .iter()
                    .all(|t| language.is_encrypted(t, &encrypted[t.body.clone()]))
            );

            let (decrypted, _) = decrypt_source(
                language,
                &encrypted,
                |_| Ok(identity.clone()),
                &mut Vec::new(),
            )
            .unwrap();
            assert_eq!(decrypted, source);
        }
    }

    #[test]
    fn encrypt_does_not_change_encrypted_source() {
        let (_, recipient) = alice_project("encrypt-twice");
        for (language, source) in FIXTURES {
            let (encrypted, _) =
                encrypt_source(language, source, &recipient, 1, None, &mut Vec::new()).unwrap();
            let (again, count) =
                encrypt_source(language, &encrypted, &recipient, 1, None, &mut Vec::new()).unwrap();
            assert_eq!(count, 0);
            assert_eq!(again, encrypted);
        }
    }

    #[test]
    fn encrypt_keeps_excluded_tests() {
        let (_, recipient) = alice_project("exclude");
        for (language, source) in [
            (
                Language::Rust,
                "// encr-exclude\n#[test]\nfn a() -> i32 {\n    1\n}\n",
            ),
            (
                Language::Python,
                "# encr-exclude\ndef test_a():\n    assert x\n",
            ),
        ] {
            let (encrypted, count) =
                encrypt_source(language, source, &recipient, 1, None, &mut Vec::new()).unwrap();
            assert_eq!((encrypted.as_str(), count), (source, 0));
        }
    }

    #[test]
    fn non_maintainer_cannot_decrypt() {
        let (dir, recipient) = alice_project("bob");
        let (language, source) = FIXTURES[0];
        let (encrypted, _) =
            encrypt_source(language, source, &recipient, 1, None, &mut Vec::new()).unwrap();
        let result = decrypt_source(
            language,
            &encrypted,
            keys::unlocker(dir, key_path("bob")),
            &mut Vec::new(),
        );
        assert!(result.is_err());
    }

    #[test]
    fn syntax_error_gives_an_error() {
        let (_, recipient) = alice_project("syntax");
        let rust = encrypt_source(
            Language::Rust,
            "#[test]\nfn a() {",
            &recipient,
            1,
            None,
            &mut Vec::new(),
        );
        assert!(rust.is_err());
        let python = encrypt_source(
            Language::Python,
            "def test_a(:\n",
            &recipient,
            1,
            None,
            &mut Vec::new(),
        );
        assert!(python.is_err());
    }

    #[test]
    fn unsupported_return_type_gives_an_error() {
        let (_, recipient) = alice_project("return-type");
        let source = "#[test_case(2 => 4)]\nfn double(x: i32) -> i32 {\n    x * 2\n}\n";
        let error = encrypt_source(Language::Rust, source, &recipient, 1, None, &mut Vec::new())
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "cannot encrypt test double: the return type i32 is not supported: to keep the file in plain text, add it to test-files.extend-exclude"
        );
    }

    const TWO_TESTS: &str =
        "#[test]\nfn a() {\n    one();\n}\n\n#[test]\nfn b() {\n    two();\n}\n";

    /// Encrypts the source, and gives the encrypted source and the cache that decryption makes.
    fn encrypted_and_cache(
        name: &str,
        language: Language,
        source: &str,
        note: Option<&str>,
    ) -> (x25519::Recipient, String, Vec<CacheEntry>) {
        let (dir, recipient) = alice_project(name);
        let identity = keys::unlocker(dir, key_path("alice"))(1).unwrap();
        let (encrypted, _) =
            encrypt_source(language, source, &recipient, 1, note, &mut Vec::new()).unwrap();
        let mut cache = Vec::new();
        decrypt_source(language, &encrypted, |_| Ok(identity.clone()), &mut cache).unwrap();
        (recipient, encrypted, cache)
    }

    fn payloads(source: &str) -> Vec<String> {
        let tests = Language::Rust.find_tests(source).unwrap();
        tests
            .iter()
            .map(|t| {
                let envelope = Language::Rust.extract_envelope(t, &source[t.body.clone()]);
                envelope::payload(&envelope.unwrap())
            })
            .collect()
    }

    #[test]
    fn unchanged_test_gets_the_same_bytes_from_the_cache() {
        for (language, source) in FIXTURES {
            let (recipient, encrypted, mut cache) =
                encrypted_and_cache("cache-same", language, source, Some("note"));
            let (again, _) =
                encrypt_source(language, source, &recipient, 1, Some("note"), &mut cache).unwrap();
            assert_eq!(again, encrypted);
            assert!(cache.is_empty());
        }
    }

    #[test]
    fn changed_test_and_old_epoch_get_a_new_ciphertext() {
        let (recipient, encrypted, mut cache) =
            encrypted_and_cache("cache-changed", Language::Rust, TWO_TESTS, None);
        let old = payloads(&encrypted);
        let changed = TWO_TESTS.replace("one", "three");
        let (again, _) =
            encrypt_source(Language::Rust, &changed, &recipient, 1, None, &mut cache).unwrap();
        let new = payloads(&again);
        assert_ne!(new[0], old[0]);
        assert_eq!(new[1], old[1]);

        let (recipient, encrypted, mut cache) =
            encrypted_and_cache("cache-epoch", Language::Rust, TWO_TESTS, None);
        let old = payloads(&encrypted);
        let (again, _) =
            encrypt_source(Language::Rust, TWO_TESTS, &recipient, 2, None, &mut cache).unwrap();
        assert!(
            payloads(&again)
                .iter()
                .all(|payload| !old.contains(payload))
        );
    }

    #[test]
    fn two_tests_with_the_same_body_get_different_ciphertexts() {
        let one = "#[test]\nfn a() {\n    same();\n}\n";
        let (recipient, _, mut cache) =
            encrypted_and_cache("cache-twins", Language::Rust, one, None);
        let two = format!("{one}\n#[test]\nfn b() {{\n    same();\n}}\n");
        let (encrypted, _) =
            encrypt_source(Language::Rust, &two, &recipient, 1, None, &mut cache).unwrap();
        let payloads = payloads(&encrypted);
        assert_ne!(payloads[0], payloads[1]);
    }

    #[test]
    fn new_note_gives_the_new_marker_and_the_saved_payload() {
        let (recipient, encrypted, mut cache) =
            encrypted_and_cache("cache-note", Language::Rust, TWO_TESTS, Some("old"));
        let (again, _) = encrypt_source(
            Language::Rust,
            TWO_TESTS,
            &recipient,
            1,
            Some("new"),
            &mut cache,
        )
        .unwrap();
        assert_eq!(
            again,
            encrypted.replace("encryptest 1e1 - old", "encryptest 1e1 - new")
        );
    }

    #[test]
    fn encrypt_deletes_the_cache() {
        let (dir, _) = alice_project("cache-files");
        fs::write(dir.join(paths::CONFIG_FILE), "").unwrap();
        fs::write(dir.join("a.rs"), TWO_TESTS).unwrap();
        fs::write(dir.join("b.rs"), TWO_TESTS).unwrap();
        let all = [dir.clone()];
        encrypt(&dir, &all).unwrap();
        let encrypted = fs::read_to_string(dir.join("a.rs")).unwrap();

        decrypt(&dir, &all, Some(&key_path("alice"))).unwrap();
        let run_dir = dir.join(paths::RUN_DIR);
        let cache_dir = run_dir.join("cache");
        assert!(cache_dir.join("a.rs").exists());
        assert_eq!(
            fs::read_to_string(run_dir.join(".gitignore")).unwrap(),
            "*\n"
        );

        encrypt(&dir, &[dir.join("a.rs")]).unwrap();
        assert_eq!(fs::read_to_string(dir.join("a.rs")).unwrap(), encrypted);
        assert!(!cache_dir.join("a.rs").exists());
        assert!(cache_dir.join("b.rs").exists());

        encrypt(&dir, &all).unwrap();
        assert!(!cache_dir.exists());
    }

    const BINARY: [u8; 5] = [0x00, 0xff, 0xfe, b'\n', 0x80];

    /// Makes a project with a text data file, a binary data file and a test file.
    fn data_project(name: &str) -> PathBuf {
        let (dir, _) = alice_project(name);
        let config = "[data-files]\ninclude = [\"*.snap\", \"*.bin\"]\n";
        fs::write(dir.join(paths::CONFIG_FILE), config).unwrap();
        fs::write(dir.join("a.snap"), "snapshot\n").unwrap();
        fs::write(dir.join("b.bin"), BINARY).unwrap();
        fs::write(dir.join("c.rs"), TWO_TESTS).unwrap();
        dir
    }

    #[test]
    fn decrypt_after_encrypt_gives_the_same_bytes_of_data_files() {
        let dir = data_project("data-round-trip");
        let all = [dir.clone()];
        encrypt(&dir, &all).unwrap();
        for file in ["a.snap", "b.bin"] {
            assert!(envelope::is_encrypted_data(
                &fs::read(dir.join(file)).unwrap()
            ));
        }
        let rust = fs::read_to_string(dir.join("c.rs")).unwrap();
        assert!(!envelope::is_encrypted_data(rust.as_bytes()));
        assert_ne!(rust, TWO_TESTS);

        decrypt(&dir, &all, Some(&key_path("alice"))).unwrap();
        assert_eq!(fs::read(dir.join("a.snap")).unwrap(), b"snapshot\n");
        assert_eq!(fs::read(dir.join("b.bin")).unwrap(), BINARY);
        assert_eq!(fs::read_to_string(dir.join("c.rs")).unwrap(), TWO_TESTS);
    }

    #[test]
    fn unchanged_data_file_gets_the_same_bytes_from_the_cache() {
        let dir = data_project("data-cache");
        let all = [dir.clone()];
        encrypt(&dir, &all).unwrap();
        let encrypted = ["a.snap", "b.bin"].map(|file| fs::read(dir.join(file)).unwrap());
        decrypt(&dir, &all, Some(&key_path("alice"))).unwrap();
        fs::write(dir.join("a.snap"), "changed\n").unwrap();

        encrypt(&dir, &all).unwrap();
        assert_eq!(fs::read(dir.join("b.bin")).unwrap(), encrypted[1]);
        let snapshot = fs::read(dir.join("a.snap")).unwrap();
        assert!(envelope::is_encrypted_data(&snapshot));
        assert_ne!(snapshot, encrypted[0]);
    }

    #[test]
    fn content_of_a_given_file_tells_how_to_decrypt_it() {
        let dir = data_project("data-given");
        encrypt(&dir, &[dir.join("b.bin")]).unwrap();
        let other = dir.join("other.txt");
        fs::copy(dir.join("b.bin"), &other).unwrap();
        let encrypted = fs::read(&other).unwrap();

        encrypt(&dir, std::slice::from_ref(&other)).unwrap();
        assert_eq!(fs::read(&other).unwrap(), encrypted);
        decrypt(&dir, std::slice::from_ref(&other), Some(&key_path("alice"))).unwrap();
        assert_eq!(fs::read(&other).unwrap(), BINARY);
    }

    #[test]
    fn textconv_gives_the_plaintext_of_each_kind_of_file() {
        let dir = data_project("textconv");
        encrypt(&dir, std::slice::from_ref(&dir)).unwrap();
        let identity = keys::unlocker(dir.clone(), key_path("alice"))(1).unwrap();
        let plaintext_of = |file: &str| {
            let path = dir.join(file);
            plaintext(&path, &fs::read(&path).unwrap(), |_| Ok(identity.clone())).unwrap()
        };
        assert_eq!(plaintext_of("a.snap"), b"snapshot\n");
        assert_eq!(
            String::from_utf8(plaintext_of("b.bin")).unwrap(),
            format!("binary data, 5 bytes, sha256 {}\n", hash(&BINARY))
        );
        assert_eq!(plaintext_of("c.rs"), TWO_TESTS.as_bytes());
    }

    #[test]
    fn textconv_does_not_read_a_key_for_a_file_without_an_envelope() {
        for (file, content) in [("a.rs", TWO_TESTS), ("a.snap", "snapshot\n")] {
            let output = plaintext(Path::new(file), content.as_bytes(), |_| {
                panic!("the key was read")
            });
            assert_eq!(output.unwrap(), content.as_bytes());
        }
    }

    #[test]
    fn textconv_without_a_key_of_a_maintainer_gives_an_error() {
        let dir = data_project("textconv-no-key");
        encrypt(&dir, std::slice::from_ref(&dir)).unwrap();
        for (key, reason) in [
            ("bob", "not a key of a maintainer"),
            ("erin", "has a passphrase"),
        ] {
            for file in ["a.snap", "c.rs"] {
                let path = dir.join(file);
                let unlock = keys::silent_unlocker(dir.clone(), Some(key_path(key)));
                let error = plaintext(&path, &fs::read(&path).unwrap(), unlock).unwrap_err();
                assert!(format!("{error:#}").contains(reason), "{error:#}");
            }
        }
    }

    #[test]
    fn given_test_file_without_tests_gives_an_error() {
        let dir = data_project("data-no-tests");
        let main = dir.join("main.rs");
        fs::write(&main, "fn main() {}\n").unwrap();
        encrypt(&dir, std::slice::from_ref(&dir)).unwrap();
        let error = encrypt(&dir, &[main]).unwrap_err();
        assert!(
            format!("{error:#}").contains("contains no tests"),
            "{error:#}"
        );
    }
}
