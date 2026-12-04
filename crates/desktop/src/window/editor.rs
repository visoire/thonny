//! The editor: tabs, find and replace, line numbers with breakpoints, the code with its colours,
//! and what the debugger marks in it.

use std::ops::Range;

use egui::text::{CCursor, CCursorRange, LayoutJob};
use egui::text_edit::{TextEditOutput, TextEditState};
use egui::{
    Align, Align2, Button, Context, Event, FontId, Id, Key, Modifiers, Rect, ScrollArea, Sense, Stroke, StrokeKind,
    TextBuffer, TextEdit, TextFormat, Ui, pos2, vec2,
};
use thonny_app::highlight::{TokenKind, tokens};
use thonny_app::{CommandId, RuntimeStatus, call_view, editing, names, search};
use thonny_debugger::expression_box;
use thonny_debugger::position::byte_offset;
use thonny_protocol::TextRange;

use super::{App, Colors};

/// Find and replace.
#[derive(Default)]
pub(super) struct Find {
    pub needle: String,
    pub replacement: String,
    pub case_sensitive: bool,
    /// The search field takes the keyboard.
    pub focus: bool,
    not_found: bool,
}

#[derive(Clone, Copy)]
enum Search {
    Next,
    Previous,
    Replace,
    ReplaceAll,
    Close,
}

pub(super) fn editor_id(document: u64) -> Id {
    Id::unique(("editor", document))
}

fn characters(text: &str, byte: usize) -> usize {
    text.get(..byte).map_or_else(|| text.chars().count(), |before| before.chars().count())
}

fn bytes(text: &str, character: usize) -> usize {
    text.char_indices().nth(character).map_or(text.len(), |(at, _)| at)
}

fn line_of(text: &str, byte: usize) -> u32 {
    let before = text.get(..byte).unwrap_or(text);
    u32::try_from(before.matches('\n').count()).unwrap_or(u32::MAX - 1) + 1
}

/// The selection of the editor `id`, in bytes of `text`, the caret's end second.
fn selection(ctx: &Context, id: Id, text: &str) -> (usize, usize) {
    let range = TextEditState::load(ctx, id).and_then(|state| state.cursor.char_range());
    range.map_or((0, 0), |range| (bytes(text, range.secondary.index.0), bytes(text, range.primary.index.0)))
}

fn set_selection(ctx: &Context, id: Id, text: &str, anchor: usize, caret: usize) {
    let mut state = TextEditState::load(ctx, id).unwrap_or_default();
    let range = CCursorRange::two(CCursor::new(characters(text, anchor)), CCursor::new(characters(text, caret)));
    state.cursor.set_char_range(Some(range));
    state.store(ctx, id);
}

/// What is painted behind parts of the code; a later mark wins.
type Marks = Vec<(Range<usize>, egui::Color32)>;

fn highlighted(code: &str, marks: &Marks, colors: &Colors, font: &FontId) -> LayoutJob {
    let found = tokens(code);
    let valid = |at: usize| at <= code.len() && code.is_char_boundary(at);
    let mut cuts = vec![0, code.len()];
    cuts.extend(found.iter().flat_map(|token| [token.start, token.end]));
    cuts.extend(marks.iter().flat_map(|(range, _)| [range.start, range.end]));
    cuts.retain(|at| valid(*at));
    cuts.sort_unstable();
    cuts.dedup();
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    for pair in cuts.windows(2) {
        let [start, end] = [pair[0], pair[1]];
        let at = found.partition_point(|token| token.end <= start);
        let kind = found.get(at).filter(|token| token.start <= start).map_or(TokenKind::Plain, |token| token.kind);
        let color = match kind {
            TokenKind::Plain => colors.text,
            TokenKind::Keyword => colors.keyword,
            TokenKind::Builtin => colors.builtin,
            TokenKind::Definition => colors.definition,
            TokenKind::Number => colors.number,
            TokenKind::Text => colors.string,
            TokenKind::Comment => colors.comment,
            TokenKind::Decorator => colors.decorator,
        };
        let mark = marks.iter().rev().find(|(range, _)| range.start <= start && end <= range.end);
        let background = mark.map_or(egui::Color32::TRANSPARENT, |(_, color)| *color);
        let format = TextFormat { font_id: font.clone(), color, background, ..TextFormat::default() };
        job.append(&code[start..end], 0.0, format);
    }
    if code.is_empty() {
        // An empty program still has the height of one line.
        job.append("", 0.0, TextFormat { font_id: font.clone(), color: colors.text, ..TextFormat::default() });
    }
    job
}

