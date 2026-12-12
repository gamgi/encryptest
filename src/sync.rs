use std::{collections::BTreeSet, fs, path::Path};

use anyhow::{Result, bail};

use crate::{
    config::{self, Config},
    keys, paths,
};

pub fn sync(identity_path: Option<&Path>) -> Result<()> {
    sync_keyring(Path::new("."), &keys::identity_path(identity_path)?)
}

pub fn rotate() -> Result<()> {
    rotate_keyring(Path::new("."))
}

/// Rotates the project key only if the keyring has no problems that a check without a private key finds.
fn rotate_keyring(project_dir: &Path) -> Result<()> {
    let config_path = project_dir.join(paths::CONFIG_FILE);
    let config = config::load(&config_path)?;
    let problems = keys::check(project_dir, &config);
    if !problems.is_empty() {
        bail!(
            "the keyring is not correct: run encr keys sync\n{}",
            problems.join("\n")
        );
    }
    create_next_epoch(project_dir, &config_path, &config)
}

fn create_next_epoch(project_dir: &Path, config_path: &Path, config: &Config) -> Result<()> {
    let epoch = config.project.epoch + 1;
    keys::create_epoch(project_dir, epoch, &config.maintainers)?;
    config::set_epoch(config_path, epoch)?;
    eprintln!("rotated the project key to e{epoch}");
    Ok(())
}

