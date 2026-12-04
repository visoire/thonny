//! The panels beside the editor: variables, outline, stack and assistant.

use egui::{RichText, ScrollArea, Ui};
use thonny_app::{PanelId, assist, outline, search, tr};
use thonny_protocol::{ExceptionInfo, SourceFile, Variable};

use super::App;

/// Longer values are cut in the table and shown whole on hover.
const SHOWN: usize = 80;

fn shortened(text: &str) -> String {
    match text.char_indices().nth(SHOWN) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_owned(),
    }
}

impl App {
    pub(super) fn side(&mut self, ui: &mut Ui, panels: &[PanelId]) {
        ScrollArea::vertical().id_salt("side").auto_shrink(false).show(ui, |ui| {
            for (index, panel) in panels.iter().enumerate() {
                if index > 0 {
                    ui.separator();
                }
                ui.heading(self.text(panel.title()));
                match panel {
                    PanelId::Variables => self.variables(ui),
                    PanelId::Outline => self.outline(ui),
                    PanelId::Stack => self.stack(ui),
                    PanelId::Assistant => self.assistant(ui),
                    _ => {
                        ui.label(self.text("Not in the desktop app yet"));
                    }
                }
            }
        });
    }

    fn variables(&self, ui: &mut Ui) {
        // While debugging: of the chosen call, else of the running one.
        let frame = self.ide.debug_state().and_then(|state| {
            let chosen = self.viewed.and_then(|id| state.stack.iter().find(|frame| frame.id == id));
            chosen.or_else(|| state.top())
        });
        let variables: &[Variable] = match frame {
            Some(frame) => match &frame.locals {
                Some(locals) => {
                    ui.strong(self.text("Local variables"));
                    locals
                }
                None => &frame.globals,
            },
            None => &self.ide.globals,
        };
        if variables.is_empty() {
            self.note(ui, "No variables yet");
            return;
        }
        egui::Grid::new("variables").num_columns(2).striped(true).show(ui, |ui| {
            ui.strong(self.text("Name"));
            ui.strong(self.text("Value"));
            ui.end_row();
            for variable in variables {
                ui.label(RichText::new(&variable.name).monospace());
                let value = ui.label(RichText::new(shortened(&variable.value.repr)).monospace());
                value.on_hover_text(format!("{}\n{}", variable.value.type_name, variable.value.repr));
                ui.end_row();
            }
        });
    }

    fn outline(&mut self, ui: &mut Ui) {
        let mut line = None;
        for definition in outline::outline(&self.ide.documents.active().text) {
            ui.horizontal(|ui| {
                ui.add_space(definition.depth as f32 * 16.0);
                let kind = if definition.is_class { "class" } else { "def" };
                if ui.button(format!("{kind} {}", definition.name)).clicked() {
                    line = Some(definition.line);
                }
            });
        }
        if let Some(line) = line {
            let start = search::line_start(&self.ide.documents.active().text, line);
            self.select = Some((start, start, true));
        }
    }

    fn stack(&mut self, ui: &mut Ui) {
        let Some(state) = self.ide.debug_state() else {
            self.note(ui, "No call is active");
            return;
        };
        let current = self.viewed.or_else(|| state.top().map(|frame| frame.id));
        let mut chosen = None;
        // The active call first.
        for frame in state.stack.iter().rev() {
            let label = format!("{} — {}:{}", frame.code_name, frame.filename, frame.focus.line);
            if ui.selectable_label(current == Some(frame.id), label).clicked() {
                chosen = Some((frame.id, frame.filename.clone()));
            }
        }
        if let Some((id, file)) = chosen {
            self.viewed = Some(id);
            // The editor marks the chosen call's place and brings it into view.
            self.shown_place = None;
            self.ide.show_file(&file);
        }
    }

    fn assistant(&mut self, ui: &mut Ui) {
        let from_debugger = self.ide.debug_state().and_then(|state| state.exception.as_ref());
        let error = from_debugger.or(self.ide.exception.as_ref()).cloned();
        if let Some(error) = error {
            self.error_report(ui, &error);
        } else if self.ide.warnings.is_none() {
            self.note(ui, "No errors");
        }
        self.warnings(ui);
    }

    /// What reading the program found before it ran, with the line each is on.
    fn warnings(&mut self, ui: &mut Ui) {
        let Some((file, found)) = self.ide.warnings.clone() else { return };
        ui.label(RichText::new(self.text("Warnings")).strong());
        for warning in found {
            if ui.link(format!("{file}:{}", warning.line)).clicked() {
                self.show_place(&file, warning.line);
            }
            // The keys come from Python, so they are not `'static` as `text` wants them.
            let text = tr(self.ide.settings.language, &warning.key);
            ui.label(match &warning.subject {
                Some(subject) => text.replace("{}", subject),
                None => text.to_owned(),
            });
        }
    }

    fn error_report(&mut self, ui: &mut Ui, error: &ExceptionInfo) {
        ui.label(RichText::new(format!("{}: {}", error.type_name, error.message)).strong());
        if let (Some(file), Some(line)) = (&error.filename, error.line)
            && ui.link(format!("{file}:{line}")).clicked()
        {
            self.show_place(file, line);
        }
        let files: Vec<_> = self
            .ide
            .documents
            .all()
            .iter()
            .map(|document| SourceFile::text(document.name(), document.text.clone()))
            .collect();
        let hints = assist::explain(&error.type_name, &error.message, &files);
        if hints.is_empty() {
            ui.label(self.text("There is no explanation for this error yet."));
        }
        for hint in hints {
            let text = self.text(hint.key);
            ui.label(match &hint.subject {
                Some(subject) => text.replace("{}", subject),
                None => text.to_owned(),
            });
        }
    }
}
