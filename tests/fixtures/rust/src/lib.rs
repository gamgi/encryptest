/// Adds two numbers.
pub fn add(a: i32, b: i32) -> i32 {
    a + b
}

pub fn closing_brace() -> &'static str {
    "}"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds() {
        assert_eq!(add(2, 2), 4);
    }

    fn helper() -> i32 {
        add(1, 1)
    }

    /// Uses a helper.
    #[test]
    fn uses_helper() {
        assert_eq!(helper(), 2);
    }

    #[should_panic]
    #[test]
    fn panics() {
        panic!("expected");
    }

    #[test]
    #[ignore]
    fn ignored() {
        assert_eq!(add(0, 0), 1);
    }

    #[test]
    fn nested_braces() {
        let values = [1, 2, 3];
        for value in values {
            if value > 0 {
                assert_eq!(closing_brace(), "}");
            }
        }
    }

    #[test]
    fn one_line() { assert!(true); }

    #[test]
    fn empty() {}
}
