use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use anyhow::Result;
use ignore::{
    DirEntry, WalkBuilder,
    gitignore::{Gitignore, GitignoreBuilder},
};

use crate::config::{DataFiles, Files};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Test,
    Data,
}

/// The files of one table in the configuration.
struct Selection {
    included: Gitignore,
    excluded: Gitignore,
    respect_gitignore: bool,
}

impl Selection {
    fn new(
        project_dir: &Path,
        include: [&Vec<String>; 2],
        exclude: [&Vec<String>; 2],
        respect_gitignore: bool,
    ) -> Result<Self> {
        Ok(Self {
            included: matcher(project_dir, &include)?,
            excluded: matcher(project_dir, &exclude)?,
            respect_gitignore,
        })
    }
}

/// Gives the files, and the test files and data files in each directory, recursively, with their kind.
pub fn find(
    project_dir: &Path,
    paths: &[PathBuf],
    test_files: &Files,
    data_files: &DataFiles,
) -> Result<Vec<(PathBuf, Kind)>> {
    let tests = Selection::new(
        project_dir,
        [&test_files.include, &test_files.extend_include],
        [&test_files.exclude, &test_files.extend_exclude],
        test_files.respect_gitignore,
    )?;
    let data = Selection::new(
        project_dir,
        [&data_files.include, &data_files.extend_include],
        [&data_files.exclude, &data_files.extend_exclude],
        data_files.respect_gitignore,
    )?;
    let mut files = Vec::new();
    for path in paths {
        if !path.is_dir() {
            let kind = if is_included(&data.included, path) {
                Kind::Data
            } else {
                Kind::Test
            };
            files.push((path.clone(), kind));
            continue;
        }
        // The map keeps the order of the walk, and a data file replaces a test file.
        let mut found = BTreeMap::new();
        for (selection, kind) in [(&tests, Kind::Test), (&data, Kind::Data)] {
            for file in walk(project_dir, path, selection)? {
                found.insert(file, kind);
            }
        }
        files.extend(found);
    }
    Ok(files)
}

fn walk(project_dir: &Path, dir: &Path, selection: &Selection) -> Result<Vec<PathBuf>> {
    let mut ignored = vec![selection.excluded.clone()];
    if selection.respect_gitignore {
        ignored.extend(parent_gitignores(project_dir, dir)?);
    }
    let walk = WalkBuilder::new(dir)
        .standard_filters(false)
        .git_ignore(selection.respect_gitignore)
        .require_git(false)
        .sort_by_file_name(Ord::cmp)
        .filter_entry(move |entry| !is_skipped(entry, &ignored))
        .build();
    let mut files = Vec::new();
    for entry in walk {
        let path = entry?.into_path();
        if path.is_file() && is_included(&selection.included, &path) {
            files.push(path);
        }
    }
    Ok(files)
}

/// Matches the file, and each directory above it as in gitignore, for example `data/`.
fn is_included(included: &Gitignore, file: &Path) -> bool {
    // `matched_path_or_any_parents` panics for a path outside the root.
    let outside = file.has_root() && !file.starts_with(included.path());
    let matched = if outside {
        included.matched(file, false)
    } else {
        included.matched_path_or_any_parents(file, false)
    };
    matched.is_ignore()
}

fn matcher(project_dir: &Path, pattern_lists: &[&Vec<String>; 2]) -> Result<Gitignore> {
    let mut builder = GitignoreBuilder::new(project_dir);
    for pattern in pattern_lists.iter().copied().flatten() {
        builder.add_line(None, pattern)?;
    }
    Ok(builder.build()?)
}

fn is_skipped(entry: &DirEntry, ignored: &[Gitignore]) -> bool {
    let is_dir = entry.file_type().is_some_and(|t| t.is_dir());
    ignored
        .iter()
        .any(|gitignore| gitignore.matched(entry.path(), is_dir).is_ignore())
}

