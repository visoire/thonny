//! Find and replace on plain text. Ranges are byte offsets on character boundaries.

use std::ops::Range;

/// The length of `needle` at the start of `text`, if it is there.
fn starts_with(text: &str, needle: &str, case_sensitive: bool) -> Option<usize> {
    if case_sensitive {
        return text.starts_with(needle).then_some(needle.len());
    }
    let mut characters = text.chars();
    let mut length = 0;
    for wanted in needle.chars() {
        let found = characters.next()?;
        if !found.to_lowercase().eq(wanted.to_lowercase()) {
            return None;
        }
        length += found.len_utf8();
    }
    Some(length)
}

/// Every place of `needle`, left to right, without overlaps. An empty needle is nowhere.
pub fn matches(text: &str, needle: &str, case_sensitive: bool) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    if needle.is_empty() {
        return found;
    }
    let mut next = 0;
    for (at, _) in text.char_indices() {
        if at >= next
            && let Some(length) = starts_with(&text[at..], needle, case_sensitive)
        {
            next = at + length;
            found.push(at..next);
        }
    }
    found
}

/// Which match to show: the first from `from` on, or going back the last before it, around the ends.
pub fn nearest(found: &[Range<usize>], from: usize, forward: bool) -> Option<usize> {
    if found.is_empty() {
        return None;
    }
    Some(if forward {
        found.iter().position(|range| range.start >= from).unwrap_or(0)
    } else {
        found.iter().rposition(|range| range.start < from).unwrap_or(found.len() - 1)
    })
}

/// The text with every match replaced, and how many there were.
pub fn replace_all(text: &str, needle: &str, replacement: &str, case_sensitive: bool) -> (String, usize) {
    let found = matches(text, needle, case_sensitive);
    let mut result = String::with_capacity(text.len());
    let mut copied = 0;
    for range in &found {
        result.push_str(&text[copied..range.start]);
        result.push_str(replacement);
        copied = range.end;
    }
    result.push_str(&text[copied..]);
    (result, found.len())
}

/// The byte offset where line `line` (from 1) starts; past the end it is the last line.
pub fn line_start(text: &str, line: u32) -> usize {
    let wanted = line.saturating_sub(1) as usize;
    std::iter::once(0).chain(text.match_indices('\n').map(|(at, _)| at + 1)).take(wanted + 1).last().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_do_not_overlap_and_can_ignore_case() {
        assert_eq!(matches("aaaa", "aa", true), [0..2, 2..4]);
        assert_eq!(matches("Über über", "über", true).as_slice(), std::slice::from_ref(&(6..11)));
        assert_eq!(matches("Über über", "ÜBER", false), [0..5, 6..11]);
        assert!(matches("abc", "", false).is_empty());
        assert!(matches("ab", "abc", false).is_empty());
    }

    #[test]
    fn searching_goes_around_the_ends() {
        let found = matches("x.x.x", "x", true);
        assert_eq!(nearest(&found, 1, true), Some(1));
        assert_eq!(nearest(&found, 5, true), Some(0));
        assert_eq!(nearest(&found, 4, false), Some(1));
        assert_eq!(nearest(&found, 0, false), Some(2));
        assert_eq!(nearest(&[], 0, true), None);
    }

    #[test]
    fn replacing_does_not_search_what_it_just_wrote() {
        assert_eq!(replace_all("a a", "a", "aa", true), ("aa aa".into(), 2));
        assert_eq!(replace_all("abc", "x", "y", true), ("abc".into(), 0));
    }

    #[test]
    fn lines_start_after_each_break() {
        let text = "eins\nzwei\n";
        assert_eq!([0, 1, 2, 3, 99].map(|line| line_start(text, line)), [0, 0, 5, 10, 10]);
    }
}
