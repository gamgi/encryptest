use std::{fs, io};

use anyhow::{Context, Result, bail};

use super::command::KeySource;

/// Gives the `--key` keys, then the `--key-file` keys, then the `--github` keys, without duplicates.
pub fn public_keys(source: &KeySource) -> Result<Vec<String>> {
    let mut all = source.key.clone();
    if let Some(path) = &source.key_file {
        let text = if path.as_os_str() == "-" {
            io::read_to_string(io::stdin()).context("cannot read the keys from stdin")?
        } else {
            fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?
        };
        all.extend(parse_key_file(&text));
    }
    if let Some(handle) = &source.github {
        let text = github_keys(handle)
            .with_context(|| format!("cannot get the keys of GitHub user {handle}"))?;
        all.extend(parse_github_keys(&text));
    }
    let keys = unique(all);
    if keys.is_empty() {
        bail!("no supported public keys found (age1..., ssh-ed25519 or ssh-rsa)");
    }
    Ok(keys)
}

fn unique(keys: Vec<String>) -> Vec<String> {
    let mut unique = Vec::new();
    for key in keys {
        if !unique.contains(&key) {
            unique.push(key);
        }
    }
    unique
}

fn github_keys(handle: &str) -> Result<String> {
    let response = ureq::get(format!("https://github.com/{handle}.keys")).call()?;
    if response.status() != 200 {
        bail!("status {}", response.status());
    }
    Ok(response.into_body().read_to_string()?)
}

fn parse_key_file(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(String::from)
        .collect()
}

fn parse_github_keys(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| line.starts_with("ssh-ed25519 ") || line.starts_with("ssh-rsa "))
        .map(String::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALICE: &str = "age10zvlwpuft3s9ak5ftzkymsspcgl3pzusmn8xhal4s7sfq60gtcvq2ls8e8";
    const BOB: &str = "age1bob";

    #[test]
    fn key_file_skips_comments_empty_lines_and_duplicates() {
        let text = format!("# alice\n\n  {ALICE}  \n   \n{BOB}\n#{BOB}\n{ALICE}\n");
        assert_eq!(unique(parse_key_file(&text)), [ALICE, BOB]);
    }

    #[test]
    fn github_keeps_only_ed25519_and_rsa() {
        let text = "ssh-ed25519 AAAAC3\necdsa-sha2-nistp256 AAAAE2\nssh-rsa AAAAB3\n";
        assert_eq!(
            parse_github_keys(text),
            ["ssh-ed25519 AAAAC3", "ssh-rsa AAAAB3"]
        );
    }

    #[test]
    fn no_keys_is_an_error() {
        let source = KeySource {
            github: None,
            key: vec![],
            key_file: None,
        };
        let error = public_keys(&source).unwrap_err();
        assert_eq!(
            error.to_string(),
            "no supported public keys found (age1..., ssh-ed25519 or ssh-rsa)"
        );
    }
}
