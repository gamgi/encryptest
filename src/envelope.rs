use age::x25519;
use anyhow::{Context, Result, anyhow, bail};
use base64::{Engine, engine::general_purpose::STANDARD};

const MARKER: &str = "encryptest ";
const FORMAT: u32 = 1;
const PAYLOAD_LINE_LENGTH: usize = 64;

/// Encrypts the body to the project key, and gives the marker line and the payload lines.
pub fn encrypt(
    body: &str,
    recipient: &x25519::Recipient,
    epoch: u32,
    note: Option<&str>,
) -> Result<Vec<String>> {
    let payload = STANDARD.encode(age::encrypt(recipient, body.as_bytes())?);
    Ok(lines(&payload, epoch, note))
}

/// Gives the marker line and the payload lines of a saved payload.
pub fn lines(payload: &str, epoch: u32, note: Option<&str>) -> Vec<String> {
    let marker = match note {
        Some(note) => format!("{MARKER}{FORMAT}e{epoch} - {note}"),
        None => format!("{MARKER}{FORMAT}e{epoch}"),
    };
    let payload_lines = payload
        .as_bytes()
        .chunks(PAYLOAD_LINE_LENGTH)
        .map(|chunk| String::from_utf8_lossy(chunk).into_owned());
    std::iter::once(marker).chain(payload_lines).collect()
}

/// Tells if the line starts with a marker of any format version.
pub fn is_marker(line: &str) -> bool {
    line.strip_prefix(MARKER)
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

/// Gives the epoch in the marker line of the envelope.
pub fn epoch(envelope: &str) -> Result<u32> {
    let line = envelope.lines().next().unwrap_or_default().trim();
    let invalid = || anyhow!("not a valid envelope marker: {line}");
    let rest = line.strip_prefix(MARKER).ok_or_else(invalid)?;
    let (format, rest) = split_number(rest).ok_or_else(invalid)?;
    if format != FORMAT {
        bail!("envelope format {format} is not supported by this version of encryptest: {line}");
    }
    let rest = rest.strip_prefix('e').ok_or_else(invalid)?;
    match split_number(rest) {
        Some((epoch, note)) if note.is_empty() || note.starts_with(" - ") => Ok(epoch),
        _ => Err(invalid()),
    }
}

/// Splits the leading ASCII digits from the text and parses them.
fn split_number(text: &str) -> Option<(u32, &str)> {
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    let (digits, rest) = text.split_at(end);
    Some((digits.parse().ok()?, rest))
}

/// Gives the payload of the envelope on one line.
pub fn payload(envelope: &str) -> String {
    envelope.lines().skip(1).map(str::trim).collect()
}

pub fn decrypt(envelope: &str, identity: &x25519::Identity) -> Result<String> {
    epoch(envelope)?;
    let ciphertext = STANDARD
        .decode(payload(envelope))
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
        assert_eq!(lines[0], "encryptest 1e3 - see README.md");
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
        assert_eq!(epoch("encryptest 1e3").unwrap(), 3);
        assert_eq!(
            epoch("  encryptest 1e12 - see README.md\n  YWdl").unwrap(),
            12
        );
    }

    #[test]
    fn bad_marker_gives_an_error() {
        for envelope in [
            "",
            "encryptest",
            "encryptest 1",
            "encryptest 1e",
            "encryptest 1ex",
            "encryptest 1e+3",
            "encryptest +1e3",
            "encryptest 1e1-note",
            "encrv0.1e1",
            "YWdl",
        ] {
            let error = epoch(envelope).unwrap_err().to_string();
            assert!(error.starts_with("not a valid envelope marker"), "{error}");
        }
    }

    #[test]
    fn unknown_format_gives_an_error() {
        for envelope in ["encryptest 2e1", "encryptest 2 - other fields"] {
            let error = epoch(envelope).unwrap_err().to_string();
            assert!(
                error.starts_with("envelope format 2 is not supported"),
                "{error}"
            );
        }
    }

    #[test]
    fn marker_needs_a_format_version() {
        assert!(is_marker("encryptest 1e3"));
        assert!(is_marker("encryptest 2 - other fields"));
        assert!(!is_marker("encryptest is a tool"));
        assert!(!is_marker("encrv0.1e3"));
    }
}
