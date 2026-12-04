//! A program as a link: its name and text in the part of the address after `#`, which browsers
//! do not send to a server. Nothing is stored anywhere but in the link itself.

use crate::workspace::is_file_name;

/// Longer programs make links that mail and learning platforms tend to cut off.
pub const MAX_BYTES: usize = 20_000;

const PREFIX: &str = "share=";
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// URL-safe Base64 without padding.
fn encode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let [first, second, third] = [0, 1, 2].map(|at| u32::from(chunk.get(at).copied().unwrap_or(0)));
        let group = first << 16 | second << 8 | third;
        // One byte makes two characters, two make three.
        for at in 0..=chunk.len() {
            let digit = (group >> (18 - 6 * at) & 63) as usize;
            text.extend(ALPHABET.get(digit).map(|digit| char::from(*digit)));
        }
    }
    text
}

fn decode(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() * 3 / 4);
    for chunk in text.as_bytes().chunks(4) {
        let mut group = 0_u32;
        for at in 0..4 {
            let digit = match chunk.get(at) {
                Some(c) => ALPHABET.iter().position(|digit| digit == c)?,
                None => 0,
            };
            group = group << 6 | u32::try_from(digit).ok()?;
        }
        let length = chunk.len().checked_sub(1).filter(|length| *length > 0)?;
        bytes.extend(group.to_be_bytes().iter().skip(1).take(length));
    }
    Some(bytes)
}

/// What to put after `#`; `None` when the program is too long for a link. A link holds one file,
/// so its folders are left out.
pub fn fragment(name: &str, text: &str) -> Option<String> {
    let name = name.rsplit('/').next().unwrap_or(name);
    (text.len() <= MAX_BYTES).then(|| format!("{PREFIX}{}.{}", encode(name.as_bytes()), encode(text.as_bytes())))
}

/// Whether the part of an address after `#` claims to hold a program.
pub fn is_shared(fragment: &str) -> bool {
    fragment.trim_start_matches('#').starts_with(PREFIX)
}

/// The name and text of a shared program. `None` when the link is damaged, for example cut off.
pub fn read(fragment: &str) -> Option<(String, String)> {
    let (name, text) = fragment.trim_start_matches('#').strip_prefix(PREFIX)?.split_once('.')?;
    // A link made by someone else must not make the app hold more than it would write itself.
    if text.len() > MAX_BYTES.div_ceil(3) * 4 || name.len() > 400 {
        return None;
    }
    let name = String::from_utf8(decode(name)?).ok().filter(|name| is_file_name(name))?;
    Some((name, String::from_utf8(decode(text)?).ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_program_reads_back_as_it_was() {
        for text in ["", "x", "xy", "xyz", "print('Grüße 😀')\n\tif a < b: pass  # ?&#%+/=\n"] {
            let link = fragment("mein Programm.py", text).unwrap_or_default();
            assert!(link.bytes().all(|c| c.is_ascii_alphanumeric() || b"=-_.".contains(&c)), "{link}");
            assert_eq!(read(&format!("#{link}")), Some(("mein Programm.py".to_owned(), text.to_owned())), "{link}");
        }
        // The encoding other tools use, so that a link can be checked by hand.
        assert_eq!(fragment("a", "hi?>").as_deref(), Some("share=YQ.aGk_Pg"));
    }

    #[test]
    fn damaged_hostile_and_oversized_links_are_refused() {
        assert!(!is_shared("#top") && is_shared("#share=x") && read("#top").is_none());
        // Cut off, wrong characters, no name, a folder as a name, not UTF-8.
        for damaged in
            ["share=", "share=YQ", "share=YQ.a", "share=YQ.a b", "share=.aGk", "share=Li4vYQ.aGk", "share=YQ._w"]
        {
            assert_eq!(read(damaged), None, "{damaged}");
        }
        assert!(fragment("a.py", &"x".repeat(MAX_BYTES)).is_some_and(|link| read(&link).is_some()));
        assert_eq!(fragment("a.py", &"x".repeat(MAX_BYTES + 1)), None);
        assert_eq!(read(&format!("share=YQ.{}", "A".repeat(MAX_BYTES * 2))), None);
    }
}
