#[test]
fn cli() {
    trycmd::TestCases::new().case("tests/cli/*.toml");
}