/// The bytes of `range` in `code`.
fn span(code: &str, range: &TextRange) -> Option<Range<usize>> {
    let start = byte_offset(code, range.line, range.col)?;
    let end = byte_offset(code, range.end_line, range.end_col)?;
    (start <= end).then_some(start..end)
}

impl App {
    pub(super) fn editor(&mut self, ui: &mut Ui) {
        self.tabs(ui);
        if self.find.is_some() {
            self.find_bar(ui);
        }
        self.code(ui);
    }

    fn tabs(&mut self, ui: &mut Ui) {
        let active = self.ide.documents.active().id;
        let open: Vec<_> = self
            .ide
            .documents
            .all()
            .iter()
            .map(|document| (document.id, document.name(), document.is_modified()))
            .collect();
        let mut select = None;
        let mut close = false;
        ui.horizontal_wrapped(|ui| {
            for (id, name, modified) in open {
                // A mark in the text, so that colour is not the only sign.
                let label = if modified { format!("{name} •") } else { name };
                if ui.selectable_label(id == active, label).clicked() {
                    select = Some(id);
                }
                if id == active {
                    let button = Button::new("×").small();
                    let response = ui.add_enabled(self.enabled(CommandId::CloseFile), button);
                    close |= response.on_hover_text(self.text("Close")).clicked();
                }
            }
        });
        if let Some(id) = select {
            self.ide.documents.select(id);
            self.focus_editor = true;
        }
        if close {
            self.execute(CommandId::CloseFile);
        }
    }

