use anyhow::{Result, bail};
use tree_sitter::{Node, Parser};

use super::{Test, envelope, indentation};

pub fn find_tests(source: &str) -> Result<Vec<Test>> {
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_rust::LANGUAGE.into())?;
    let tree = parser.parse(source, None).expect("parser has a language");
    // A recovered tree can have a block without its braces, so the body range would be wrong.
    if tree.root_node().has_error() {
        bail!("syntax error");
    }
    let mut tests = Vec::new();
    collect_tests(tree.root_node(), source, &mut tests);
    Ok(tests)
}

pub fn is_encrypted(body: &str) -> bool {
    extract_envelope(body).is_some()
}

/// Gives the body that replaces the plain body, with the envelope in a block comment.
pub fn render_body(envelope: &str, indent: &str) -> String {
    let inner = format!("{indent}    ");
    let mut body = format!("\n{inner}/* ");
    for line in envelope.lines() {
        body += &format!("{line}\n{inner}");
    }
    body + "*/\n" + indent
}

pub fn extract_envelope(body: &str) -> Option<String> {
    let comment = body.trim().strip_prefix("/*")?.strip_suffix("*/")?;
    if comment.contains("/*") || comment.contains("*/") {
        return None;
    }
    envelope(comment)
}

fn collect_tests(node: Node, source: &str, tests: &mut Vec<Test>) {
    if node.kind() == "function_item" && has_test_attribute(node, source) {
        let name = node
            .child_by_field_name("name")
            .expect("function has a name");
        let body = node
            .child_by_field_name("body")
            .expect("function has a body");
        tests.push(Test {
            name: source[name.byte_range()].to_string(),
            indent: indentation(source, node.start_byte()).to_string(),
            body: body.start_byte() + 1..body.end_byte() - 1,
        });
        return;
    }
    for child in node.named_children(&mut node.walk()) {
        collect_tests(child, source, tests);
    }
}

fn has_test_attribute(function: Node, source: &str) -> bool {
    let mut sibling = function.prev_named_sibling();
    while let Some(node) = sibling {
        match node.kind() {
            "attribute_item" => {
                if node
                    .named_child(0)
                    .is_some_and(|a| &source[a.byte_range()] == "test")
                {
                    return true;
                }
            }
            "line_comment" | "block_comment" => {}
            _ => return false,
        }
        sibling = node.prev_named_sibling();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use indoc::indoc;

    fn describe(source: &str) -> String {
        let mut text = String::new();
        for test in find_tests(source).unwrap() {
            let body = &source[test.body];
            let class = if is_encrypted(body) {
                "encrypted"
            } else {
                "plain"
            };
            text += &format!(
                "{} ({class}, indent {:?})\n{body}\n---\n",
                test.name, test.indent
            );
        }
        text
    }

    #[test]
    fn fixture_lib() {
        insta::assert_snapshot!(describe(include_str!(
            "../../tests/fixtures/rust/src/lib.rs"
        )));
    }

    #[test]
    fn fixture_integration() {
        insta::assert_snapshot!(describe(include_str!(
            "../../tests/fixtures/rust/tests/integration.rs"
        )));
    }

    #[test]
    fn fixture_encrypted() {
        insta::assert_snapshot!(describe(include_str!(
            "../../tests/fixtures/rust/encrypted.rs"
        )));
    }

    #[test]
    fn syntax_error() {
        assert!(find_tests("#[test]\nfn a() {").is_err());
    }

    #[test]
    fn render_body_in_function() {
        let body = render_body("encrv0.1e3 - see README.md\nQUJD", "");
        assert_eq!(
            format!("fn a() {{{body}}}\n"),
            indoc! {"
                fn a() {
                    /* encrv0.1e3 - see README.md
                    QUJD
                    */
                }
            "}
        );
    }

    #[test]
    fn render_then_extract() {
        let envelope = "encrv0.1e3\nQUJD\nREVG";
        for indent in ["", "    ", "\t"] {
            let body = render_body(envelope, indent);
            assert_eq!(extract_envelope(&body).as_deref(), Some(envelope));
        }
    }

    #[test]
    fn extract_then_render_fixture() {
        let source = include_str!("../../tests/fixtures/rust/encrypted.rs");
        for test in find_tests(source).unwrap() {
            let body = &source[test.body];
            if let Some(envelope) = extract_envelope(body) {
                assert_eq!(render_body(&envelope, &test.indent), body);
            }
        }
    }

    #[test]
    fn extract_from_plain_body() {
        assert_eq!(extract_envelope(" assert!(true); "), None);
        assert_eq!(extract_envelope(""), None);
    }
}
