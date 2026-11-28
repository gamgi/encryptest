use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};

/// Gives the files, and the `*.rs` and `*.py` files in each directory, recursively.
pub fn find(paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for path in paths {
        collect(path, &mut files)?;
    }
    Ok(files)
}

fn collect(path: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    if !path.is_dir() {
        files.push(path.to_path_buf());
        return Ok(());
    }
    let mut entries: Vec<PathBuf> = fs::read_dir(path)
        .with_context(|| format!("cannot read {}", path.display()))?
        .map(|entry| Ok(entry?.path()))
        .collect::<Result<_>>()?;
    entries.sort();
    for entry in entries {
        let name = entry.file_name().unwrap_or_default().to_string_lossy();
        if entry.is_dir() {
            if !name.starts_with('.') && name != "target" {
                collect(&entry, files)?;
            }
        } else if entry
            .extension()
            .is_some_and(|ext| ext == "rs" || ext == "py")
        {
            files.push(entry);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_hidden_and_target_directories() {
        let dir = crate::paths::temp("files");
        fs::remove_dir_all(&dir).ok();
        for file in ["a/b.rs", "a/c.txt", ".git/d.rs", "target/e.rs", "f.py"] {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        let given = [dir.clone(), dir.join("a/c.txt")];
        assert_eq!(
            find(&given).unwrap(),
            [dir.join("a/b.rs"), dir.join("f.py"), dir.join("a/c.txt")]
        );
    }
}
