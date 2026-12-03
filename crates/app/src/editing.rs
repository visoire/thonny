//! Editing rules that work on plain text, independent of the editor widget. Offsets are byte
//! offsets on character boundaries, `\n` line breaks.

use std::ops::Range;

/// The keys of the tablet symbol bar, in order. `"Tab"` indents.
/// The row scrolls on a narrow screen, so what is needed most comes first.
pub const SYMBOL_BAR: &[&str] =
    &["Tab", ":", "(", ")", "\"", "'", "=", "[", "]", "_", "#", "+", "-", "*", "/", "<", ">", "{", "}"];

pub const INDENT: &str = "    ";

/// A text change: the new text and the new selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub text: String,
    pub start: usize,
    pub end: usize,
}

/// The one range of `before` that has to change to give `after`, and what goes there. An editor
/// that is given only this keeps its caret, marks and undo history elsewhere.
pub fn difference<'a>(before: &str, after: &'a str) -> (Range<usize>, &'a str) {
    let prefix: usize = before.chars().zip(after.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
    let suffix: usize = before[prefix..]
        .chars()
        .rev()
        .zip(after[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    (prefix..before.len() - suffix, &after[prefix..after.len() - suffix])
}

/// Replaces the selection with `insert` and puts the caret behind it.
pub fn insert(text: &str, start: usize, end: usize, insert: &str) -> Edit {
    let (start, end) = clamp(text, start, end);
    let mut result = String::with_capacity(text.len() + insert.len());
    result.push_str(&text[..start]);
    result.push_str(insert);
    result.push_str(&text[end..]);
    let caret = start + insert.len();
    Edit { text: result, start: caret, end: caret }
}

/// Enter: keep the indentation, one level more after a line ending in `:`.
pub fn newline(text: &str, start: usize, end: usize) -> Edit {
    let (start, end) = clamp(text, start, end);
    let line_start = text[..start].rfind('\n').map_or(0, |at| at + 1);
    let line = &text[line_start..start];
    let indent: String = line.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    let extra = if code_part(line).trim_end().ends_with(':') { INDENT } else { "" };
    insert(text, start, end, &format!("\n{indent}{extra}"))
}

/// Whether Enter at the end of what was typed at the shell's prompt should run it. As at Python's
/// own prompt: not while a bracket or a long string is open or a line ends in `\`, and a block runs
/// only after an empty line. Python judges everything else.
pub fn is_complete(source: &str) -> bool {
    let mut depth = 0usize;
    let mut quote: Option<(char, bool)> = None;
    let mut block = false;
    let mut continued = false;
    // The last character that is neither space nor comment.
    let mut last = ' ';
    let mut characters = source.chars().peekable();
    // `true` when two more of `c` follow, which are then taken.
    let tripled = |characters: &mut std::iter::Peekable<std::str::Chars<'_>>, c: char| {
        let mut ahead = characters.clone();
        let three = ahead.next() == Some(c) && ahead.next() == Some(c);
        if three {
            *characters = ahead;
        }
        three
    };
    while let Some(c) = characters.next() {
        continued = false;
        if let Some((open, long)) = quote {
            if c == '\\' {
                characters.next();
            } else if c == open && (!long || tripled(&mut characters, c)) {
                quote = None;
                last = c;
            } else if c == '\n' && !long {
                // An unfinished short string is an error Python should report.
                return true;
            }
            continue;
        }
        match c {
            '#' => {
                while characters.peek().is_some_and(|next| *next != '\n') {
                    characters.next();
                }
            }
            '"' | '\'' => quote = Some((c, tripled(&mut characters, c))),
            '(' | '[' | '{' => {
                depth += 1;
                last = c;
            }
            ')' | ']' | '}' => {
                depth = depth.saturating_sub(1);
                last = c;
            }
            '\\' if characters.peek().is_none_or(|next| *next == '\n') => {
                continued = true;
                characters.next();
            }
            '\n' => {
                block |= depth == 0 && last == ':';
                if depth == 0 {
                    last = ' ';
                }
            }
            _ if c.is_whitespace() => {}
            _ => last = c,
        }
    }
    block |= depth == 0 && last == ':';
    let blank_end = source.contains('\n') && source.rsplit('\n').next().is_some_and(|line| line.trim().is_empty());
    let decorated = source.trim_start().starts_with('@');
    let open = depth > 0 || quote.is_some_and(|(_, long)| long) || continued;
    !open && (!(block || decorated) || blank_end)
}

/// The whole lines a selection touches, as a byte range without the last line break.
fn line_block(text: &str, start: usize, end: usize) -> (usize, usize) {
    let from = text[..start].rfind('\n').map_or(0, |at| at + 1);
    // A selection ending right after a line break does not include the next line.
    let last = if end > start && text[..end].ends_with('\n') { end - 1 } else { end };
    let to = text[last..].find('\n').map_or(text.len(), |at| last + at);
    (from, to)
}

/// Tab: one level more for every selected line; within a line it types the indentation.
pub fn indent(text: &str, start: usize, end: usize) -> Edit {
    let (start, end) = clamp(text, start, end);
    if !text[start..end].contains('\n') {
        return insert(text, start, end, INDENT);
    }
    let (from, to) = line_block(text, start, end);
    let changed: Vec<String> = text[from..to]
        .split('\n')
        .map(|line| if line.is_empty() { String::new() } else { format!("{INDENT}{line}") })
        .collect();
    let changed = changed.join("\n");
    let result = format!("{}{changed}{}", &text[..from], &text[to..]);
    Edit { start: from, end: from + changed.len(), text: result }
}

/// Shift+Tab: one level less for the line of the caret, or for every selected line.
pub fn dedent(text: &str, start: usize, end: usize) -> Edit {
    let (start, end) = clamp(text, start, end);
    let (from, to) = line_block(text, start, end);
    let strip = |line: &str| -> usize {
        if line.starts_with('\t') { 1 } else { line.bytes().take(INDENT.len()).take_while(|b| *b == b' ').count() }
    };
    let changed: Vec<&str> = text[from..to].split('\n').map(|line| &line[strip(line)..]).collect();
    let changed = changed.join("\n");
    let result = format!("{}{changed}{}", &text[..from], &text[to..]);
    if start == end {
        let removed = to - from - changed.len();
        let caret = start.saturating_sub(removed).max(from);
        return Edit { text: result, start: caret, end: caret };
    }
    Edit { start: from, end: from + changed.len(), text: result }
}

/// Adds `#` to every selected line, or removes it when all of them have one.
pub fn toggle_comment(text: &str, start: usize, end: usize) -> Edit {
    let (start, end) = clamp(text, start, end);
    let (from, to) = line_block(text, start, end);
    let block = &text[from..to];

    let filled = || block.split('\n').filter(|line| !line.trim().is_empty());
    let remove = filled().next().is_some() && filled().all(|line| line.trim_start().starts_with('#'));

    let changed: Vec<String> = block
        .split('\n')
        .map(|line| {
            if remove {
                match line.split_once('#') {
                    Some((before, after)) if before.trim().is_empty() => {
                        format!("{before}{}", after.strip_prefix(' ').unwrap_or(after))
                    }
                    _ => line.to_owned(),
                }
            } else if line.trim().is_empty() {
                line.to_owned()
            } else {
                format!("# {line}")
            }
        })
        .collect();
    let changed = changed.join("\n");

    let result = format!("{}{changed}{}", &text[..from], &text[to..]);
    Edit { start: from, end: from + changed.len(), text: result }
}

/// The line without its comment. Quotes are tracked so `#` inside a string stays.
fn code_part(line: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (at, c) in line.char_indices() {
        match quote {
            Some(open) => {
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == open {
                    quote = None;
                }
            }
            None if c == '#' => return &line[..at],
            None if c == '"' || c == '\'' => quote = Some(c),
            None => {}
        }
    }
    line
}

fn clamp(text: &str, start: usize, end: usize) -> (usize, usize) {
    let floor = |mut at: usize| {
        at = at.min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        at
    };
    let (a, b) = (floor(start), floor(end));
    (a.min(b), a.max(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enter_at_end(text: &str) -> String {
        newline(text, text.len(), text.len()).text
    }

    #[test]
    fn enter_indents_after_a_colon_but_not_after_a_commented_one() {
        assert!(enter_at_end("def f():").ends_with("\n    "));
        assert!(enter_at_end("    if x:  # check").ends_with("\n        "));
        assert!(enter_at_end("    y = 1  # note:").ends_with("\n    "));
        assert!(enter_at_end("s = '#:'").ends_with("'\n"));
    }

    #[test]
    fn toggling_a_comment_twice_restores_the_block() {
        let text = "if grün:\n    los()\n\nende()\n";
        let end = text.find("ende").unwrap();
        let commented = toggle_comment(text, 0, end);
        assert!(commented.text.starts_with("# if grün:\n#     los()\n\n"));
        assert!(commented.text.ends_with("ende()\n") && !commented.text.contains("# ende"));
        assert_eq!(toggle_comment(&commented.text, commented.start, commented.end).text, text);
    }

    #[test]
    fn tab_on_a_selection_indents_lines_instead_of_replacing_them() {
        let text = "a = 1\n\nb = 2\nc = 3\n";
        let end = text.find("c =").unwrap();
        let more = indent(text, 0, end);
        assert_eq!(more.text, "    a = 1\n\n    b = 2\nc = 3\n");
        assert_eq!(dedent(&more.text, more.start, more.end).text, text);
        // A caret dedents its own line and stays on it.
        let line = "x:\n    y";
        let less = dedent(line, line.len(), line.len());
        assert_eq!((less.text.as_str(), less.start), ("x:\ny", 4));
        assert_eq!(dedent(line, 0, 0).text, line);
    }

    #[test]
    fn the_prompt_waits_while_something_is_open() {
        for complete in ["1 + 1", "x = ':'", "print('(')  # (", "if x: pass", "for i in a:\n    i\n", "'unfinished", ""]
        {
            assert!(is_complete(complete), "{complete:?}");
        }
        for open in ["f(1,", "[", "'''text", "a = 1 + \\", "for i in a:", "for i in a:\n    print(i)", "@d", "x = {\n"]
        {
            assert!(!is_complete(open), "{open:?}");
        }
    }

    #[test]
    fn only_the_changed_middle_is_replaced() {
        for (before, after) in [("abc", "abc"), ("", "x = 1"), ("aaaa", "aa"), ("ü = 1\n", "ö = 1\n"), ("a", "# a")] {
            let (removed, added) = difference(before, after);
            assert_eq!(format!("{}{added}{}", &before[..removed.start], &before[removed.end..]), after);
        }
        assert_eq!(difference("print(1)\n", "print(12)\n"), (7..7, "2"));
    }

    #[test]
    fn offsets_inside_a_character_do_not_panic() {
        let edit = insert("ü", 1, 1, "x");
        assert_eq!(edit.text, "xü");
    }
}
