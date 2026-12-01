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

pub fn is_encrypted(test: &Test, body: &str) -> bool {
    extract_envelope(test, body).is_some()
}

/// Gives the body that replaces the plain body, with the envelope in a block comment.
pub fn render_body(test: &Test, envelope: &str) -> String {
    let inner = format!("{}    ", test.indent);
    let mut body = format!("\n{inner}/* ");
    for line in envelope.lines() {
        body += &format!("{line}\n{inner}");
    }
    body += "*/\n";
    if let Some(line) = panic_line(test) {
        body += &format!("{inner}{line}\n");
    }
    body + &test.indent
}

pub fn extract_envelope(test: &Test, body: &str) -> Option<String> {
    let (comment, after) = body.trim().strip_prefix("/*")?.split_once("*/")?;
    if comment.contains("/*") || after.trim() != panic_line(test).unwrap_or_default() {
        return None;
    }
    envelope(comment)
}

// Without decryption, a `#[should_panic]` test passes only if the body panics.
fn panic_line(test: &Test) -> Option<String> {
    test.should_panic.as_ref().map(|expected| match expected {
        Some(literal) => format!("panic!(\"test encrypted: {{}}\", {literal});"),
        None => "panic!(\"test encrypted\");".to_string(),
    })
}

fn collect_tests(node: Node, source: &str, tests: &mut Vec<Test>) {
    if node.kind() == "function_item" {
        let attributes = attributes(node);
        if attributes.iter().any(|a| &source[a.byte_range()] == "test") {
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
                should_panic: attributes.iter().find_map(|a| should_panic(*a, source)),
            });
            return;
        }
    }
    for child in node.named_children(&mut node.walk()) {
        collect_tests(child, source, tests);
    }
}

/// Gives the attributes before the function, without `#[` and `]`.
fn attributes(function: Node) -> Vec<Node> {
    let mut attributes = Vec::new();
    let mut sibling = function.prev_named_sibling();
    while let Some(node) = sibling {
        match node.kind() {
            "attribute_item" => attributes.extend(node.named_child(0)),
            "line_comment" | "block_comment" => {}
            _ => break,
        }
        sibling = node.prev_named_sibling();
    }
    attributes
}

/// Gives `Some` for `#[should_panic]`, with the string literal of `expected` if there is one.
fn should_panic(attribute: Node, source: &str) -> Option<Option<String>> {
    let path = attribute.named_child(0)?;
    if &source[path.byte_range()] != "should_panic" {
        return None;
    }
    let is_string = |node: &Node| matches!(node.kind(), "string_literal" | "raw_string_literal");
    let value = attribute.child_by_field_name("value").filter(is_string);
    let expected = value.or_else(|| {
        let arguments = attribute.child_by_field_name("arguments")?;
        let tokens: Vec<Node> = arguments.named_children(&mut arguments.walk()).collect();
        tokens
            .windows(2)
            .find(|pair| &source[pair[0].byte_range()] == "expected" && is_string(&pair[1]))
            .map(|pair| pair[1])
    });
    Some(expected.map(|literal| source[literal.byte_range()].to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use indoc::indoc;

    fn describe(source: &str) -> String {
        let mut text = String::new();
        for test in find_tests(source).unwrap() {
            let body = &source[test.body.clone()];
            let class = if is_encrypted(&test, body) {
                "encrypted"
            } else {
                "plain"
            };
            text += &format!(
                "{} ({class}, indent {:?}, should_panic {:?})\n{body}\n---\n",
                test.name, test.indent, test.should_panic
            );
        }
        text
    }

    fn test(indent: &str, should_panic: Option<Option<&str>>) -> Test {
        Test {
            name: "a".into(),
            indent: indent.into(),
            body: 0..0,
            should_panic: should_panic.map(|expected| expected.map(Into::into)),
        }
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
        let body = render_body(&test("", None), "encryptest 1e3 - see README.md\nQUJD");
        assert_eq!(
            format!("fn a() {{{body}}}\n"),
            indoc! {"
                fn a() {
                    /* encryptest 1e3 - see README.md
                    QUJD
                    */
                }
            "}
        );
    }

    #[test]
    fn render_body_with_should_panic() {
        let body = render_body(&test("", Some(None)), "encryptest 1e3\nQUJD");
        assert_eq!(
            body,
            "\n    /* encryptest 1e3\n    QUJD\n    */\n    panic!(\"test encrypted\");\n"
        );
        let body = render_body(&test("", Some(Some(r#""a \"{}\"""#))), "encryptest 1e3");
        assert!(body.ends_with("\n    panic!(\"test encrypted: {}\", \"a \\\"{}\\\"\");\n"));
    }

    #[test]
    fn render_then_extract() {
        let envelope = "encryptest 1e3\nQUJD\nREVG";
        for indent in ["", "    ", "\t"] {
            for should_panic in [None, Some(None), Some(Some(r#""*/""#))] {
                let test = test(indent, should_panic);
                let body = render_body(&test, envelope);
                assert_eq!(extract_envelope(&test, &body).as_deref(), Some(envelope));
            }
        }
    }

    #[test]
    fn extract_then_render_fixture() {
        let source = include_str!("../../tests/fixtures/rust/encrypted.rs");
        for test in find_tests(source).unwrap() {
            let body = &source[test.body.clone()];
            if let Some(envelope) = extract_envelope(&test, body) {
                assert_eq!(render_body(&test, &envelope), body);
            }
        }
    }

    #[test]
    fn extract_from_plain_body() {
        assert_eq!(extract_envelope(&test("", None), " assert!(true); "), None);
        assert_eq!(extract_envelope(&test("", None), ""), None);
    }

    #[test]
    fn should_panic_forms() {
        let source = indoc! {r##"
            #[test] #[should_panic] fn a() {}
            #[test] #[should_panic = "x"] fn b() {}
            #[test] #[should_panic(expected = r#"y"#)] fn c() {}
            #[test] #[should_panic(expected = X)] fn d() {}
        "##};
        let should_panic: Vec<_> = find_tests(source)
            .unwrap()
            .into_iter()
            .map(|test| test.should_panic)
            .collect();
        assert_eq!(
            should_panic,
            [
                Some(None),
                Some(Some("\"x\"".into())),
                Some(Some("r#\"y\"#".into())),
                Some(None)
            ]
        );
    }

    #[test]
    fn panic_line_must_match_should_panic() {
        let body = render_body(&test("", Some(None)), "encryptest 1e3");
        assert_eq!(extract_envelope(&test("", None), &body), None);
        assert_eq!(
            extract_envelope(&test("", Some(Some("\"x\""))), &body),
            None
        );
    }
}
