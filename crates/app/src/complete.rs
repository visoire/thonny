//! When Python is asked for completions and call tips. The answers come from the runtime
//! (`python/thonny_rt/analysis.py`); here is only where in the program a question makes sense.
//! Offsets are byte offsets on character boundaries.

use crate::highlight::{TokenKind, tokens};

/// Whether typing at `at` writes a comment or the inside of a string.
pub fn in_text_or_comment(source: &str, at: usize) -> bool {
    tokens(source).into_iter().any(|token| match token.kind {
        TokenKind::Comment => token.start < at && at <= token.end,
        TokenKind::Text => {
            token.start < at && (at < token.end || at == token.end && !closed(&source[token.start..token.end]))
        }
        _ => false,
    })
}

/// Whether a string literal, with its prefix, has its closing quote.
fn closed(literal: &str) -> bool {
    let body = literal.trim_start_matches(|c| c != '"' && c != '\'');
    let Some(quote) = body.chars().next() else { return true };
    let triple: String = std::iter::repeat_n(quote, 3).collect();
    let mark = if body.starts_with(&triple) { triple.as_str() } else { &body[..1] };
    body.len() >= 2 * mark.len() && body.ends_with(mark)
}

/// The `(` of the innermost call that is still open at `at`.
pub fn open_call(source: &str, at: usize) -> Option<usize> {
    let mut open = Vec::new();
    for token in tokens(source) {
        if token.start >= at {
            break;
        }
        if matches!(token.kind, TokenKind::Text | TokenKind::Comment) {
            continue;
        }
        for (offset, c) in source.get(token.start..token.end.min(at)).unwrap_or_default().char_indices() {
            match c {
                '(' | '[' | '{' => open.push((token.start + offset, c)),
                ')' | ']' | '}' => {
                    open.pop();
                }
                _ => {}
            }
        }
    }
    open.into_iter().rev().find(|(_, c)| *c == '(').map(|(paren, _)| paren)
}

/// Whether Tab with the caret at `at` asks for completions rather than indents: as in Thonny,
/// right after a name or a dot.
pub fn tab_completes(source: &str, at: usize) -> bool {
    let before = source.get(..at).unwrap_or_default();
    let word = last_word(before);
    let asks = match before.strip_suffix('.') {
        // Not the point of a number.
        Some(owner) => !last_word(owner).starts_with(|c: char| c.is_ascii_digit()),
        None => word.starts_with(|c: char| c.is_alphabetic() || c == '_'),
    };
    asks && !in_text_or_comment(source, at)
}

/// Whether typing `added` begins an argument of a call, so that its parameters are worth showing.
pub fn begins_argument(added: &str) -> bool {
    // The editor closes a bracket together with opening it.
    matches!(added, "(" | "()" | "," | ", ")
}

/// The letters, digits and `_` that `text` ends in.
fn last_word(text: &str) -> &str {
    text.rsplit(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or_default()
}

/// A byte offset counted in characters, as Python counts.
pub fn characters(source: &str, at: usize) -> u32 {
    u32::try_from(source.get(..at).map_or(0, |before| before.chars().count())).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The source without the `|` that marks the caret, and the caret's offset.
    fn at_mark(marked: &str) -> (String, usize) {
        let at = marked.find('|').unwrap();
        (marked.replacen('|', "", 1), at)
    }

    #[test]
    fn comments_and_the_inside_of_strings_are_left_alone() {
        for (marked, inside) in [
            ("pri|", false),
            ("# pri|", true),
            ("x = 1  # pri|\ny", true),
            ("'pri|'", true),
            ("'pri'|", false),
            ("'pri|", true),
            ("'|", true),
            ("f\"\"\"a\nb|", true),
            ("\"\"\"a\"\"\"|", false),
            ("''.up|", false),
        ] {
            let (source, at) = at_mark(marked);
            assert_eq!(in_text_or_comment(&source, at), inside, "{marked}");
        }
    }

    #[test]
    fn the_innermost_open_call_is_found() {
        for (marked, call) in [
            ("print(|", Some(5)),
            ("print(len(x), |", Some(5)),
            ("print(len(|", Some(9)),
            ("print([1, |", Some(5)),
            ("print(')', |", Some(5)),
            ("print(  # )\n|", Some(5)),
            ("print(1)|", None),
            ("a = 1, |", None),
            ("ü = max(ü, |)", Some(8)),
        ] {
            let (source, at) = at_mark(marked);
            assert_eq!(open_call(&source, at), call, "{marked}");
        }
    }

    #[test]
    fn tab_completes_only_after_a_name_or_a_dot() {
        for (marked, completes) in [
            ("pri|", true),
            ("math.|", true),
            ("x1|", true),
            ("1|", false),
            ("1.|", false),
            ("print(|", false),
            ("    |", false),
            ("|", false),
            ("# see|", false),
        ] {
            let (source, at) = at_mark(marked);
            assert_eq!(tab_completes(&source, at), completes, "{marked}");
        }
        assert_eq!(characters("é = 1", 2), 1);
        assert!(begins_argument("()") && begins_argument(","));
        assert!(!begins_argument("f(1)") && !begins_argument(")"));
    }
}
