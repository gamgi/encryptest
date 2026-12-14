use anyhow::{Result, bail};
use tree_sitter::{Node, Parser};

use super::{Test, envelope, indentation, is_excluded};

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
    if let Ok(Some(line)) = &test.last_line {
        body += &format!("{inner}{line}\n");
    }
    body + &test.indent
}

pub fn extract_envelope(test: &Test, body: &str) -> Option<String> {
    let last_line = test.last_line.as_ref().ok()?.as_deref().unwrap_or_default();
    let (comment, after) = body.trim().strip_prefix("/*")?.split_once("*/")?;
    if comment.contains("/*") || after.trim() != last_line {
        return None;
    }
    envelope(comment)
}

const TEST_ATTRIBUTES: &[&str] = &[
    "test",
    "tokio::test",
    "rstest",
    "test_case",
    "async_std::test",
];

fn collect_tests(node: Node, source: &str, tests: &mut Vec<Test>) {
    if node.kind() == "function_item" {
        let attributes = attributes(node);
        if attributes
            .iter()
            .any(|a| TEST_ATTRIBUTES.contains(&path(*a, source)))
        {
            let name = node
                .child_by_field_name("name")
                .expect("function has a name");
            let body = node
                .child_by_field_name("body")
                .expect("function has a body");
            let first_attribute = attributes.last().and_then(Node::parent);
            let start = first_attribute.unwrap_or(node).start_byte();
            tests.push(Test {
                name: source[name.byte_range()].to_string(),
                indent: indentation(source, node.start_byte()).to_string(),
                body: body.start_byte() + 1..body.end_byte() - 1,
                last_line: last_line(node, &attributes, source),
                excluded: is_excluded(source, start, "// encr-exclude"),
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

fn path<'a>(attribute: Node, source: &'a str) -> &'a str {
    attribute
        .named_child(0)
        .map_or("", |path| &source[path.byte_range()])
}

// Without decryption, a `#[should_panic]` test passes only if the body panics,
// and a test that returns a value must return it.
fn last_line(function: Node, attributes: &[Node], source: &str) -> Result<Option<String>, String> {
    if let Some(line) = attributes.iter().find_map(|a| panic_line(*a, source)) {
        return Ok(Some(line));
    }
    let Some(return_type) = function.child_by_field_name("return_type") else {
        return Ok(None);
    };
    let text = &source[return_type.byte_range()];
    let type_path = text.split('<').next().unwrap().trim();
    if type_path == "()" {
        Ok(None)
    } else if type_path == "Result" || type_path.ends_with("::Result") {
        Ok(Some("Ok(())".to_string()))
    } else {
        Err(format!("the return type {text} is not supported"))
    }
}

/// Gives the panic line for `#[should_panic]`, with the string literal of `expected` if there is one.
fn panic_line(attribute: Node, source: &str) -> Option<String> {
    if path(attribute, source) != "should_panic" {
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
    Some(match expected {
        Some(literal) => format!(
            "panic!(\"test encrypted: {{}}\", {});",
            &source[literal.byte_range()]
        ),
        None => "panic!(\"test encrypted\");".to_string(),
    })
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
                "{} ({class}, indent {:?}, last_line {:?})\n{body}\n---\n",
                test.name, test.indent, test.last_line
            );
        }
        text
    }

    fn test(indent: &str, last_line: Option<&str>) -> Test {
        Test {
            name: "a".into(),
            indent: indent.into(),
            body: 0..0,
            last_line: Ok(last_line.map(Into::into)),
            excluded: false,
        }
    }

    fn last_lines(source: &str) -> Vec<Result<Option<String>, String>> {
        find_tests(source)
            .unwrap()
            .into_iter()
            .map(|test| test.last_line)
            .collect()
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
    fn render_body_with_last_line() {
        let body = render_body(&test("", Some("Ok(())")), "encryptest 1e3\nQUJD");
        assert_eq!(
            body,
            "\n    /* encryptest 1e3\n    QUJD\n    */\n    Ok(())\n"
        );
    }

    #[test]
    fn render_then_extract() {
        let envelope = "encryptest 1e3\nQUJD\nREVG";
        let panic_with_comment_end = r#"panic!("test encrypted: {}", "*/");"#;
        for indent in ["", "    ", "\t"] {
            for last_line in [None, Some("Ok(())"), Some(panic_with_comment_end)] {
                let test = test(indent, last_line);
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
        let panic = |line: &str| Ok(Some(line.to_string()));
        assert_eq!(
            last_lines(source),
            [
                panic(r#"panic!("test encrypted");"#),
                panic(r#"panic!("test encrypted: {}", "x");"#),
                panic(r##"panic!("test encrypted: {}", r#"y"#);"##),
                panic(r#"panic!("test encrypted");"#),
            ]
        );
    }

    #[test]
    fn last_line_must_match() {
        let body = render_body(
            &test("", Some("panic!(\"test encrypted\");")),
            "encryptest 1e3",
        );
        assert_eq!(extract_envelope(&test("", None), &body), None);
        assert_eq!(extract_envelope(&test("", Some("Ok(())")), &body), None);
    }

    #[test]
    fn test_attributes() {
        let source = indoc! {r#"
            #[test] fn a() {}
            #[tokio::test(flavor = "multi_thread")] async fn b() {}
            #[rstest] #[case(1)] #[case(2)] fn c(#[case] x: i32) {}
            #[test_case(1, 2 ; "small")] #[test_case(3, 4)] fn d(x: i32, y: i32) {}
            #[async_std::test] async fn e() {}
            #[tokio::test] async fn f() { g().await; }
            #[my::test] fn not_test() {}
            #[tokio::main] async fn not_main() {}
            fn not_plain() {}
        "#};
        let names: Vec<_> = find_tests(source)
            .unwrap()
            .into_iter()
            .map(|test| test.name)
            .collect();
        assert_eq!(names, ["a", "b", "c", "d", "e", "f"]);
    }

    #[test]
    fn excluded_tests() {
        let source = indoc! {"
            // encr-exclude
            #[test]
            fn a() {}

            #[test]
            fn b() {}

            mod tests {
                // encr-exclude
                #[tokio::test]
                // Comment.
                #[should_panic]
                async fn c() {}

                #[test]
                // encr-exclude
                fn d() {}

                /// encr-exclude
                #[test]
                fn e() {}
            }
        "};
        let excluded: Vec<_> = find_tests(source)
            .unwrap()
            .into_iter()
            .map(|test| (test.name, test.excluded))
            .collect();
        assert_eq!(
            excluded,
            [
                ("a".into(), true),
                ("b".into(), false),
                ("c".into(), true),
                ("d".into(), false),
                ("e".into(), false),
            ]
        );
    }

    #[test]
    fn return_types() {
        let source = indoc! {"
            #[test] fn a() -> Result<(), String> { Ok(()) }
            #[test] fn b() -> anyhow::Result<()> { Ok(()) }
            #[test] fn c() -> io::Result<()> { Ok(()) }
            #[test] fn d() -> Result<(), Box<dyn Error>> { Ok(()) }
            #[test] fn e() -> () {}
            #[test_case(2 => 4)] fn double(x: i32) -> i32 { x * 2 }
        "};
        let ok = Ok(Some("Ok(())".to_string()));
        assert_eq!(
            last_lines(source),
            [
                ok.clone(),
                ok.clone(),
                ok.clone(),
                ok,
                Ok(None),
                Err("the return type i32 is not supported".to_string()),
            ]
        );
    }
}
