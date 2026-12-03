//! Converting between the runtime's positions and the editor's.
//!
//! CPython counts columns in UTF-8 bytes. A text area counts in UTF-16 code units and people see
//! characters, so umlauts and emoji make all three differ. `source` must use `\n` line breaks.

/// Byte offset into `source` of line `line` (from 1), byte column `col`. `None` when the position
/// is outside the text or splits a character.
pub fn byte_offset(source: &str, line: u32, col: u32) -> Option<usize> {
    let mut start = 0;
    for _ in 1..line {
        start += source.get(start..)?.find('\n')? + 1;
    }
    let offset = start + col as usize;
    let line_end = start + source.get(start..)?.find('\n').unwrap_or(source.len() - start);
    (line >= 1 && offset <= line_end && source.is_char_boundary(offset)).then_some(offset)
}

/// Characters from the start of the line to byte offset `offset`.
pub fn char_column(source: &str, offset: usize) -> usize {
    let before = source.get(..offset).unwrap_or(source);
    before.rsplit('\n').next().unwrap_or("").chars().count()
}

/// UTF-16 code units before byte offset `offset`.
pub fn utf16_offset(source: &str, offset: usize) -> usize {
    source.get(..offset).unwrap_or(source).encode_utf16().count()
}

/// The byte offset of UTF-16 offset `units`, rounded up to the next character boundary.
pub fn byte_offset_of_utf16(source: &str, units: usize) -> usize {
    let mut seen = 0;
    for (offset, character) in source.char_indices() {
        if seen >= units {
            return offset;
        }
        seen += character.len_utf16();
    }
    source.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "grüße = '😀'\nx = grüße\n";

    #[test]
    fn byte_columns_of_non_ascii_lines_map_to_characters_and_utf16() {
        let quote = byte_offset(SOURCE, 1, "grüße = ".len() as u32).unwrap();
        assert_eq!(&SOURCE[quote..quote + 1], "'");
        assert!(char_column(SOURCE, quote) < quote, "two-byte letters count once");

        let after = byte_offset(SOURCE, 1, "grüße = '😀".len() as u32).unwrap();
        let utf16 = utf16_offset(SOURCE, after);
        assert_eq!(utf16 - utf16_offset(SOURCE, quote), 3, "the emoji takes two units");
        assert_eq!(byte_offset_of_utf16(SOURCE, utf16), after);

        let second = byte_offset(SOURCE, 2, 4).unwrap();
        assert!(SOURCE[second..].starts_with("grüße"));
        assert_eq!(char_column(SOURCE, second), 4);
    }

    #[test]
    fn positions_outside_the_text_are_refused() {
        assert_eq!(byte_offset(SOURCE, 0, 0), None);
        assert_eq!(byte_offset(SOURCE, 9, 0), None);
        assert_eq!(byte_offset(SOURCE, 2, 99), None);
        assert_eq!(byte_offset(SOURCE, 1, 3), None, "inside the ü");
    }
}
