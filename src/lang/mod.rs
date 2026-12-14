pub mod python;
pub mod rust;

use std::{ops::Range, path::Path};

use anyhow::{Result, bail};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Language {
    Rust,
    Python,
}

impl Language {
    /// Gives the language from the file extension.
    pub fn of(path: &Path) -> Result<Language> {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("rs") => Ok(Language::Rust),
            Some("py" | "pyw" | "pyi") => Ok(Language::Python),
            _ => bail!(
                "{} is not a Rust or Python file: remove it from the paths or from test-files.include, or add it to data-files.include",
                path.display()
            ),
        }
    }

    pub fn find_tests(self, source: &str) -> Result<Vec<Test>> {
        match self {
            Language::Rust => rust::find_tests(source),
            Language::Python => python::find_tests(source),
        }
    }

    pub fn is_encrypted(self, test: &Test, body: &str) -> bool {
        match self {
            Language::Rust => rust::is_encrypted(test, body),
            Language::Python => python::is_encrypted(test, body),
        }
    }

    pub fn render_body(self, test: &Test, envelope: &str) -> String {
        match self {
            Language::Rust => rust::render_body(test, envelope),
            Language::Python => python::render_body(test, envelope),
        }
    }

    pub fn extract_envelope(self, test: &Test, body: &str) -> Option<String> {
        match self {
            Language::Rust => rust::extract_envelope(test, body),
            Language::Python => python::extract_envelope(test, body),
        }
    }
}

#[derive(Debug)]
pub struct Test {
    pub name: String,
    /// The indentation of the line of the function.
    pub indent: String,
    /// The byte range of the body, without the delimiters.
    pub body: Range<usize>,
    /// The line after the encrypted block, or the reason that the test cannot be encrypted.
    pub last_line: Result<Option<String>, String>,
    /// The line before the test and its attributes or decorators is the comment `encr-exclude`.
    pub excluded: bool,
}

/// Gives the envelope in a comment, without indentation, if the comment starts with a marker.
pub fn envelope(comment: &str) -> Option<String> {
    let lines: Vec<&str> = comment.trim().lines().map(str::trim).collect();
    crate::envelope::is_marker(lines.first()?).then(|| lines.join("\n"))
}

/// Tells if the line before the line of the offset, without indentation, is the comment.
pub fn is_excluded(source: &str, offset: usize, comment: &str) -> bool {
    let line_start = source[..offset].rfind('\n').map_or(0, |i| i + 1);
    source[..line_start]
        .lines()
        .next_back()
        .is_some_and(|line| line.trim() == comment)
}

pub fn indentation(source: &str, offset: usize) -> &str {
    let line_start = source[..offset].rfind('\n').map_or(0, |i| i + 1);
    let line = &source[line_start..];
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_needs_marker() {
        assert_eq!(
            envelope(" encryptest 1e3\n  QUJD\n  ").as_deref(),
            Some("encryptest 1e3\nQUJD")
        );
        assert_eq!(envelope(" not encrypted "), None);
        assert_eq!(envelope("encryptest is a tool"), None);
        assert_eq!(envelope(""), None);
    }

    #[test]
    fn language_of_extension() {
        assert_eq!(Language::of(Path::new("a/b.rs")).unwrap(), Language::Rust);
        assert_eq!(Language::of(Path::new("b.py")).unwrap(), Language::Python);
        assert_eq!(Language::of(Path::new("b.pyw")).unwrap(), Language::Python);
        let error = Language::of(Path::new("c.txt")).unwrap_err().to_string();
        assert!(error.contains("test-files.include"));
    }

    #[test]
    fn indentation_of_line() {
        let source = "mod a {\n\t  fn b() {}\n}";
        assert_eq!(indentation(source, source.find("fn").unwrap()), "\t  ");
        assert_eq!(indentation(source, 0), "");
    }
}
