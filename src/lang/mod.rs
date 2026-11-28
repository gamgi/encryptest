pub mod rust;

use std::ops::Range;

const MARKER: &str = "encrv";

#[derive(Debug)]
pub struct Test {
    pub name: String,
    /// The indentation of the line of the function.
    pub indent: String,
    /// The byte range of the body, without the delimiters.
    pub body: Range<usize>,
    /// `Some` if the test must panic, with the expected message as a string literal if there is one.
    pub should_panic: Option<Option<String>>,
}

/// Gives the envelope in a comment, without indentation, if the comment starts with a marker.
pub fn envelope(comment: &str) -> Option<String> {
    let lines: Vec<&str> = comment.trim().lines().map(str::trim).collect();
    lines.first()?.starts_with(MARKER).then(|| lines.join("\n"))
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
            envelope(" encrv0.1e3\n  QUJD\n  ").as_deref(),
            Some("encrv0.1e3\nQUJD")
        );
        assert_eq!(envelope(" not encrypted "), None);
        assert_eq!(envelope(""), None);
    }

    #[test]
    fn indentation_of_line() {
        let source = "mod a {\n\t  fn b() {}\n}";
        assert_eq!(indentation(source, source.find("fn").unwrap()), "\t  ");
        assert_eq!(indentation(source, 0), "");
    }
}
