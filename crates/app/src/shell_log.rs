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

/// Longer lines of a program's output are folded away, as in Thonny.
pub const FOLD_OVER: usize = 1_000;

/// A part of a chunk, as the shell shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    /// A place a traceback names: `File "main.py", line 2`.
    Place {
        text: String,
        file: String,
        line: u32,
    },
    /// One very long line.
    Long {
        text: String,
        characters: usize,
    },
}

/// Where `line` of a traceback names a place: the byte range, the file and the line number.
fn place(line: &str) -> Option<(usize, usize, &str, u32)> {
    let start = line.find("File \"")?;
    let name = start + "File \"".len();
    let name_end = name + line.get(name..)?.find("\", line ")?;
    let number = name_end + "\", line ".len();
    let rest = line.get(number..)?;
    let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    let found = rest.get(..digits)?.parse().ok()?;
    Some((start, number + digits, line.get(name..name_end)?, found))
}

/// Splits a chunk into what is shown as it is, what can be clicked and what is folded.
pub fn pieces(stream: ShellStream, text: &str) -> Vec<Piece> {
    let mut found = Vec::new();
    let mut plain = String::new();
    let mut add = |plain: &mut String, piece| {
        if !plain.is_empty() {
            found.push(Piece::Text(std::mem::take(plain)));
        }
        found.push(piece);
    };
    for whole in text.split_inclusive('\n') {
        let line = whole.strip_suffix('\n').unwrap_or(whole);
        let program = matches!(stream, ShellStream::Out | ShellStream::Err);
        if program && line.len() > FOLD_OVER && line.chars().count() > FOLD_OVER {
            add(&mut plain, Piece::Long { text: line.to_owned(), characters: line.chars().count() });
        } else if stream == ShellStream::Err
            && let Some((start, end, file, number)) = place(line)
        {
            plain.push_str(&line[..start]);
            let text = line[start..end].to_owned();
            add(&mut plain, Piece::Place { text, file: file.to_owned(), line: number });
            plain.push_str(&line[end..]);
        } else {
            plain.push_str(line);
        }
        plain.push_str(&whole[line.len()..]);
    }
    if !plain.is_empty() {
        found.push(Piece::Text(plain));
    }
    found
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

    /// The newest `count` lines, oldest first, the last being the one still open. `None` stands
    /// for a line that is not output of the program.
    pub fn program_lines(&self, count: usize) -> Vec<Option<String>> {
        // Newest first while collecting; each line is put together back to front.
        let mut lines = Vec::new();
        let (mut open, mut stream) = (Vec::new(), None);
        let close = |open: &mut Vec<&str>, stream: Option<ShellStream>| {
            let text = open.drain(..).rev().collect::<String>();
            (stream.unwrap_or(ShellStream::Out) == ShellStream::Out).then_some(text)
        };
        'chunks: for chunk in self.chunks.iter().rev() {
            for (index, part) in chunk.text.rsplit('\n').enumerate() {
                if index > 0 {
                    lines.push(close(&mut open, stream.take()));
                    if lines.len() == count {
                        break 'chunks;
                    }
                }
                // A line belongs to the stream it starts in.
                if !part.is_empty() {
                    open.push(part);
                    stream = Some(chunk.stream);
                }
            }
        }
        if lines.len() < count && !self.chunks.is_empty() {
            lines.push(close(&mut open, stream));
        }
        lines.reverse();
        lines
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
    fn places_in_tracebacks_and_long_lines_are_found() {
        let traceback =
            "Traceback (most recent call last):\n  File \"main.py\", line 12, in <module>\nZeroDivisionError\n";
        assert_eq!(
            pieces(ShellStream::Err, traceback),
            [
                Piece::Text("Traceback (most recent call last):\n  ".into()),
                Piece::Place { text: "File \"main.py\", line 12".into(), file: "main.py".into(), line: 12 },
                Piece::Text(", in <module>\nZeroDivisionError\n".into()),
            ]
        );
        // The same text printed by the program is only text.
        assert_eq!(pieces(ShellStream::Out, traceback), [Piece::Text(traceback.into())]);
        for odd in ["File \"", "File \"a\", line x", "no place"] {
            assert_eq!(pieces(ShellStream::Err, odd), [Piece::Text(odd.into())]);
        }
        let long = "ü".repeat(FOLD_OVER + 1);
        assert_eq!(
            pieces(ShellStream::Out, &format!("a\n{long}\nb")),
            [
                Piece::Text("a\n".into()),
                Piece::Long { text: long.clone(), characters: FOLD_OVER + 1 },
                Piece::Text("\nb".into()),
            ]
        );
        // Not folded: a line at the limit, and what the user typed.
        let fits = "ü".repeat(FOLD_OVER);
        assert_eq!(pieces(ShellStream::Out, &fits), [Piece::Text(fits.clone())]);
        assert_eq!(pieces(ShellStream::Echo, &long), [Piece::Text(long.clone())]);
    }

    #[test]
    fn the_newest_lines_say_which_are_output_of_the_program() {
        let mut log = ShellLog::default();
        assert!(log.program_lines(3).is_empty());
        log.push(ShellStream::Out, "0\n1\n");
        log.push(ShellStream::Echo, ">>> f()\n");
        log.push(ShellStream::Out, "2 ");
        log.push(ShellStream::Err, "!\n");
        log.push(ShellStream::Out, "3\n");
        let line = |text: &str| Some(text.to_owned());
        assert_eq!(log.program_lines(10), [line("0"), line("1"), None, line("2 !"), line("3"), line("")]);
        assert_eq!(log.program_lines(3), [line("2 !"), line("3"), line("")]);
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
