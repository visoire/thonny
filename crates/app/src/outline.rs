//! The classes and functions of a program, for the outline.

use crate::highlight::{TokenKind, tokens};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    pub name: String,
    pub is_class: bool,
    /// From 1.
    pub line: u32,
    /// How many definitions it lies inside.
    pub depth: usize,
}

/// In source order. Works on half-typed code, because it only needs the `def` and `class` lines.
pub fn outline(source: &str) -> Vec<Definition> {
    let mut found = Vec::new();
    // The indentation of each definition the current one may lie in.
    let mut around: Vec<usize> = Vec::new();
    // The lines are counted as the definitions are passed, so that the text is gone over once.
    let (mut counted, mut line, mut line_start) = (0, 1_u32, 0);
    for token in tokens(source).into_iter().filter(|token| token.kind == TokenKind::Definition) {
        for (at, _) in source[counted..token.start].match_indices('\n') {
            line = line.saturating_add(1);
            line_start = counted + at + 1;
        }
        counted = token.start;
        let head = &source[line_start..token.start];
        let indent = head.len() - head.trim_start().len();
        while around.last().is_some_and(|outer| *outer >= indent) {
            around.pop();
        }
        found.push(Definition {
            name: source[token.start..token.end].to_owned(),
            is_class: head.trim_start().starts_with("class"),
            line,
            depth: around.len(),
        });
        around.push(indent);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nesting_follows_indentation_and_strings_are_skipped() {
        let source = "class A:\n    def f(self):\n        def g():\n            pass\n    async def h(self): pass\n\n\"\"\"\ndef no():\n\"\"\"\ndef top():\n    pass\n";
        let seen: Vec<_> =
            outline(source).into_iter().map(|item| (item.name, item.is_class, item.line, item.depth)).collect();
        assert_eq!(
            seen,
            [
                ("A".to_owned(), true, 1, 0),
                ("f".to_owned(), false, 2, 1),
                ("g".to_owned(), false, 3, 2),
                ("h".to_owned(), false, 5, 1),
                ("top".to_owned(), false, 10, 0),
            ]
        );
    }
}
