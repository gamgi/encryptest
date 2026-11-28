use std::path::Path;

#[test]
fn cli() {
    trycmd::TestCases::new()
        .case("tests/cli/*.toml")
        .skip("tests/cli/decrypt_*.toml");
}

#[test]
fn cli_decrypt() {
    for (case, key) in [
        ("tests/cli/decrypt_age.toml", "alice.key"),
        ("tests/cli/decrypt_ssh.toml", "carol.key"),
        ("tests/cli/decrypt_not_maintainer.toml", "bob.key"),
    ] {
        let key = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/keys")
            .join(key);
        trycmd::TestCases::new()
            .case(case)
            .env("ENCRYPTEST_IDENTITY", key.to_str().unwrap());
    }
}
