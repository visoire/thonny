//! The questions the app asks. Escape closes each of them without doing anything.

use std::path::PathBuf;

use craft_ui::runtime::windows::{WindowAction, WindowHost};
use egui::{Context, Id, Key, Modal, ScrollArea, TextEdit, Ui, ViewportId};
use thonny_app::search;
use thonny_protocol::DebugMode;

use crate::picker::{Chosen, Picker, with_python_ending};

use super::App;

/// What follows once a new program has its name.
#[derive(Clone, Copy)]
pub(super) enum After {
    Nothing,
    Run(Option<DebugMode>),
}

pub(super) enum Dialog {
    /// Choosing a file to open, or with `save` a name to save to.
    File {
        picker: Picker,
        save: Option<After>,
        /// An existing file that the user has yet to agree to replace.
        replace: Option<PathBuf>,
        fresh: bool,
    },
    GoToLine {
        typed: String,
        fresh: bool,
    },
    CloseFile,
    Quit,
    About,
}

impl Dialog {
    pub fn open(picker: Picker) -> Self {
        Self::File { picker, save: None, replace: None, fresh: true }
    }

    pub fn save_as(picker: Picker, then: After) -> Self {
        Self::File { picker, save: Some(then), replace: None, fresh: true }
    }

    pub fn go_to_line() -> Self {
        Self::GoToLine { typed: String::new(), fresh: true }
    }
}

/// What an answer leads to, once the dialog is gone.
enum Then {
    Stay,
    Close,
    Open(PathBuf),
    Save(PathBuf, After),
    Line(u32),
    CloseFile,
    Quit,
}

/// A one-line field that has the keyboard when the dialog appears. `true` on Enter.
fn field(ui: &mut Ui, label: &str, text: &mut String, fresh: &mut bool) -> bool {
    let label = ui.label(label);
    let response = ui.add(TextEdit::singleline(text).desired_width(f32::INFINITY)).labelled_by(label.id);
    if std::mem::take(fresh) {
        response.request_focus();
    }
    response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter))
}

impl App {
    pub(super) fn dialogs(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.dialog.take() else { return };
        let mut then = Then::Stay;
        let modal = Modal::new(Id::unique("dialog")).show(ctx, |ui| {
            ui.set_width(420.0);
            then = self.dialog_body(ui, &mut dialog);
        });
        if modal.should_close() {
            then = Then::Close;
        }
        match then {
            Then::Stay => self.dialog = Some(dialog),
            Then::Close => {}
            Then::Open(path) => match self.ide.documents.open_file(&path) {
                Ok(()) => self.focus_editor = true,
                Err(problem) => self.ide.report_problem(&path.display().to_string(), &problem),
            },
            Then::Save(path, after) => match self.ide.documents.save(Some(&path)) {
                Ok(()) => {
                    self.focus_editor = true;
                    if let After::Run(debug) = after {
                        self.run_program(debug);
                    }
                }
                Err(problem) => self.ide.report_problem(&path.display().to_string(), &problem),
            },
            Then::Line(line) => {
                let start = search::line_start(&self.ide.documents.active().text, line);
                self.select = Some((start, start, true));
            }
            Then::CloseFile => self.ide.documents.close(),
            Then::Quit => {
                self.quit = true;
                WindowHost::of(ctx).act(ViewportId::ROOT, WindowAction::Close);
            }
        }
    }

