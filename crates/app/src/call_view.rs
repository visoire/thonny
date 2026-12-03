//! The view of one function call while debugging, as the window Thonny opens for each call: which
//! frame it shows, the lines of its function, the marked place and the expression box.

use std::collections::BTreeSet;

use thonny_debugger::position::byte_offset;
use thonny_debugger::{ExpressionBox, expression_box};
use thonny_protocol::{Frame, TextRange};

use crate::highlight::{Token, TokenKind, tokens};

/// What the user is looking at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Viewed {
    /// The call that is running: what every new step shows.
    #[default]
    Active,
    /// The editor, with the whole file.
    Program,
    /// One of the calls on the stack.
    Call(u64),
}

/// Whether there are calls to choose between.
pub fn has_calls(stack: &[Frame]) -> bool {
    stack.len() > 1 || stack.iter().any(|frame| frame.locals.is_some())
}

/// The call to show in its own view. `None` leaves the editor on screen: module level code is shown
/// there.
pub fn shown_call(stack: &[Frame], viewed: Viewed) -> Option<&Frame> {
    let frame = match viewed {
        Viewed::Active => stack.last(),
        Viewed::Program => None,
        Viewed::Call(id) => stack.iter().find(|frame| frame.id == id).or_else(|| stack.last()),
    };
    frame.filter(|frame| frame.locals.is_some())
}

/// The frame whose place the editor marks while it shows `filename`: the module level code of that
/// file, else the innermost call in it.
pub fn editor_frame<'a>(stack: &'a [Frame], filename: &str) -> Option<&'a Frame> {
    let here = || stack.iter().rev().filter(|frame| frame.filename == filename);
    here().find(|frame| frame.locals.is_none()).or_else(|| here().next())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Code {
        text: String,
        kind: TokenKind,
        focused: bool,
    },
    /// The expression box, in place of the source it works on.
    Box(ExpressionBox),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallLine {
    /// Its number in the file.
    pub number: u32,
    pub parts: Vec<Part>,
}

/// For each line, whether it goes on from the one before: inside a string or brackets, or after a
/// backslash.
fn continuations(source: &str) -> Vec<bool> {
    let mut found = vec![false];
    let mut depth = 0_usize;
    for token in tokens(source) {
        let Some(text) = source.get(token.start..token.end) else { continue };
        for (at, c) in text.char_indices() {
            match c {
                '(' | '[' | '{' if token.kind == TokenKind::Plain => depth += 1,
                ')' | ']' | '}' if token.kind == TokenKind::Plain => depth = depth.saturating_sub(1),
                '\n' => {
                    let backslash = source.get(..token.start + at).is_some_and(|before| before.ends_with('\\'));
                    found.push(token.kind == TokenKind::Text || depth > 0 || backslash);
                }
                _ => {}
            }
        }
    }
    found
}

/// The first and last line of the definition that starts at line `first`, counted from 1. For code
/// without a block of its own, such as a lambda, the statement it is in.
pub fn block(source: &str, first: u32) -> Option<(u32, u32)> {
    let lines: Vec<&str> = source.split('\n').collect();
    let continued = continuations(source);
    let goes_on = |at: usize| continued.get(at).copied().unwrap_or(false);
    let mut start = usize::try_from(first).ok()?.checked_sub(1)?;
    if start >= lines.len() {
        return None;
    }
    while start > 0 && goes_on(start) {
        start -= 1;
    }
    let indent = |line: &str| line.len() - line.trim_start().len();
    let starts = |at: usize| lines.get(at).map_or("", |line| line.trim_start());
    let next = |at: usize| (at + 1..lines.len()).find(|line| !goes_on(*line));
    let end_of = |at: usize| next(at).unwrap_or(lines.len()) - 1;
    let own = lines.get(start).map_or(0, |line| indent(line));

    let mut header = start;
    while starts(header).starts_with(['@', '#']) || starts(header).is_empty() {
        let Some(line) = next(header) else { break };
        header = line;
    }
    let defines = ["def ", "class ", "async "].iter().any(|word| starts(header).starts_with(word));
    let mut end = end_of(if defines { header } else { start });
    if defines {
        let mut at = header;
        while let Some(line) = next(at) {
            at = line;
            let text = starts(line);
            if text.is_empty() {
                continue;
            }
            if lines.get(line).is_some_and(|whole| indent(whole) > own) {
                end = end_of(line);
            } else if !text.starts_with('#') {
                break;
            }
        }
    }
    Some((u32::try_from(start + 1).ok()?, u32::try_from(end + 1).ok()?))
}

/// What the view of `frame` shows of `source`. Empty when the frame does not fit the source.
pub fn call_lines(source: &str, frame: &Frame) -> Vec<CallLine> {
    let whole = || u32::try_from(source.split('\n').count()).unwrap_or(u32::MAX);
    let found = if frame.code_name == "<module>" { Some((1, whole())) } else { block(source, frame.first_line) };
    let Some((first, last)) = found else { return Vec::new() };
    let Some(from) = byte_offset(source, first, 0) else { return Vec::new() };
    let Some(last_start) = byte_offset(source, last, 0) else { return Vec::new() };
    let to = source.get(last_start..).and_then(|rest| rest.find('\n')).map_or(source.len(), |at| last_start + at);

    let span = |range: &TextRange| {
        let start = byte_offset(source, range.line, range.col)?;
        let end = byte_offset(source, range.end_line, range.end_col)?;
        (start >= from && start < end && end <= to).then_some((start, end))
    };
    let shown_box = expression_box(source, frame).and_then(|found| Some((span(&found.range)?, found)));
    let focus = span(&frame.focus);
    let colours: Vec<Token> = tokens(source);

    let mut cuts = BTreeSet::from([from, to]);
    cuts.extend(colours.iter().flat_map(|token| [token.start, token.end]));
    cuts.extend(focus.iter().flat_map(|(a, b)| [*a, *b]));
    cuts.extend(shown_box.iter().flat_map(|((a, b), _)| [*a, *b]));
    cuts.extend(source.match_indices('\n').flat_map(|(at, _)| [at, at + 1]));
    let cuts: Vec<usize> = cuts.into_iter().filter(|cut| (from..=to).contains(cut)).collect();

    let mut lines = Vec::new();
    let mut line = CallLine { number: first, parts: Vec::new() };
    let mut number = first;
    for pair in cuts.windows(2) {
        let [a, b] = *pair else { continue };
        let Some(text) = source.get(a..b) else { continue };
        let breaks = u32::try_from(text.matches('\n').count()).unwrap_or(0);
        number = number.saturating_add(breaks);
        if let Some(((start, end), found)) = &shown_box
            && (*start..*end).contains(&a)
        {
            if a == *start {
                line.parts.push(Part::Box(found.clone()));
            }
        } else if text == "\n" {
            lines.push(std::mem::replace(&mut line, CallLine { number, parts: Vec::new() }));
        } else {
            let at = colours.partition_point(|token| token.end <= a);
            let kind = colours.get(at).map_or(TokenKind::Plain, |token| token.kind);
            let focused = focus.is_some_and(|(x, y)| a >= x && b <= y);
            line.parts.push(Part::Code { text: text.to_owned(), kind, focused });
        }
    }
    lines.push(line);
    lines
}

#[cfg(test)]
mod tests;
