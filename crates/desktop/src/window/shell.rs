//! The shell: what was printed, traceback places as links, and the line to type into.

use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{Id, Key, Modifiers, RichText, ScrollArea, TextEdit, Ui};
use thonny_app::shell_log::{Piece, pieces};
use thonny_app::{CommandId, RuntimeStatus, ShellStream, editing};

use super::{App, Colors};

/// One stretch of a line of output.
enum Span {
    Text(String, ShellStream),
    Place(String, String, u32),
}

/// The log as lines, so that output printed in parts stays on one line.
fn lines<'a>(chunks: impl Iterator<Item = (ShellStream, &'a str)>) -> Vec<Vec<Span>> {
    let mut lines: Vec<Vec<Span>> = vec![Vec::new()];
    let add = |lines: &mut Vec<Vec<Span>>, span| {
        if let Some(line) = lines.last_mut() {
            line.push(span);
        }
    };
    for (stream, text) in chunks {
        for piece in pieces(stream, text) {
            match piece {
                Piece::Place { text, file, line } => add(&mut lines, Span::Place(text, file, line)),
                Piece::Long { text, characters } => {
                    // Only the beginning: drawing a very long line would stall the window.
                    let start: String = text.chars().take(200).collect();
                    add(&mut lines, Span::Text(format!("{start}… ({characters})"), stream));
                }
                Piece::Text(text) => {
                    for (index, part) in text.split('\n').enumerate() {
                        if index > 0 {
                            lines.push(Vec::new());
                        }
                        if !part.is_empty() {
                            add(&mut lines, Span::Text(part.to_owned(), stream));
                        }
                    }
                }
            }
        }
    }
    // The line break at the end opens no line to show.
    if lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    lines
}

impl App {
    pub(super) fn shell(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.strong(self.text("Shell"));
            if ui.button(self.text(CommandId::ClearShell.caption())).clicked() {
                self.execute(CommandId::ClearShell);
            }
        });
        egui::Panel::bottom("shell-line").show(ui, |ui| self.shell_line(ui));
        let colors = Colors::new(ui.visuals().dark_mode);
        let font = self.mono();
        let mut place = None;
        egui::Frame::new().fill(colors.background).inner_margin(4).show(ui, |ui| {
            ScrollArea::vertical().stick_to_bottom(true).auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                if self.ide.shell.is_trimmed() {
                    ui.label(RichText::new(self.text("(older output was removed)")).color(colors.muted));
                }
                for line in lines(self.ide.shell.chunks().map(|chunk| (chunk.stream, chunk.text.as_str()))) {
                    ui.horizontal_wrapped(|ui| {
                        if line.is_empty() {
                            ui.label(RichText::new(" ").font(font.clone()));
                        }
                        for span in line {
                            match span {
                                Span::Text(text, stream) => {
                                    let text = RichText::new(text).font(font.clone());
                                    ui.label(match stream {
                                        ShellStream::Out => text.color(colors.text),
                                        ShellStream::Err => text.color(colors.error),
                                        ShellStream::Echo => text.color(colors.definition),
                                        ShellStream::System => text.color(colors.muted),
                                    });
                                }
                                Span::Place(text, file, number) => {
                                    // Underlined, so that colour is not the only sign of a link.
                                    let text = RichText::new(text).font(font.clone()).color(colors.error).underline();
                                    if ui.link(text).clicked() {
                                        place = Some((file, number));
                                    }
                                }
                            }
                        }
                    });
                }
            });
        });
        if let Some((file, line)) = place {
            self.show_place(&file, line);
        }
    }

    fn shell_line(&mut self, ui: &mut Ui) {
        let waiting = self.ide.waiting_input;
        let open = waiting || self.ide.status == RuntimeStatus::Idle;
        let id = Id::unique("shell-input");
        let font = self.mono();
        let name = self.text("Shell input");
        let focused = open && ui.memory(|memory| memory.has_focus(id));
        // Enter and the history keys, before the field sees them.
        let mut enter = false;
        if focused {
            let one_line = !self.shell_input.contains('\n');
            let (up, down) = ui.input_mut(|input| {
                let up = one_line && input.consume_key(Modifiers::NONE, Key::ArrowUp);
                (up, one_line && input.consume_key(Modifiers::NONE, Key::ArrowDown))
            });
            if up || down {
                self.history(ui, id, up);
            }
            enter = ui.input(|input| input.key_pressed(Key::Enter));
        }
        let shift = ui.input(|input| input.modifiers.shift);
        let output = ui
            .horizontal_top(|ui| {
                ui.label(RichText::new(if waiting { "input()" } else { ">>>" }).font(font.clone()));
                let mut shown = self.shell_input.as_str();
                let buffer: &mut dyn egui::TextBuffer = if open { &mut self.shell_input } else { &mut shown };
                TextEdit::multiline(buffer)
                    .id(id)
                    .font(font.clone())
                    .code_editor()
                    // Enter is handled here: it runs the entry or adds a line.
                    .return_key(None)
                    .desired_rows(1)
                    .desired_width(f32::INFINITY)
                    .show(ui)
            })
            .inner;
        let field = &output.response.response;
        // For screen readers: the field has no visible caption.
        ui.ctx().accesskit_node_builder(id, |node| node.set_label(name));
        if open && std::mem::take(&mut self.focus_shell) {
            field.request_focus();
        }
        if !enter {
            return;
        }
        if waiting || (!shift && editing::is_complete(&self.shell_input)) {
            let line = std::mem::take(&mut self.shell_input);
            self.history_at = None;
            self.ide.submit(&line);
            self.focus_shell = true;
        } else {
            let at = output.cursor_range.map_or(self.shell_input.chars().count(), |range| range.primary.index.0);
            let at = self.shell_input.char_indices().nth(at).map_or(self.shell_input.len(), |(byte, _)| byte);
            let edit = editing::newline(&self.shell_input, at, at);
            self.shell_input = edit.text;
            let caret = self.shell_input.get(..edit.end).map_or(0, |before| before.chars().count());
            put_caret(ui, id, caret);
        }
    }

    fn history(&mut self, ui: &Ui, id: Id, up: bool) {
        let count = self.ide.history.len();
        self.history_at = match (self.history_at, up) {
            (None, true) => count.checked_sub(1),
            (None, false) => return,
            (Some(at), true) => Some(at.saturating_sub(1)),
            (Some(at), false) => Some(at + 1).filter(|next| *next < count),
        };
        self.shell_input = self.history_at.and_then(|at| self.ide.history.get(at)).cloned().unwrap_or_default();
        put_caret(ui, id, self.shell_input.chars().count());
    }
}

fn put_caret(ui: &Ui, id: Id, at: usize) {
    let mut state = TextEditState::load(ui.ctx(), id).unwrap_or_default();
    state.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(at))));
    state.store(ui.ctx(), id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_printed_in_parts_stays_on_one_line() {
        let chunks = [
            (ShellStream::Out, "a"),
            (ShellStream::Out, "b\n"),
            (ShellStream::Err, "  File \"main.py\", line 2, in f\n\n"),
        ];
        let lines = lines(chunks.into_iter());
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].len(), 2);
        assert!(matches!(&lines[1][1], Span::Place(_, file, 2) if file == "main.py"));
        assert!(lines[2].is_empty());
    }
}
