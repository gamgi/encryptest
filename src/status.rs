use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};

use crate::{
    config::{self, DataFiles, Files},
    files, keys,
    lang::Language,
    paths,
};

/// Gives one line for each plain test and a summary, and the number of plain tests.
pub fn report(files: &[(PathBuf, String)]) -> Result<(String, usize)> {
    let mut text = String::new();
    let mut plain = 0;
    let mut total = 0;
    for (path, source) in files {
        let language = Language::of(path)?;
        let mut tests = language
            .find_tests(source)
            .with_context(|| path.display().to_string())?;
        tests.retain(|test| !test.excluded);
        total += tests.len();
        for test in tests {
            if !language.is_encrypted(&test, &source[test.body.clone()]) {
                text += &format!("{}: {}\n", path.display(), test.name);
                plain += 1;
            }
        }
    }
    text += &format!("{plain} of {total} tests are not encrypted\n");
    Ok((text, plain))
}

pub fn status(check: bool) -> Result<()> {
    let config = config::load(Path::new(paths::CONFIG_FILE))?;
    let default = Files::default();
    let settings = config.test_files.as_ref().unwrap_or(&default);
    let all = [PathBuf::from(".")];
    let files = files::find(Path::new("."), &all, settings, &DataFiles::default())?
        .into_iter()
        .map(|(path, _)| {
            let source = fs::read_to_string(&path)
                .with_context(|| format!("cannot read {}", path.display()))?;
            let path = path
                .strip_prefix(".")
                .map(Path::to_path_buf)
                .unwrap_or(path);
            Ok((path, source))
        })
        .collect::<Result<Vec<_>>>()?;
    let (text, plain) = report(&files)?;
    print!("{text}");
    let problems = keys::check(Path::new("."), &config);
    for problem in &problems {
        println!("keyring: {problem}");
    }
    if check && plain > 0 {
        bail!("not all tests are encrypted");
    }
    if check && !problems.is_empty() {
        bail!("the keyring is not correct: run encr keys sync");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use indoc::indoc;

    #[test]
    fn reports_plain_tests() {
        let files = [
            (
                PathBuf::from("tests/encrypted.rs"),
                include_str!("../tests/fixtures/rust/encrypted.rs").to_string(),
            ),
            (
                PathBuf::from("src/lib.rs"),
                "#[test]\nfn plain() { assert!(true); }\nfn helper() {}\n".to_string(),
            ),
        ];
        let (text, plain) = report(&files).unwrap();
        assert_eq!(plain, 6);
        assert_eq!(
            text,
            indoc! {"
                tests/encrypted.rs: comment_without_marker
                tests/encrypted.rs: marker_and_code
                tests/encrypted.rs: two_comments
                tests/encrypted.rs: panic_without_should_panic
                tests/encrypted.rs: ok_without_return_type
                src/lib.rs: plain
                6 of 10 tests are not encrypted
            "}
        );
    }

    #[test]
    fn does_not_report_excluded_tests() {
        let files = [
            (
                PathBuf::from("src/lib.rs"),
                "// encr-exclude\n#[test]\nfn plain() {}\n".to_string(),
            ),
            (
                PathBuf::from("test_a.py"),
                "# encr-exclude\ndef test_plain():\n    pass\n".to_string(),
            ),
        ];
        assert_eq!(
            report(&files).unwrap(),
            ("0 of 0 tests are not encrypted\n".to_string(), 0)
        );
    }

    #[test]
    fn reports_no_plain_tests() {
        assert_eq!(
            report(&[]).unwrap(),
            ("0 of 0 tests are not encrypted\n".to_string(), 0)
        );
    }

    #[test]
    fn syntax_error_names_the_file() {
        let files = [(PathBuf::from("bad.rs"), "#[test]\nfn a() {".to_string())];
        assert_eq!(report(&files).unwrap_err().to_string(), "bad.rs");
    }
}