    fn dialog_body(&self, ui: &mut Ui, dialog: &mut Dialog) -> Then {
        let mut then = Then::Stay;
        match dialog {
            Dialog::File { picker, save, replace, fresh } => {
                return self.file_dialog(ui, picker, *save, replace, fresh);
            }
            Dialog::GoToLine { typed, fresh } => {
                let enter = field(ui, self.text("Line number"), typed, fresh);
                ui.horizontal(|ui| {
                    let ok = ui.button("OK").clicked() || enter;
                    if ok && let Ok(line) = typed.trim().parse() {
                        then = Then::Line(line);
                    }
                    if ui.button(self.text("Cancel")).clicked() {
                        then = Then::Close;
                    }
                });
            }
            Dialog::CloseFile => {
                ui.label(self.text("Close this file? Its unsaved changes are lost."));
                ui.horizontal(|ui| {
                    if ui.button(self.text("Cancel")).clicked() {
                        then = Then::Close;
                    }
                    if ui.button(self.text("Close")).clicked() {
                        then = Then::CloseFile;
                    }
                });
            }
            Dialog::Quit => {
                ui.label(self.text("Unsaved changes are lost. Quit anyway?"));
                ui.horizontal(|ui| {
                    if ui.button(self.text("Cancel")).clicked() {
                        then = Then::Close;
                    }
                    if ui.button(self.text("Quit")).clicked() {
                        then = Then::Quit;
                    }
                });
            }
            Dialog::About => {
                ui.heading("Thonny (pre-alpha)");
                ui.label(env!("CARGO_PKG_VERSION"));
                ui.label(self.text("Pre-alpha, partly usable · not a 1:1 copy of Thonny"));
                ui.label(self.text("An independent re-implementation, not made or endorsed by the Thonny project."));
                ui.label(self.text("Licence MIT or Apache-2.0. Parts are ported from Thonny (MIT)."));
                if let Some(version) = self.ide.python_version() {
                    ui.label(format!("Python {version}"));
                }
                ui.hyperlink("https://github.com/visoire/thonny");
                if ui.button("OK").clicked() {
                    then = Then::Close;
                }
            }
        }
        then
    }

    fn file_dialog(
        &self,
        ui: &mut Ui,
        picker: &mut Picker,
        save: Option<After>,
        replace: &mut Option<PathBuf>,
        fresh: &mut bool,
    ) -> Then {
        let mut then = Then::Stay;
        let command = if save.is_some() { "Save as" } else { "Open" };
        ui.heading(self.text(command));
        ui.label(picker.folder().display().to_string());
        if ui.button(self.text("Parent folder")).clicked() {
            picker.up();
        }
        if let Some(error) = picker.error() {
            ui.label(error);
        }
        let mut entered = None;
        let mut confirmed = false;
        ScrollArea::vertical().max_height(260.0).auto_shrink([false, false]).show(ui, |ui| {
            let mut chosen = None;
            for entry in picker.entries() {
                // The slash marks folders without relying on colour or pictures.
                let label = if entry.is_folder { format!("{}/", entry.name) } else { entry.name.clone() };
                let response = ui.selectable_label(picker.name == entry.name, label);
                if response.clicked() {
                    if entry.is_folder {
                        entered = Some(picker.folder().join(&entry.name));
                    } else {
                        chosen = Some(entry.name.clone());
                    }
                }
                confirmed |= response.double_clicked() && !entry.is_folder;
            }
            if let Some(name) = chosen {
                picker.name = name;
                *replace = None;
            }
        });
        if let Some(folder) = entered {
            picker.enter(&folder);
        }
        confirmed |= field(ui, self.text("File name"), &mut picker.name, fresh);
        if replace.is_some() {
            ui.label(self.text("A file with this name exists. Replace it?"));
        }
        ui.horizontal(|ui| {
            let ok = if replace.is_some() { self.text("Replace") } else { self.text(command) };
            confirmed |= ui.button(ok).clicked();
            if ui.button(self.text("Cancel")).clicked() {
                then = Then::Close;
            }
        });
        if !confirmed {
            return then;
        }
        match picker.choose() {
            Chosen::Folder => *fresh = true,
            Chosen::Nothing => {}
            Chosen::File(path) => match save {
                None => then = Then::Open(path),
                Some(after) => {
                    let path = with_python_ending(path);
                    let own = self.ide.documents.active().path.as_ref() == Some(&path);
                    // A file of another name or place is replaced only after asking.
                    if path.exists() && !own && replace.as_ref() != Some(&path) {
                        *replace = Some(path);
                        *fresh = true;
                    } else {
                        then = Then::Save(path, after);
                    }
                }
            },
        }
        then
    }
}
