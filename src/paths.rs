macro_rules! name {
    () => {
        env!("CARGO_PKG_NAME")
    };
}

pub const CONFIG_FILE: &str = concat!(name!(), ".toml");
pub const KEYS_DIR: &str = concat!(".", name!(), "/keys");
pub const BACKUP_DIR: &str = concat!(".", name!(), "/backup");
/// The backup directory in a git repository.
pub const GIT_BACKUP_DIR: &str = concat!(".git/", name!(), "/backup");
/// The personal key file, relative to the home directory.
pub const IDENTITY_FILE: &str = concat!(".config/", name!(), "/identity");
/// The prefix of the environment variables: the name in upper case.
pub const ENV_PREFIX: &str = "ENCRYPTEST_";

/// Gives a path in the temporary directory that is different for each test process.
#[cfg(test)]
pub fn temp(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("{}-{}-{name}", name!(), std::process::id()))
}
