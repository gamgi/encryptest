use age::x25519;
use anyhow::{Context, Result, anyhow};
use base64::{Engine, engine::general_purpose::STANDARD};

const MARKER_PREFIX: &str = "encrv0.1e";
const PAYLOAD_LINE_LENGTH: usize = 64;

/// Encrypts the body to the project key, and gives the marker line and the payload lines.
pub fn encrypt(
    body: &str,
    recipient: &x25519::Recipient,
    epoch: u32,
    note: Option<&str>,
) -> Result<Vec<String>> {
    let marker = match note {
        Some(note) => format!("{MARKER_PREFIX}{epoch} - {note}"),
        None => format!("{MARKER_PREFIX}{epoch}"),
    };
    let payload = STANDARD.encode(age::encrypt(recipient, body.as_bytes())?);
    let payload_lines = payload
        .as_bytes()
        .chunks(PAYLOAD_LINE_LENGTH)
        .map(|chunk| String::from_utf8_lossy(chunk).into_owned());
    Ok(std::iter::once(marker).chain(payload_lines).collect())
}

/// Gives the epoch in the marker line of the envelope.
pub fn epoch(envelope: &str) -> Result<u32> {
    let line = envelope.lines().next().unwrap_or_default().trim();
    let marker = line.split_once(" - ").map_or(line, |(marker, _)| marker);
    marker
        .strip_prefix(MARKER_PREFIX)
        .and_then(|epoch| epoch.parse().ok())
        .ok_or_else(|| anyhow!("not a valid envelope marker: {line}"))
}

pub fn decrypt(envelope: &str, identity: &x25519::Identity) -> Result<String> {
    epoch(envelope)?;
    let payload: String = envelope.lines().skip(1).map(str::trim).collect();
    let ciphertext = STANDARD
        .decode(payload)
        .context("the envelope payload is not valid base64")?;
    let body = age::decrypt(identity, &ciphertext).context("cannot decrypt the envelope")?;
    Ok(String::from_utf8(body)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(body: &str) -> String {
        let identity = x25519::Identity::generate();
        let lines = encrypt(body, &identity.to_public(), 1, None).unwrap();
        let indented: Vec<String> = lines.iter().map(|line| format!("    {line}")).collect();
        decrypt(&indented.join("\n"), &identity).unwrap()
    }

    #[test]
    fn round_trip_gives_the_same_bytes() {
        let body = "\n    let x = 1;  \n\n\tassert_eq!(x, 1);\t\n\n";
        assert_eq!(round_trip(body), body);
        assert_eq!(round_trip(""), "");
    }

    #[test]
    fn payload_lines_are_wrapped() {
        let identity = x25519::Identity::generate();
        let lines = encrypt(
            &"x".repeat(500),
            &identity.to_public(),
            3,
            Some("see README.md"),
        )
        .unwrap();
        assert_eq!(lines[0], "encrv0.1e3 - see README.md");
        assert!(
            lines[1..]
                .iter()
                .all(|line| line.len() <= PAYLOAD_LINE_LENGTH)
        );
        assert!(
            lines[1..lines.len() - 1]
                .iter()
                .all(|line| line.len() == PAYLOAD_LINE_LENGTH)
        );
    }

    #[test]
    fn epoch_is_read_from_the_marker() {
        assert_eq!(epoch("encrv0.1e3").unwrap(), 3);
        assert_eq!(epoch("  encrv0.1e12 - see README.md\n  YWdl").unwrap(), 12);
    }

    #[test]
    fn bad_marker_gives_an_error() {
        for envelope in [
            "",
            "encrv0.1e",
            "encrv0.1ex",
            "encrv0.2e1",
            "encrv0.1e1-note",
            "YWdl",
        ] {
            assert!(epoch(envelope).is_err(), "{envelope:?}");
        }
    }
}