/// Makes the keyring agree with `[maintainers]`, and rotates the project key if a name or a key was removed.
fn sync_keyring(project_dir: &Path, identity_path: &Path) -> Result<()> {
    let config_path = project_dir.join(paths::CONFIG_FILE);
    let config = config::load(&config_path)?;
    let recipients = keys::parse_maintainers(&config.maintainers)?;
    let personal_key = keys::read_personal_key(identity_path)?;
    let mut removed = false;
    let mut epochs = Vec::new();
    for epoch in 1..=config.project.epoch {
        let dir = keys::epoch_dir(project_dir, epoch);
        let other_names: BTreeSet<String> = keys::file_names(&dir)
            .iter()
            .filter_map(|file| {
                file.strip_suffix(".age")
                    .or_else(|| file.strip_suffix(".recipients"))
            })
            .filter(|name| !config.maintainers.contains_key(*name))
            .map(String::from)
            .collect();
        removed |= !other_names.is_empty();
        let mut outdated = Vec::new();
        for (name, maintainer_keys) in &config.maintainers {
            let wanted = keys::trimmed_keys(maintainer_keys.iter().map(String::as_str));
            let found = keys::read_recipients(project_dir, epoch, name);
            removed |= found
                .as_ref()
                .is_some_and(|found| !found.is_subset(&wanted));
            if found != Some(wanted) || !dir.join(format!("{name}.age")).is_file() {
                outdated.push(name);
            }
        }
        let project_key = match outdated.is_empty() {
            true => {
                keys::try_unlock(project_dir, epoch, &personal_key)?;
                None
            }
            false => Some(keys::unlock(project_dir, epoch, &personal_key)?),
        };
        epochs.push((epoch, dir, project_key, outdated, other_names));
    }

    let mut changed = removed;
    for (epoch, dir, project_key, outdated, other_names) in epochs {
        if let Some(project_key) = &project_key {
            for name in outdated {
                keys::write_maintainer_files(
                    &dir,
                    name,
                    &config.maintainers[name],
                    &recipients[name.as_str()],
                    project_key,
                )?;
                eprintln!("e{epoch}: encrypted the project key to {name}");
                changed = true;
            }
        }
        for name in other_names {
            for file in [format!("{name}.age"), format!("{name}.recipients")] {
                if dir.join(&file).exists() {
                    fs::remove_file(dir.join(&file))?;
                }
            }
            eprintln!("e{epoch}: deleted the files of {name}");
        }
    }
    if removed {
        create_next_epoch(project_dir, &config_path, &config)?;
    }

    let problems = keys::check(project_dir, &config::load(&config_path)?);
    if !problems.is_empty() {
        bail!("the keyring is not correct:\n{}", problems.join("\n"));
    }
    if !changed {
        eprintln!("the keyring is correct");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, path::PathBuf};

    use super::*;

    fn key_path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/keys/{name}.key"))
    }

    fn public_key_of(name: &str) -> String {
        let path = key_path(name).with_extension("key.pub");
        match fs::read_to_string(&path) {
            Ok(text) => text.trim().to_string(),
            Err(_) => {
                let text = fs::read_to_string(key_path(name)).unwrap();
                let secret = text.lines().find(|l| l.starts_with("AGE-SECRET-KEY-"));
                let identity: age::x25519::Identity = secret.unwrap().parse().unwrap();
                identity.to_public().to_string()
            }
        }
    }

    fn config_text(epoch: u32, names: &[&str]) -> String {
        let mut text =
            format!("# The project.\n[project]\nepoch = {epoch} # current\n\n[maintainers]\n");
        for name in names {
            text += &format!("{name} = [\"{}\"]\n", public_key_of(name));
        }
        text
    }

    /// Makes a project with the epochs e1 to e<epochs> for the maintainers.
    fn project(dir_name: &str, epochs: u32, names: &[&str]) -> PathBuf {
        let dir = paths::temp(dir_name);
        fs::remove_dir_all(&dir).ok();
        fs::create_dir_all(&dir).unwrap();
        let config_path = dir.join(paths::CONFIG_FILE);
        fs::write(&config_path, config_text(epochs, names)).unwrap();
        let maintainers = config::load(&config_path).unwrap().maintainers;
        for epoch in 1..=epochs {
            keys::create_epoch(&dir, epoch, &maintainers).unwrap();
        }
        dir
    }

    fn unlocks(dir: &Path, epoch: u32, name: &str) -> bool {
        let unlocked = keys::try_unlock(
            dir,
            epoch,
            &keys::read_personal_key(&key_path(name)).unwrap(),
        )
        .unwrap();
        unlocked.is_some_and(|key| {
            key.to_public().to_string() == keys::public_key(dir, epoch).unwrap().to_string()
        })
    }

    fn files_on_disk(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        let keys_dir = dir.join(paths::KEYS_DIR);
        let mut files = BTreeMap::from([(
            PathBuf::from(paths::CONFIG_FILE),
            fs::read(dir.join(paths::CONFIG_FILE)).unwrap(),
        )]);
        for epoch in keys::file_names(&keys_dir) {
            for file in keys::file_names(&keys_dir.join(&epoch)) {
                let path = keys_dir.join(&epoch).join(&file);
                files.insert(path.clone(), fs::read(path).unwrap());
            }
        }
        files
    }

    #[test]
    fn added_maintainer_unlocks_each_epoch() {
        let dir = project("sync-add", 2, &["alice"]);
        fs::write(
            dir.join(paths::CONFIG_FILE),
            config_text(2, &["alice", "carol"]),
        )
        .unwrap();
        sync_keyring(&dir, &key_path("alice")).unwrap();
        let config = config::load(&dir.join(paths::CONFIG_FILE)).unwrap();
        assert_eq!(keys::check(&dir, &config), Vec::<String>::new());
        assert_eq!(config.project.epoch, 2);
        for epoch in 1..=2 {
            assert!(unlocks(&dir, epoch, "carol"));
        }
    }

    #[test]
    fn removed_maintainer_rotates_the_project_key() {
        let dir = project("sync-remove", 2, &["alice", "carol"]);
        fs::write(dir.join(paths::CONFIG_FILE), config_text(2, &["alice"])).unwrap();
        sync_keyring(&dir, &key_path("alice")).unwrap();
        for epoch in 1..=3 {
            let files = keys::file_names(&keys::epoch_dir(&dir, epoch));
            assert!(
                files.iter().all(|file| !file.starts_with("carol")),
                "{files:?}"
            );
        }
        assert_eq!(
            fs::read_to_string(dir.join(paths::CONFIG_FILE)).unwrap(),
            config_text(3, &["alice"])
        );
        assert!(!unlocks(&dir, 3, "carol"));
        assert!(unlocks(&dir, 3, "alice"));
    }

    #[test]
    fn correct_keyring_does_not_change() {
        let dir = project("sync-correct", 2, &["alice", "carol"]);
        let before = files_on_disk(&dir);
        sync_keyring(&dir, &key_path("alice")).unwrap();
        assert_eq!(files_on_disk(&dir), before);
    }

    #[test]
    fn non_maintainer_cannot_sync_a_change() {
        let dir = project("sync-other", 1, &["alice"]);
        fs::write(
            dir.join(paths::CONFIG_FILE),
            config_text(1, &["alice", "carol"]),
        )
        .unwrap();
        let before = files_on_disk(&dir);
        let error = sync_keyring(&dir, &key_path("bob")).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("is not a key of a maintainer in e1")
        );
        assert_eq!(files_on_disk(&dir), before);
    }

    #[test]
    fn keyring_with_a_problem_stops_the_rotation() {
        let dir = project("rotate-problem", 1, &["alice"]);
        fs::write(
            dir.join(paths::CONFIG_FILE),
            config_text(1, &["alice", "carol"]),
        )
        .unwrap();
        let before = files_on_disk(&dir);
        let error = rotate_keyring(&dir).unwrap_err();
        assert!(
            error.to_string().contains("e1/carol.age is missing"),
            "{error}"
        );
        assert_eq!(files_on_disk(&dir), before);
        assert!(!keys::epoch_dir(&dir, 2).exists());
    }
}
