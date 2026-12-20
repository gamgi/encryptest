use anyhow::{Result, bail};
use tree_sitter::{Node, Parser};

use super::{Test, envelope, indentation, is_excluded};

pub fn find_tests(source: &str) -> Result<Vec<Test>> {
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_python::LANGUAGE.into())?;
    let tree = parser.parse(source, None).expect("parser has a language");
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

/// Gives the body that replaces the plain body, with the envelope in a string.
pub fn render_body(test: &Test, envelope: &str) -> String {
    let inner = format!("{}    ", test.indent);
    let mut body = format!("\n{inner}\"\"\"");
    for line in envelope.lines() {
        body += &format!("{line}\n{inner}");
    }
    body + "\"\"\""
}

pub fn extract_envelope(_test: &Test, body: &str) -> Option<String> {
    let (string, after) = body.trim().strip_prefix("\"\"\"")?.split_once("\"\"\"")?;
    // Version 0.3.0 and earlier versions added `pass`.
    if !matches!(after.trim(), "" | "pass") {
        return None;
    }
    envelope(string)
}

/// Finds the tests that pytest collects by default: `test*` functions in the module and in `Test*` classes.
fn collect_tests(container: Node, source: &str, tests: &mut Vec<Test>) {
    for node in container.named_children(&mut container.walk()) {
        let definition = match node.kind() {
            "decorated_definition" => node
                .child_by_field_name("definition")
                .expect("decorated definition has a definition"),
            _ => node,
        };
        let Some(name) = definition.child_by_field_name("name") else {
            continue;
        };
        let name = &source[name.byte_range()];
        let body = || {
            definition
                .child_by_field_name("body")
                .expect("definition has a body")
        };
        match definition.kind() {
            "function_definition" if name.starts_with("test") => {
                let colon = definition
                    .children(&mut definition.walk())
                    .find(|child| child.kind() == ":")
                    .expect("function has a colon");
                tests.push(Test {
                    name: name.to_string(),
                    indent: indentation(source, definition.start_byte()).to_string(),
                    body: colon.end_byte()..body().end_byte(),
                    last_line: Ok(None),
                    excluded: is_excluded(source, node.start_byte(), "# encr-exclude"),
                });
            }
            "class_definition" if name.starts_with("Test") => collect_tests(body(), source, tests),
            _ => {}
        }
    }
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
                "{} ({class}, indent {:?})\n{body}\n---\n",
                test.name, test.indent
            );
        }
        text
    }

    fn test(indent: &str) -> Test {
        Test {
            name: "test_a".into(),
            indent: indent.into(),
            body: 0..0,
            last_line: Ok(None),
            excluded: false,
        }
    }

    #[test]
    fn fixture_test_calc() {
        insta::assert_snapshot!(describe(include_str!(
            "../../tests/fixtures/python/tests/test_calc.py"
        )));
    }

    #[test]
    fn fixture_encrypted() {
        insta::assert_snapshot!(describe(include_str!(
            "../../tests/fixtures/python/encrypted.py"
        )));
    }

    #[test]
    fn syntax_error() {
        assert!(find_tests("def test_a(:\n    pass\n").is_err());
    }

    #[test]
    fn pytest_names() {
        let source = indoc! {"
            async def test_async(): pass
            def helper(): pass
            class TestA:
                def test_method(self): pass
                def helper(self): pass
                class TestNested:
                    def test_nested(self): pass
            class Other:
                def test_other(self): pass
            def outer():
                def test_inner(): pass
        "};
        let names: Vec<_> = find_tests(source)
            .unwrap()
            .into_iter()
            .map(|test| test.name)
            .collect();
        assert_eq!(names, ["test_async", "test_method", "test_nested"]);
    }

    #[test]
    fn excluded_tests() {
        let source = indoc! {"
            # encr-exclude
            def test_a():
                pass
            # encr-exclude
            @mark
            @other
            def test_b():
                pass

            def test_c():
                pass

            class TestA:
                # encr-exclude
                def test_d(self):
                    pass

                @mark
                # encr-exclude
                def test_e(self):
                    pass
        "};
        let excluded: Vec<_> = find_tests(source)
            .unwrap()
            .into_iter()
            .map(|test| (test.name, test.excluded))
            .collect();
        assert_eq!(
            excluded,
            [
                ("test_a".into(), true),
                ("test_b".into(), true),
                ("test_c".into(), false),
                ("test_d".into(), true),
                ("test_e".into(), false),
            ]
        );
    }

    #[test]
    fn render_body_in_function() {
        let body = render_body(&test(""), "encryptest 1e3 - encrypted test\nQUJD");
        assert_eq!(
            format!("def test_a():{body}\n"),
            indoc! {r#"
                def test_a():
                    """encryptest 1e3 - encrypted test
                    QUJD
                    """
            "#}
        );
    }

    #[test]
    fn render_then_extract() {
        let envelope = "encryptest 1e3\nQUJD\nREVG";
        for indent in ["", "    ", "\t"] {
            let test = test(indent);
            let body = render_body(&test, envelope);
            assert_eq!(extract_envelope(&test, &body).as_deref(), Some(envelope));
            let with_pass = format!("{body}\n{indent}    pass");
            assert_eq!(
                extract_envelope(&test, &with_pass).as_deref(),
                Some(envelope)
            );
        }
    }

    #[test]
    fn extract_then_render_fixture() {
        let source = include_str!("../../tests/fixtures/python/encrypted.py");
        for test in find_tests(source).unwrap() {
            let body = &source[test.body.clone()];
            if let Some(envelope) = extract_envelope(&test, body) {
                let without_pass = body.trim_end_matches("pass").trim_end();
                assert_eq!(render_body(&test, &envelope), without_pass);
            }
        }
    }

    #[test]
    fn extract_from_plain_body() {
        assert_eq!(extract_envelope(&test(""), " assert True"), None);
        assert_eq!(extract_envelope(&test(""), ""), None);
    }
}
