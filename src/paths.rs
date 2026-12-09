use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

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

#[derive(Debug, PartialEq)]
pub struct GitRepo {
    pub git_dir: PathBuf,
    /// The project directory, relative to the work tree.
    pub project_path: PathBuf,
}

/// Finds the first `.git` in the project directory or above it, as git does.
#[cfg_attr(not(test), expect(dead_code, reason = "task T6 uses it in run.rs"))]
pub fn find_git_repo(project_dir: &Path) -> Result<Option<GitRepo>> {
    let project_dir = project_dir
        .canonicalize()
        .with_context(|| format!("cannot read {}", project_dir.display()))?;
    for work_tree in project_dir.ancestors() {
        let dot_git = work_tree.join(".git");
        let git_dir = if dot_git.is_dir() {
            dot_git
        } else if dot_git.is_file() {
            work_tree.join(read_gitdir_line(&dot_git)?)
        } else {
            continue;
        };
        let project_path = project_dir.strip_prefix(work_tree)?.to_path_buf();
        return Ok(Some(GitRepo {
            git_dir,
            project_path,
        }));
    }
    Ok(None)
}

fn read_gitdir_line(dot_git: &Path) -> Result<PathBuf> {
    let text = fs::read_to_string(dot_git)
        .with_context(|| format!("cannot read {}", dot_git.display()))?;
    match text.lines().find_map(|line| line.strip_prefix("gitdir: ")) {
        Some(path) => Ok(PathBuf::from(path.trim_end())),
        None => bail!("no gitdir line in {}", dot_git.display()),
    }
}

/// Gives a path in the temporary directory that is different for each test process.
#[cfg(test)]
pub fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("{}-{}-{name}", name!(), std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str, subdirs: &str) -> PathBuf {
        let dir = temp(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join(subdirs)).unwrap();
        dir.canonicalize().unwrap()
    }

    fn repo(git_dir: PathBuf, project_path: &str) -> Option<GitRepo> {
        let project_path = PathBuf::from(project_path);
        Some(GitRepo {
            git_dir,
            project_path,
        })
    }

    #[test]
    fn finds_a_git_directory() {
        let dir = temp_dir("git-dir", ".git");
        assert_eq!(find_git_repo(&dir).unwrap(), repo(dir.join(".git"), ""));
    }

    #[test]
    fn finds_the_git_directory_from_a_subdirectory() {
        let dir = temp_dir("git-subdir", ".git");
        fs::create_dir_all(dir.join("a/b")).unwrap();
        assert_eq!(
            find_git_repo(&dir.join("a/b")).unwrap(),
            repo(dir.join(".git"), "a/b")
        );
    }

    #[test]
    fn reads_an_absolute_path_in_a_git_file() {
        let dir = temp_dir("git-file-absolute", "tree/sub");
        let git_dir = dir.join("main/.git/worktrees/tree");
        fs::write(
            dir.join("tree/.git"),
            format!("gitdir: {}\n", git_dir.display()),
        )
        .unwrap();
        assert_eq!(
            find_git_repo(&dir.join("tree/sub")).unwrap(),
            repo(git_dir, "sub")
        );
    }

    #[test]
    fn reads_a_relative_path_in_a_git_file() {
        let dir = temp_dir("git-file-relative", "tree");
        fs::write(
            dir.join("tree/.git"),
            "gitdir: ../main/.git/worktrees/tree\n",
        )
        .unwrap();
        assert_eq!(
            find_git_repo(&dir.join("tree")).unwrap(),
            repo(dir.join("tree/../main/.git/worktrees/tree"), "")
        );
    }

    #[test]
    fn gives_nothing_outside_a_git_repository() {
        let dir = temp_dir("no-git", "");
        assert_eq!(find_git_repo(&dir).unwrap(), None);
    }
}
