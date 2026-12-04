//! Colouring Python source. A small scanner, not a parser: it only has to be right about where
//! strings and comments are, and never fail on half-typed code.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Plain,
    Keyword,
    Builtin,
    /// The name after `def` or `class`.
    Definition,
    Number,
    Text,
    Comment,
    Decorator,
}

/// A piece of the source as a byte range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub start: usize,
    pub end: usize,
    pub kind: TokenKind,
}

const KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del",
    "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal",
    "not", "or", "pass", "raise", "return", "try", "while", "with", "yield",
];

const BUILTINS: &[&str] = &[
    "abs",
    "all",
    "any",
    "bin",
    "bool",
    "bytes",
    "chr",
    "dict",
    "dir",
    "divmod",
    "enumerate",
    "filter",
    "float",
    "format",
    "hex",
    "id",
    "input",
    "int",
    "isinstance",
    "iter",
    "len",
    "list",
    "map",
    "max",
    "min",
    "next",
    "object",
    "oct",
    "open",
    "ord",
    "pow",
    "print",
    "range",
    "repr",
    "reversed",
    "round",
    "set",
    "sorted",
    "str",
    "sum",
    "super",
    "tuple",
    "type",
    "zip",
];

/// The tokens of `source`, in order and without gaps.
pub fn tokens(source: &str) -> Vec<Token> {
    let mut found: Vec<Token> = Vec::new();
    let mut at = 0;
    let mut definition_next = false;
    let mut line_is_blank_so_far = true;
    while let Some(c) = source[at..].chars().next() {
        let rest = &source[at..];
        let (length, kind) = if c == '#' {
            (rest.find('\n').unwrap_or(rest.len()), TokenKind::Comment)
        } else if let Some(length) = string_length(rest) {
            (length, TokenKind::Text)
        } else if c.is_alphabetic() || c == '_' {
            let length = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
            let word = &rest[..length];
            let kind = if definition_next {
                TokenKind::Definition
            } else if KEYWORDS.contains(&word) {
                TokenKind::Keyword
            } else if BUILTINS.contains(&word) && !source[..at].ends_with('.') {
                TokenKind::Builtin
            } else {
                TokenKind::Plain
            };
            definition_next = kind == TokenKind::Keyword && (word == "def" || word == "class");
            (length, kind)
        } else if c.is_ascii_digit() {
            let length =
                rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.')).unwrap_or(rest.len());
            (length, TokenKind::Number)
        } else if c == '@' && line_is_blank_so_far {
            let length =
                rest[1..].find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).map_or(rest.len(), |n| n + 1);
            (length, TokenKind::Decorator)
        } else {
            if !c.is_whitespace() {
                definition_next = false;
            }
            (c.len_utf8(), TokenKind::Plain)
        };
        line_is_blank_so_far = c == '\n' || (line_is_blank_so_far && c.is_whitespace());
        let end = at + length.max(c.len_utf8());
        match found.last_mut() {
            Some(last) if last.kind == kind => last.end = end,
            _ => found.push(Token { start: at, end, kind }),
        }
        at = end;
    }
    found
}

/// The length of a string literal starting here, with its prefix. An unfinished one runs to the
/// end of its line, or of the file when triple quoted.
pub(crate) fn string_length(rest: &str) -> Option<usize> {
    let prefix = rest.bytes().take(3).position(|b| b == b'"' || b == b'\'')?;
    if !rest[..prefix].bytes().all(|b| matches!(b.to_ascii_lowercase(), b'r' | b'b' | b'f' | b'u')) {
        return None;
    }
    let body = &rest[prefix..];
    let quote = body.chars().next()?;
    let triple: String = std::iter::repeat_n(quote, 3).collect();
    let marks = if body.starts_with(&triple) { 3 } else { 1 };
    let mut escaped = false;
    for (at, c) in body.char_indices().skip(marks) {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if marks == 1 && c == '\n' {
            return Some(prefix + at);
        } else if c == quote && (marks == 1 || body[at..].starts_with(&triple)) {
            return Some(prefix + at + marks);
        }
    }
    Some(rest.len())
}

/// The coloured pieces as UTF-16 ranges, which is how a browser counts. `tokens` must be in order.
pub fn utf16_spans(code: &str, tokens: &[Token]) -> Vec<(u32, u32, TokenKind)> {
    let (mut byte, mut units) = (0, 0);
    let mut up_to = |at: usize| {
        units += code.get(byte..at).map_or(0, |part| part.encode_utf16().count());
        byte = at;
        u32::try_from(units).unwrap_or(u32::MAX)
    };
    tokens
        .iter()
        .filter(|token| token.kind != TokenKind::Plain && token.start < token.end)
        .map(|token| (up_to(token.start), up_to(token.end), token.kind))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_count_as_a_browser_does() {
        // The emoji is one character of four bytes and two UTF-16 units.
        let code = "s = '😀ü'  # ok\nif s: pass\n";
        let units: Vec<u16> = code.encode_utf16().collect();
        let spans: Vec<(String, TokenKind)> = utf16_spans(code, &tokens(code))
            .into_iter()
            .map(|(from, to, kind)| (String::from_utf16_lossy(&units[from as usize..to as usize]), kind))
            .collect();
        for (text, kind) in [("'😀ü'", TokenKind::Text), ("# ok", TokenKind::Comment), ("pass", TokenKind::Keyword)]
        {
            assert!(spans.contains(&(text.to_owned(), kind)), "{text}: {spans:?}");
        }
    }

    fn coloured(source: &str) -> Vec<(&str, TokenKind)> {
        tokens(source)
            .into_iter()
            .filter(|token| token.kind != TokenKind::Plain)
            .map(|token| (&source[token.start..token.end], token.kind))
            .collect()
    }

    #[test]
    fn words_numbers_strings_and_comments_are_told_apart() {
        use TokenKind::{Builtin, Comment, Decorator, Definition, Keyword, Number, Text};
        assert_eq!(
            coloured("@cache\ndef grün(n):  # \"no string\"\n    print(f'#{n}', 2.5)\n"),
            [
                ("@cache", Decorator),
                ("def", Keyword),
                ("grün", Definition),
                ("# \"no string\"", Comment),
                ("print", Builtin),
                ("f'#{n}'", Text),
                ("2.5", Number),
            ]
        );
        // A method that shares a built-in's name is not the built-in; words inside names stay whole.
        assert_eq!(coloured("a.print(format_x, rb)"), []);
    }

    #[test]
    fn half_typed_code_covers_the_whole_source() {
        for source in ["x = 'abc\ny = 1", "\"\"\"open\nstill", "f(\"\\", "'", "ü@x = 1 # é", "", "r'''a''' + 1"] {
            let mut at = 0;
            for token in tokens(source) {
                assert_eq!(token.start, at, "gap in {source:?}");
                assert!(source.get(token.start..token.end).is_some(), "split character in {source:?}");
                at = token.end;
            }
            assert_eq!(at, source.len(), "{source:?}");
        }
        assert_eq!(coloured("x = 'abc\ny = 1")[0], ("'abc", TokenKind::Text));
    }
}