    fn find_bar(&mut self, ui: &mut Ui) {
        let editable = self.ide.status != RuntimeStatus::Debugging;
        let language = self.ide.settings.language;
        let text = |key| thonny_app::tr(language, key);
        let Some(find) = &mut self.find else { return };
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            let label = ui.label(text("Find"));
            let field = ui.add(TextEdit::singleline(&mut find.needle).desired_width(160.0)).labelled_by(label.id);
            if std::mem::take(&mut find.focus) {
                field.request_focus();
            }
            if field.changed() {
                find.not_found = false;
            }
            if field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
                action = Some(Search::Next);
                find.focus = true;
            }
            let label = ui.label(text("Replace with"));
            ui.add(TextEdit::singleline(&mut find.replacement).desired_width(160.0)).labelled_by(label.id);
            ui.checkbox(&mut find.case_sensitive, text("Case sensitive"));
            if ui.button(text("Previous")).clicked() {
                action = Some(Search::Previous);
            }
            if ui.button(text("Next")).clicked() {
                action = Some(Search::Next);
            }
            if ui.add_enabled(editable, Button::new(text("Replace"))).clicked() {
                action = Some(Search::Replace);
            }
            if ui.add_enabled(editable, Button::new(text("Replace all"))).clicked() {
                action = Some(Search::ReplaceAll);
            }
            if ui.button("×").on_hover_text(text("Close")).clicked() {
                action = Some(Search::Close);
            }
            if find.not_found {
                ui.label(text("Not found"));
            }
        });
        // Escape in the bar closes it.
        if ui.input(|input| input.key_pressed(Key::Escape)) {
            action = Some(Search::Close);
        }
        if let Some(action) = action {
            self.search(ui.ctx(), action);
        }
    }

    fn search(&mut self, ctx: &Context, action: Search) {
        if matches!(action, Search::Close) {
            self.find = None;
            self.focus_editor = true;
            return;
        }
        let Some(find) = &mut self.find else { return };
        let document = self.ide.documents.active_mut();
        let id = editor_id(document.id);
        let (anchor, caret) = selection(ctx, id, &document.text);
        let (start, end) = (anchor.min(caret), anchor.max(caret));
        let mut from = (start, end);
        if matches!(action, Search::ReplaceAll) {
            let (text, count) =
                search::replace_all(&document.text, &find.needle, &find.replacement, find.case_sensitive);
            find.not_found = count == 0;
            document.text = text;
            return;
        }
        if matches!(action, Search::Replace) {
            // Only what is selected and is a match.
            let found = search::matches(&document.text, &find.needle, find.case_sensitive);
            if found.contains(&(start..end)) {
                let edit = editing::insert(&document.text, start, end, &find.replacement);
                document.text = edit.text;
                from = (edit.start, edit.start);
            }
        }
        let found = search::matches(&document.text, &find.needle, find.case_sensitive);
        let forward = !matches!(action, Search::Previous);
        let next =
            search::nearest(&found, if forward { from.1 } else { from.0 }, forward).and_then(|index| found.get(index));
        find.not_found = next.is_none();
        if let Some(range) = next {
            self.select = Some((range.start, range.end, false));
        }
    }

    /// Applies a command that works on the editor's cursor and history.
    fn apply_to_editor(&mut self, ctx: &Context, command: CommandId) {
        let document = self.ide.documents.active_mut();
        let id = editor_id(document.id);
        let (anchor, caret) = selection(ctx, id, &document.text);
        let (start, end) = (anchor.min(caret), anchor.max(caret));
        let edit = match command {
            CommandId::Indent => editing::indent(&document.text, start, end),
            CommandId::Dedent => editing::dedent(&document.text, start, end),
            CommandId::ToggleComment => editing::toggle_comment(&document.text, start, end),
            CommandId::SelectAll => {
                set_selection(ctx, id, &document.text, 0, document.text.len());
                self.focus_editor = true;
                return;
            }
            CommandId::Undo | CommandId::Redo => {
                // The editor keeps its own history and acts on its own keys.
                let redo = command == CommandId::Redo;
                let modifiers = if redo { Modifiers::COMMAND | Modifiers::SHIFT } else { Modifiers::COMMAND };
                ctx.memory_mut(|memory| memory.request_focus(id));
                ctx.input_mut(|input| {
                    input.events.push(Event::Key {
                        key: Key::Z,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers,
                    });
                });
                return;
            }
            _ => return,
        };
        document.text = edit.text;
        set_selection(ctx, id, &document.text, edit.start, edit.end);
        self.focus_editor = true;
    }

    /// Tab and Shift+Tab indent. Escape leaves the editor, after which Tab moves on again.
    fn indent_keys(&mut self, ui: &mut Ui, id: Id) {
        if !ui.memory(|memory| memory.has_focus(id)) {
            return;
        }
        let (back, forward) = ui.input_mut(|input| {
            (input.consume_key(Modifiers::SHIFT, Key::Tab), input.consume_key(Modifiers::NONE, Key::Tab))
        });
        if !back && !forward {
            return;
        }
        let document = self.ide.documents.active_mut();
        let (anchor, caret) = selection(ui.ctx(), id, &document.text);
        let (start, end) = (anchor.min(caret), anchor.max(caret));
        let edit = if back {
            editing::dedent(&document.text, start, end)
        } else if document.text.get(start..end).is_some_and(|selected| selected.contains('\n')) {
            editing::indent(&document.text, start, end)
        } else {
            // Spaces up to the next step of four.
            let line = document.text.get(..start).unwrap_or("").rsplit('\n').next().unwrap_or("");
            let width = editing::INDENT.len() - line.chars().count() % editing::INDENT.len();
            editing::insert(&document.text, start, end, &" ".repeat(width))
        };
        document.text = edit.text;
        set_selection(ui.ctx(), id, &document.text, edit.start, edit.end);
    }

    fn code(&mut self, ui: &mut Ui) {
        let debugging = self.ide.status == RuntimeStatus::Debugging;
        let id = editor_id(self.ide.documents.active().id);
        if let Some(command) = self.pending.take() {
            self.apply_to_editor(ui.ctx(), command);
        }
        if !debugging {
            self.indent_keys(ui, id);
        }
        let mut scroll_to = None;
        if let Some((anchor, caret, focus)) = self.select.take() {
            let text = &self.ide.documents.active().text;
            set_selection(ui.ctx(), id, text, anchor, caret);
            scroll_to = Some(line_of(text, caret));
            self.focus_editor |= focus;
        }

        let font = self.mono();
        let colors = Colors::new(ui.visuals().dark_mode);
        let settings = &self.ide.settings;
        let (highlight_names, highlight_locals) = (settings.highlight_names, settings.highlight_locals);
        let document = self.ide.documents.active();
        let document_id = document.id;
        let name = document.name();
        let breakpoints = document.breakpoints.clone();
        let (_, caret) = selection(ui.ctx(), id, &document.text);
        let focused = ui.memory(|memory| memory.has_focus(id));

        let mut marks = Marks::new();
        let mut place = None;
        let mut expression = None;
        if debugging {
            let state = self.ide.debug_state();
            let frame = state.and_then(|state| {
                let chosen = self.viewed.and_then(|id| state.stack.iter().find(|frame| frame.id == id));
                chosen.filter(|frame| frame.filename == name).or_else(|| call_view::editor_frame(&state.stack, &name))
            });
            if let Some(frame) = frame {
                if let Some(range) = span(&document.text, &frame.focus) {
                    marks.push((range, colors.focus));
                }
                place = Some((frame.id, frame.focus));
                expression = expression_box(&document.text, frame);
            }
        } else {
            if highlight_locals {
                marks.extend(names::locals(&document.text).into_iter().map(|range| (range, colors.name)));
            }
            if highlight_names && focused {
                marks.extend(names::references(&document.text, caret).into_iter().map(|range| (range, colors.name)));
            }
        }
        if let Some(find) = &self.find {
            let found = search::matches(&document.text, &find.needle, find.case_sensitive);
            marks.extend(found.into_iter().map(|range| (range, colors.found)));
        }
        // A new step is brought into view once; after that the user may look elsewhere.
        if place.is_some() && place != self.shown_place {
            self.shown_place = place;
            scroll_to = place.map(|(_, focus)| focus.line);
        }

        let enter = focused
            && !debugging
            && ui.input(|input| input.key_pressed(Key::Enter) && !input.modifiers.command && !input.modifiers.ctrl);
        let lines = document.text.split('\n').count().max(1);
        let digit = ui.ctx().fonts_mut(|fonts| fonts.glyph_width(&font, '0'));
        let gutter_width = digit * (lines.to_string().len().max(3) as f32 + 2.5);
        let label = self.text("Program code");
        let mut clicked_line = None;
        let take_focus = std::mem::take(&mut self.focus_editor);
        let text = &mut self.ide.documents.active_mut().text;

        let mut layouter = |ui: &Ui, buffer: &dyn TextBuffer, _wrap: f32| {
            let job = highlighted(buffer.as_str(), &marks, &colors, &font);
            ui.ctx().fonts_mut(|fonts| fonts.layout_job(job))
        };
        let output = ScrollArea::vertical().id_salt(("code", document_id)).auto_shrink(false).show(ui, |ui| {
            let height = ui.available_height();
            ui.horizontal_top(|ui| {
                let (gutter, _) = ui.allocate_exact_size(vec2(gutter_width, 0.0), Sense::hover());
                let output: TextEditOutput = ScrollArea::horizontal()
                    .id_salt(("code-across", document_id))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let size = vec2(ui.available_width(), height);
                        // A `&str` buffer can be read and selected but not changed.
                        let mut shown = text.as_str();
                        let buffer: &mut dyn TextBuffer = if debugging { &mut shown } else { text };
                        let output = TextEdit::multiline(buffer)
                            .id(id)
                            .code_editor()
                            .font(font.clone())
                            .background_color(colors.background)
                            .desired_width(f32::INFINITY)
                            .min_size(size)
                            .layouter(&mut layouter)
                            .show(ui);
                        if let Some(line) = scroll_to
                            && let Some(row) = output.galley.rows.get(line.saturating_sub(1) as usize)
                        {
                            let rect = row.rect().translate(output.galley_pos.to_vec2());
                            ui.scroll_to_rect(rect, Some(Align::Center));
                        }
                        output
                    })
                    .inner;

                // Line numbers and breakpoints, beside the lines as they were laid out.
                let top = output.galley_pos.y;
                let column = Rect::from_x_y_ranges(gutter.x_range(), top..=top + output.galley.rect.height());
                let response = ui.interact(column, id.with("gutter"), Sense::click());
                for (index, row) in output.galley.rows.iter().enumerate() {
                    let rect = row.rect().translate(vec2(0.0, top));
                    if !ui.clip_rect().intersects(Rect::from_x_y_ranges(gutter.x_range(), rect.y_range())) {
                        continue;
                    }
                    let line = u32::try_from(index + 1).unwrap_or(u32::MAX);
                    let at = pos2(gutter.right() - digit * 0.5, rect.center().y);
                    ui.painter().text(at, Align2::RIGHT_CENTER, line, font.clone(), colors.muted);
                    if breakpoints.contains(&line) {
                        let at = pos2(gutter.left() + digit, rect.center().y);
                        ui.painter().circle_filled(at, digit * 0.55, colors.error);
                    }
                    if response.clicked()
                        && response.interact_pointer_pos().is_some_and(|pos| rect.y_range().contains(pos.y))
                    {
                        clicked_line = Some(line);
                    }
                }

                if let Some(expression) = &expression
                    && let Some(range) = span(&output.galley.job.text, &expression.range)
                {
                    let cursor = CCursor::new(characters(&output.galley.job.text, range.start));
                    let under = output.galley.pos_from_cursor(cursor).translate(output.galley_pos.to_vec2());
                    let galley = ui.painter().layout_no_wrap(expression.text(), font.clone(), colors.text);
                    let rect = Rect::from_min_size(under.left_bottom(), galley.size() + vec2(8.0, 4.0));
                    let painter = ui.painter_at(output.text_clip_rect);
                    painter.rect(rect, 3.0, colors.focus, Stroke::new(1.0, colors.text), StrokeKind::Inside);
                    painter.galley(rect.min + vec2(4.0, 2.0), galley, colors.text);
                }
                output
            })
            .inner
        });
        let output = output.inner;
        let field = &output.response.response;
        // For screen readers: the field has no visible caption.
        ui.ctx().accesskit_node_builder(id, |node| node.set_label(label));
        if take_focus {
            field.request_focus();
        }
        let changed = field.changed();

        // Enter keeps the indentation and adds a level after a colon. The field has put in the line
        // break already; it is put in again with the spaces.
        let document = self.ide.documents.active_mut();
        let mut caret = output.cursor_range.map_or_else(
            || selection(ui.ctx(), id, &document.text).1,
            |range| bytes(&document.text, range.primary.index.0),
        );
        if enter
            && changed
            && let Some(before) = caret.checked_sub(1)
            && document.text.as_bytes().get(before) == Some(&b'\n')
        {
            let mut without = document.text.clone();
            without.remove(before);
            let edit = editing::newline(&without, before, before);
            document.text = edit.text;
            caret = edit.end;
            set_selection(ui.ctx(), id, &document.text, caret, caret);
        }
        self.caret_line = line_of(&document.text, caret);
        if let Some(line) = clicked_line {
            self.ide.toggle_breakpoint(line);
        }
    }
}
