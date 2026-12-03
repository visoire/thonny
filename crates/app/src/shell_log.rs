//! What the shell shows. Bounded, so a program that prints without end cannot freeze the page.

use std::collections::VecDeque;

/// Older output is dropped beyond this many bytes.
const MAX_BYTES: usize = 100_000;
/// ... or beyond this many line breaks.
const MAX_LINES: usize = 2_000;
/// Writes to one stream are joined up to this size, which keeps the number of elements small.
const CHUNK_BYTES: usize = 4_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellStream {
    Out,
    Err,
    /// What the user typed.
    Echo,
    /// Messages of the IDE itself.
    System,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellChunk {
    /// Unique within one log. A chunk may grow, so lists key on id and length.
    pub id: u64,
    pub stream: ShellStream,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct ShellLog {
    chunks: VecDeque<ShellChunk>,
    next_id: u64,
    bytes: usize,
    lines: usize,
    trimmed: bool,
}

fn line_breaks(text: &str) -> usize {
    text.bytes().filter(|byte| *byte == b'\n').count()
}

/// The end of `text` that fits the limits.
fn tail(text: &str) -> &str {
    let mut from = text.len().saturating_sub(MAX_BYTES);
    while !text.is_char_boundary(from) {
        from += 1;
    }
    let text = &text[from..];
    match text.rmatch_indices('\n').nth(MAX_LINES) {
        Some((at, _)) => &text[at + 1..],
        None => text,
    }
}

impl ShellLog {
    pub fn push(&mut self, stream: ShellStream, text: &str) {
        let kept = tail(text);
        if kept.len() < text.len() {
            self.trimmed = true;
        }
        if kept.is_empty() {
            return;
        }
        self.bytes += kept.len();
        self.lines += line_breaks(kept);
        match self.chunks.back_mut() {
            Some(last) if last.stream == stream && last.text.len() + kept.len() <= CHUNK_BYTES => {
                last.text.push_str(kept);
            }
            _ => {
                self.next_id += 1;
                self.chunks.push_back(ShellChunk { id: self.next_id, stream, text: kept.to_owned() });
            }
        }
        while (self.bytes > MAX_BYTES || self.lines > MAX_LINES) && self.chunks.len() > 1 {
            if let Some(old) = self.chunks.pop_front() {
                self.bytes -= old.text.len();
                self.lines -= line_breaks(&old.text);
                self.trimmed = true;
            }
        }
    }

    pub fn clear(&mut self) {
        // Ids go on counting, so a list never mistakes a new chunk for an old one.
        *self = Self { next_id: self.next_id, ..Self::default() };
    }

    pub fn chunks(&self) -> impl Iterator<Item = &ShellChunk> {
        self.chunks.iter()
    }

    /// Whether older output has been dropped, which the shell has to say.
    pub fn is_trimmed(&self) -> bool {
        self.trimmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(log: &ShellLog) -> String {
        log.chunks().map(|chunk| chunk.text.as_str()).collect()
    }

    #[test]
    fn endless_printing_stays_bounded_and_keeps_the_newest_output() {
        let mut log = ShellLog::default();
        for number in 0..50_000 {
            log.push(ShellStream::Out, &format!("{number}\n"));
        }
        assert!(log.is_trimmed());
        assert!(log.bytes <= MAX_BYTES && line_breaks(&text(&log)) <= MAX_LINES + CHUNK_BYTES);
        assert!(text(&log).ends_with("49999\n"));
        assert!(log.chunks().count() < 100, "small writes are joined");
    }

    #[test]
    fn one_huge_write_keeps_its_end_on_a_character_boundary() {
        let mut log = ShellLog::default();
        log.push(ShellStream::Out, &"ü".repeat(MAX_BYTES));
        assert!(log.is_trimmed() && text(&log).len() <= MAX_BYTES);
        log.clear();
        log.push(ShellStream::Out, &"x\n".repeat(MAX_LINES * 3));
        assert!(line_breaks(&text(&log)) <= MAX_LINES);
    }

    #[test]
    fn streams_are_not_mixed_and_clearing_never_reuses_ids() {
        let mut log = ShellLog::default();
        log.push(ShellStream::Out, "a");
        log.push(ShellStream::Err, "b");
        log.push(ShellStream::Err, "c");
        assert_eq!(log.chunks().map(|chunk| chunk.text.clone()).collect::<Vec<_>>(), ["a", "bc"]);
        let before = log.chunks().map(|chunk| chunk.id).max();
        log.clear();
        assert!(!log.is_trimmed() && log.chunks().next().is_none());
        log.push(ShellStream::Out, "d");
        assert!(log.chunks().next().map(|chunk| chunk.id) > before);
    }
}