/// Reads the `.gitignore` files of the project in the directories above `dir`.
// The walk reads the `.gitignore` files only in `dir` and below it.
fn parent_gitignores(project_dir: &Path, dir: &Path) -> Result<Vec<Gitignore>> {
    let path = project_dir.join(dir);
    let Ok(relative) = path.strip_prefix(project_dir) else {
        return Ok(Vec::new());
    };
    relative
        .ancestors()
        .skip(1)
        .map(|parent| project_dir.join(parent).join(".gitignore"))
        .filter(|file| file.is_file())
        .map(|file| match Gitignore::new(file) {
            (_, Some(error)) => Err(error.into()),
            (gitignore, None) => Ok(gitignore),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn temp_project(name: &str, files: &[&str]) -> PathBuf {
        let dir = crate::paths::temp(name);
        fs::remove_dir_all(&dir).ok();
        for file in files {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        dir
    }

    /// Finds the test files without data files.
    fn find_tests(dir: &Path, paths: &[PathBuf], settings: &Files) -> Vec<PathBuf> {
        let files = find(dir, paths, settings, &DataFiles::default()).unwrap();
        files.into_iter().map(|(file, _)| file).collect()
    }

    fn find_in(dir: &Path, settings: &Files) -> Vec<PathBuf> {
        find_tests(dir, &[dir.to_path_buf()], settings)
            .into_iter()
            .map(|file| file.strip_prefix(dir).unwrap().to_path_buf())
            .collect()
    }

    #[test]
    fn skips_hidden_and_target_directories() {
        let files = ["a/b.rs", "a/c.txt", ".git/d.rs", "target/e.rs", "test_f.py"];
        let dir = temp_project("files", &files);
        let given = [dir.clone(), dir.join("a/c.txt")];
        assert_eq!(
            find_tests(&dir, &given, &Files::default()),
            [
                dir.join("a/b.rs"),
                dir.join("test_f.py"),
                dir.join("a/c.txt")
            ]
        );
    }

    #[test]
    fn finds_only_the_python_files_that_pytest_collects() {
        let files = [
            "app/db.py",
            "tests/test_calc.py",
            "tests/calc_test.py",
            "src/lib.rs",
        ];
        let dir = temp_project("pytest", &files);
        assert_eq!(
            find_in(&dir, &Files::default()),
            [
                Path::new("src/lib.rs"),
                Path::new("tests/calc_test.py"),
                Path::new("tests/test_calc.py")
            ]
        );
    }

    #[test]
    fn extend_include_finds_more_files() {
        let dir = temp_project("include", &["a.pyw", "b.txt", "c/d.txt", "d.txt"]);
        let settings = Files {
            extend_include: vec!["*.pyw".into(), "c/*.txt".into()],
            ..Files::default()
        };
        assert_eq!(
            find_in(&dir, &settings),
            [Path::new("a.pyw"), Path::new("c/d.txt")]
        );
    }

    #[test]
    fn include_and_exclude_replace_the_defaults() {
        let files = ["a.rs", "b.py", "c/d.rs", "target/e.rs", ".f/g.rs"];
        let dir = temp_project("replace", &files);
        let settings = Files {
            include: vec!["c/*.rs".into(), "*/e.rs".into(), "*/g.rs".into()],
            exclude: vec!["target/".into()],
            ..Files::default()
        };
        assert_eq!(
            find_in(&dir, &settings),
            [Path::new(".f/g.rs"), Path::new("c/d.rs")]
        );
    }

    #[test]
    fn extend_exclude_skips_names_and_paths() {
        let files = [
            "a/third_party/test_b.py",
            "examples/c/test_d.py",
            "examples/e_test.py",
        ];
        let dir = temp_project("exclude", &files);
        let settings = Files {
            extend_exclude: vec!["third_party".into(), "examples/**/test_*.py".into()],
            ..Files::default()
        };
        assert_eq!(find_in(&dir, &settings), [Path::new("examples/e_test.py")]);
        let excluded = dir.join("a/third_party/test_b.py");
        assert_eq!(
            find_tests(&dir, std::slice::from_ref(&excluded), &settings),
            [excluded]
        );
    }

    #[test]
    fn respects_gitignore_files_in_the_project() {
        let files = [
            "a_test.py",
            "b_test.py",
            "sub/c_test.py",
            "sub/d/e_test.py",
            "sub/d/f_test.py",
        ];
        let dir = temp_project("gitignore", &files);
        fs::write(dir.join(".gitignore"), "b_test.py\n").unwrap();
        fs::write(dir.join("sub/.gitignore"), "/c_test.py\nd/e_test.py\n").unwrap();
        assert_eq!(
            find_in(&dir, &Files::default()),
            [Path::new("a_test.py"), Path::new("sub/d/f_test.py")]
        );
        let sub = find_tests(&dir, &[dir.join("sub/d")], &Files::default());
        assert_eq!(sub, [dir.join("sub/d/f_test.py")]);
        let settings = Files {
            respect_gitignore: false,
            ..Files::default()
        };
        assert_eq!(find_in(&dir, &settings).len(), files.len());
    }

    #[test]
    fn file_in_the_two_tables_is_a_data_file() {
        let files = [
            "a/snapshots/b.snap",
            "a/snapshots/c.rs",
            "a/test_d.py",
            "e.rs",
            "target/snapshots/f.snap",
            "golden/g.txt",
            "golden/h.rs",
        ];
        let dir = temp_project("kinds", &files);
        fs::write(dir.join(".gitignore"), "h.rs\n").unwrap();
        let data_files = DataFiles {
            include: vec!["**/snapshots/*".into()],
            extend_include: vec!["golden/**".into()],
            respect_gitignore: false,
            ..DataFiles::default()
        };
        let found = find(
            &dir,
            std::slice::from_ref(&dir),
            &Files::default(),
            &data_files,
        )
        .unwrap();
        let relative: Vec<_> = found
            .iter()
            .map(|(file, kind)| (file.strip_prefix(&dir).unwrap().to_str().unwrap(), *kind))
            .collect();
        assert_eq!(
            relative,
            [
                ("a/snapshots/b.snap", Kind::Data),
                ("a/snapshots/c.rs", Kind::Data),
                ("a/test_d.py", Kind::Test),
                ("e.rs", Kind::Test),
                ("golden/g.txt", Kind::Data),
                ("golden/h.rs", Kind::Data),
            ]
        );
    }

    #[test]
    fn given_file_in_data_files_include_is_a_data_file() {
        let dir = temp_project("given-kinds", &["a.snap", "b.txt", "target/c.snap"]);
        let data_files = DataFiles {
            include: vec!["*.snap".into()],
            ..DataFiles::default()
        };
        let given = ["a.snap", "b.txt", "target/c.snap"].map(|file| dir.join(file));
        let found = find(&dir, &given, &Files::default(), &data_files).unwrap();
        let kinds: Vec<Kind> = found.into_iter().map(|(_, kind)| kind).collect();
        assert_eq!(kinds, [Kind::Data, Kind::Test, Kind::Data]);
    }

    #[test]
    fn directory_pattern_selects_the_files_in_the_directory() {
        let files = [
            "data/a.bin",
            "data/b/c.txt",
            "d.txt",
            "tests/e.txt",
            "tests/f.rs",
        ];
        let dir = temp_project("directories", &files);
        let test_files = Files {
            include: vec!["tests/".into()],
            ..Files::default()
        };
        let data_files = DataFiles {
            include: vec!["data/".into()],
            ..DataFiles::default()
        };
        let mut paths = vec![dir.clone()];
        paths.extend(["data/a.bin", "d.txt"].map(|file| dir.join(file)));
        let found = find(&dir, &paths, &test_files, &data_files).unwrap();
        let relative: Vec<_> = found
            .iter()
            .map(|(file, kind)| (file.strip_prefix(&dir).unwrap().to_str().unwrap(), *kind))
            .collect();
        assert_eq!(
            relative,
            [
                ("data/a.bin", Kind::Data),
                ("data/b/c.txt", Kind::Data),
                ("tests/e.txt", Kind::Test),
                ("tests/f.rs", Kind::Test),
                ("data/a.bin", Kind::Data),
                ("d.txt", Kind::Test),
            ]
        );
        let outside = temp_project("outside", &["data/g.txt"]).join("data/g.txt");
        let found = find(&dir, &[outside], &test_files, &data_files).unwrap();
        assert_eq!(found[0].1, Kind::Test);
    }
}
