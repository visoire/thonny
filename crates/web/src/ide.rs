//! The page's state and the one place where commands are carried out.

use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

use leptos::ev;
use leptos::html;
use leptos::prelude::*;
use thonny_app::drawing::Drawing;
use thonny_app::editing::{self, Edit};
use thonny_app::search;
use thonny_app::zip;
use thonny_app::{
    CommandId, LayoutClass, PanelId, Platform, RuntimeStatus, Settings, ShellLog, ShellStream, Status, Workspace, tr,
};
use thonny_debugger::position::{byte_offset_of_utf16, utf16_offset};
use thonny_debugger::{Breakpoints, Debugger, Effect as DebugEffect, StepCommand};
use thonny_protocol::{Command, DebugMode, DebugState, Draw, Event, ExceptionInfo, SourceFile, Variable};
use wasm_bindgen::JsCast;

use crate::browser;
use crate::runtime::{Message, Runtime};

const FILES_KEY: &str = "thonny.files";
/// Where unreadable stored files are set aside, so that nothing is overwritten unread.
const BROKEN_KEY: &str = "thonny.files.broken";
/// The single program of version 0.1.0-alpha.2 and earlier.
const OLD_CODE_KEY: &str = "thonny.code";
const OLD_NAME_KEY: &str = "thonny.filename";
const SETTINGS_KEY: &str = "thonny.settings";
/// Larger files would freeze the plain text editor.
pub const MAX_FILE_BYTES: f64 = 1_000_000.0;
/// Output is drawn at most this often, so a printing loop leaves time for the Stop button.
const REDRAW_AFTER: Duration = Duration::from_millis(30);
/// A program that was asked to end and has not by then gets a new Python instead.
const STOP_WAIT: Duration = Duration::from_secs(2);

/// How far a Stop that keeps the loaded Python has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stopping {
    /// The program is computing and is told to end when it next waits for the page.
    ToTell,
    /// It has been told to end.
    Told,
    /// It has ended, and Python is forgetting what it defined.
    Namespace,
}

/// What of the debugger the panels draw.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DebugView {
    pub state: Option<DebugState>,
    pub in_past: bool,
    pub can_step: bool,
    pub can_step_back: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Editor,
    Shell,
}

/// Where the caret and the view were in a file when another one was chosen.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub start: u32,
    pub end: u32,
    pub left: i32,
    pub top: i32,
}

/// The find bar. It lives here so that it stays while files change under it.
#[derive(Clone, Copy)]
pub struct Search {
    pub open: RwSignal<bool>,
    pub needle: RwSignal<String>,
    pub replacement: RwSignal<String>,
    pub case_sensitive: RwSignal<bool>,
    /// The match that is marked: its file and byte range.
    pub current: RwSignal<Option<(u64, usize, usize)>>,
    pub field: NodeRef<html::Input>,
}

#[derive(Clone, Copy)]
pub struct Ide {
    pub search: Search,
    pub platform: Platform,
    pub settings: RwSignal<Settings>,
    pub workspace: RwSignal<Workspace>,
    /// The file in the editor: its identity, text, name and breakpoints.
    pub active_file: Memo<u64>,
    pub code: Memo<String>,
    pub filename: Memo<String>,
    pub breakpoints: Memo<BTreeSet<u32>>,
    pub shell: RwSignal<ShellLog>,
    /// The browser refused to keep the program.
    pub not_stored: RwSignal<bool>,
    /// Another tab of the app stored different files. This one stops storing until the user chooses.
    pub changed_elsewhere: RwSignal<bool>,
    /// The page is about to be reloaded to take the other tab's files.
    giving_up: StoredValue<bool>,
    pub status: RwSignal<RuntimeStatus>,
    pub waiting_input: RwSignal<bool>,
    pub debug: RwSignal<DebugView>,
    pub globals: RwSignal<Vec<Variable>>,
    pub exception: RwSignal<Option<ExceptionInfo>>,
    /// Turtle graphics, and whether there is anything of it to show.
    pub drawing: RwSignal<Drawing>,
    pub drawn: RwSignal<bool>,
    /// Why something is not possible; the text is a translation key.
    pub notice: RwSignal<Option<&'static str>>,
    pub tab: RwSignal<PanelId>,
    pub layout: RwSignal<LayoutClass>,
    pub focus: RwSignal<Focus>,
    pub editor: NodeRef<html::Textarea>,
    pub shell_input: NodeRef<html::Textarea>,
    pub file_input: NodeRef<html::Input>,
    pub about: NodeRef<html::Dialog>,
    places: StoredValue<HashMap<u64, Place>>,
    /// What Python was given last, to tell its changes from the user's.
    sent: StoredValue<Vec<SourceFile>>,

    redraw_pending: StoredValue<bool>,
    repaint_pending: StoredValue<bool>,
    debugger: StoredValue<Option<Debugger>>,
    stopping: StoredValue<Option<Stopping>>,
    /// Counts the stops asked for, so that a late timeout knows whether it is still meant.
    stops: StoredValue<u32>,
    runtime: StoredValue<Option<Runtime>, LocalStorage>,
}

impl Ide {
    pub fn new() -> Self {
        let settings = browser::load(SETTINGS_KEY).map(|text| Settings::from_json(&text)).unwrap_or_default();
        let (stored, unreadable) = load_workspace();
        let workspace = RwSignal::new(stored);
        let ide = Self {
            search: Search {
                open: RwSignal::new(false),
                needle: RwSignal::new(String::new()),
                replacement: RwSignal::new(String::new()),
                case_sensitive: RwSignal::new(false),
                current: RwSignal::new(None),
                field: NodeRef::new(),
            },
            platform: browser::platform(),
            settings: RwSignal::new(settings),
            workspace,
            active_file: Memo::new(move |_| workspace.with(|files| files.active().id)),
            code: Memo::new(move |_| workspace.with(|files| files.active().text.clone())),
            filename: Memo::new(move |_| workspace.with(|files| files.active().name.clone())),
            breakpoints: Memo::new(move |_| workspace.with(|files| files.active().breakpoints.clone())),
            shell: RwSignal::new(ShellLog::default()),
            not_stored: RwSignal::new(false),
            changed_elsewhere: RwSignal::new(false),
            giving_up: StoredValue::new(false),
            status: RwSignal::new(RuntimeStatus::Loading),
            waiting_input: RwSignal::new(false),
            debug: RwSignal::new(DebugView::default()),
            globals: RwSignal::new(Vec::new()),
            exception: RwSignal::new(None),
            drawing: RwSignal::new(Drawing::default()),
            drawn: RwSignal::new(false),
            notice: RwSignal::new(None),
            tab: RwSignal::new(PanelId::Shell),
            layout: RwSignal::new(LayoutClass::Wide),
            focus: RwSignal::new(Focus::Editor),
            editor: NodeRef::new(),
            shell_input: NodeRef::new(),
            file_input: NodeRef::new(),
            about: NodeRef::new(),
            places: StoredValue::new(HashMap::new()),
            sent: StoredValue::new(Vec::new()),
            redraw_pending: StoredValue::new(false),
            repaint_pending: StoredValue::new(false),
            debugger: StoredValue::new(None),
            stopping: StoredValue::new(None),
            stops: StoredValue::new(0),
            runtime: StoredValue::new_local(None),
        };

        Effect::new(move |_| {
            let json = ide.workspace.with(Workspace::to_json);
            if ide.changed_elsewhere.get() {
                return;
            }
            let refused = !browser::store(FILES_KEY, &json);
            if ide.not_stored.get_untracked() != refused {
                ide.not_stored.set(refused);
            }
        });
        // The browser tells a page what other tabs of the same app store.
        let other_tab = window_event_listener(ev::storage, move |event| {
            if event.key().as_deref() != Some(FILES_KEY) {
                return;
            }
            let theirs = event.new_value().and_then(|text| Workspace::from_json(&text));
            if theirs.is_none_or(|theirs| !ide.workspace.with_untracked(|ours| ours.same_files(&theirs))) {
                ide.changed_elsewhere.set(true);
            }
        });
        on_cleanup(move || other_tab.remove());
        // Leaving the page would lose the program when the browser does not keep it.
        let leaving = window_event_listener(ev::beforeunload, move |event| {
            let only_here = ide.changed_elsewhere.get_untracked()
                && !ide.giving_up.get_value()
                && browser::load(FILES_KEY)
                    .and_then(|text| Workspace::from_json(&text))
                    .is_none_or(|stored| !ide.workspace.with_untracked(|ours| ours.same_files(&stored)));
            if ide.not_stored.get_untracked() || only_here {
                event.prevent_default();
                event.set_return_value("unsaved");
            }
        });
        on_cleanup(move || leaving.remove());

        Effect::new(move |_| {
            ide.settings.with(|settings| browser::store(SETTINGS_KEY, &settings.to_json()));
        });
        browser::watch_viewport(move |width| {
            let class = LayoutClass::for_width(width);
            if ide.layout.get_untracked() != class {
                ide.layout.set(class);
            }
        });
        ide.start_runtime();
        if unreadable {
            ide.report("The stored files could not be read. A copy was set aside.");
        }
        ide
    }

    /// Shows what the other tab stored, in place of what this one holds.
    pub fn load_other_files(self) {
        self.giving_up.set_value(true);
        if window().location().reload().is_err() {
            self.giving_up.set_value(false);
        }
    }

    /// Stores this tab's files over the other's, which is then told in turn.
    pub fn keep_these_files(self) {
        self.changed_elsewhere.set(false);
    }

    pub fn text(self, key: &'static str) -> String {
        tr(self.settings.with(|settings| settings.language), key).to_owned()
    }

    /// What command enablement depends on. Reading it tracks.
    pub fn command_status(self) -> Status {
        let waiting = self.waiting_input.get();
        self.debug.with(|debug| Status {
            runtime: self.status.get(),
            can_step: debug.can_step && !waiting,
            can_step_back: debug.can_step_back && !waiting,
        })
    }

    pub fn execute(self, command: CommandId) {
        use CommandId as C;
        if !command.is_enabled(untrack(|| self.command_status())) {
            return;
        }
        let mut changed = false;
        self.settings.update(|settings| changed = settings.apply(command));
        if changed {
            return;
        }
        match command {
            C::NewFile => self.new_file(),
            C::OpenFile => {
                if let Some(input) = self.file_input.get_untracked() {
                    input.click();
                }
            }
            C::SaveFile => self.save_file(),
            C::SaveAs => self.save_as(),
            C::DownloadAll => self.download_all(),
            C::RenameFile => {
                self.rename_file();
            }
            C::CloseFile => self.close_file(self.active_file.get_untracked()),
            C::ToggleComment => self.edit(editing::toggle_comment),
            C::Indent => self.edit(editing::indent),
            C::Dedent => self.edit(editing::dedent),
            C::Undo => self.history("undo"),
            C::Redo => self.history("redo"),
            C::SelectAll => {
                if let Some(area) = self.editor.get_untracked() {
                    let _ = area.focus();
                    area.select();
                }
            }
            C::Find => self.open_search(),
            C::GoToLine => self.ask_for_line(),
            C::Run => self.start_program(false),
            C::DebugNicer => self.start_program(true),
            C::StepOver => self.step(StepCommand::StepOver),
            C::StepInto => self.step(StepCommand::StepInto),
            C::StepOut => self.step(StepCommand::StepOut),
            C::Resume => self.step(StepCommand::Resume),
            C::StepBack => self.step(StepCommand::StepBack),
            C::RunToCursor => {
                if let Some(line) = self.cursor_line() {
                    let file = self.filename.get_untracked();
                    self.advance_debugger(|debugger| debugger.run_to_cursor(&file, line));
                }
            }
            C::StopRestart => self.stop(),
            C::Interrupt => self.interrupt(),
            C::SendEof => {
                if self.waiting_input.get_untracked() {
                    self.answer(&Command::Eof);
                    self.waiting_input.set(false);
                }
            }
            C::ClearShell => self.shell.update(ShellLog::clear),
            C::About => {
                if let Some(dialog) = self.about.get_untracked()
                    && !dialog.open()
                    && dialog.show_modal().is_ok()
                {
                    dialog.set_scroll_top(0);
                }
            }
            // Handled by `Settings::apply` or never enabled.
            C::DebugFaster
            | C::ToggleOutline
            | C::ToggleVariables
            | C::ToggleStack
            | C::ToggleAssistant
            | C::SimpleMode
            | C::RegularMode
            | C::CycleTheme
            | C::IncreaseFont
            | C::DecreaseFont => {}
        }
    }

    /// A line from the shell's input field: input for the program, or Python for the prompt.
    pub fn submit_shell(self, text: String) {
        if self.waiting_input.get_untracked() {
            self.append(ShellStream::Echo, &format!("{text}\n"));
            self.answer(&Command::Input { text });
            self.waiting_input.set(false);
        } else if self.status.get_untracked() == RuntimeStatus::Idle && !text.trim().is_empty() {
            let shown = text.trim_end().replace('\n', "\n... ");
            self.append(ShellStream::Echo, &format!(">>> {shown}\n"));
            self.status.set(RuntimeStatus::Running);
            let files = self.send_files();
            self.send(&Command::Shell { source: text, files });
        }
    }

    fn interrupt(self) {
        // A program waiting for input is asleep and hears only an answer.
        if self.waiting_input.get_untracked() {
            self.answer(&Command::Interrupt);
            self.waiting_input.set(false);
            return;
        }
        let sent = self.runtime.with_value(|runtime| runtime.as_ref().map(Runtime::interrupt));
        if let Some(Err(_)) = sent {
            self.notice.set(Some("input() and debugging need cross-origin isolation. Reload the page once."));
        }
    }

    fn send_files(self) -> Vec<SourceFile> {
        let files = self.workspace.with_untracked(Workspace::sources);
        self.sent.set_value(files.clone());
        files
    }

    pub fn toggle_breakpoint(self, line: u32) {
        self.workspace.update(|files| files.toggle_breakpoint(line));
        let breakpoints = self.current_breakpoints();
        self.debugger.update_value(|debugger| {
            if let Some(debugger) = debugger {
                debugger.set_breakpoints(breakpoints);
            }
        });
    }

    /// Types `symbol` where the user last typed.
    pub fn type_symbol(self, symbol: &str) {
        let text = if symbol == "Tab" { editing::INDENT } else { symbol };
        match self.focus.get_untracked() {
            Focus::Editor if symbol == "Tab" => self.edit(editing::indent),
            Focus::Editor => self.insert_in_editor(text),
            Focus::Shell => {
                if let Some(input) = self.shell_input.get_untracked() {
                    let _ = input.focus();
                    insert_at_caret(text);
                }
            }
        }
    }

    pub fn insert_in_editor(self, insert: &str) {
        let insert = insert.to_owned();
        self.edit(move |code, start, end| editing::insert(code, start, end, &insert));
    }

    /// Applies a text rule to the editor's selection, keeping the browser's undo history.
    pub fn edit(self, rule: impl FnOnce(&str, usize, usize) -> Edit) {
        let Some(area) = self.editor.get_untracked() else { return };
        if area.read_only() {
            return;
        }
        let before = area.value();
        let selection = |units: Result<Option<u32>, wasm_bindgen::JsValue>| {
            byte_offset_of_utf16(&before, units.ok().flatten().unwrap_or(0) as usize)
        };
        let edit = rule(&before, selection(area.selection_start()), selection(area.selection_end()));
        let _ = area.focus();
        replace_changed(&area, &before, &edit.text);
        let start = utf16_offset(&edit.text, edit.start) as u32;
        let end = utf16_offset(&edit.text, edit.end) as u32;
        let _ = area.set_selection_range(start, end);
        self.set_code(area.value());
    }

    /// Undo and redo are the text area's own.
    fn history(self, command: &str) {
        if let Some(area) = self.editor.get_untracked() {
            let _ = area.focus();
            run_editing_command(command, "");
            self.set_code(area.value());
        }
    }

    fn open_search(self) {
        // What is selected is usually what is looked for.
        if let Some(area) = self.editor.get_untracked() {
            let code = area.value();
            let at = |units: Result<Option<u32>, wasm_bindgen::JsValue>| {
                byte_offset_of_utf16(&code, units.ok().flatten().unwrap_or(0) as usize)
            };
            let (start, end) = (at(area.selection_start()), at(area.selection_end()));
            if start < end && !code[start..end].contains('\n') {
                self.search.needle.set(code[start..end].to_owned());
            }
        }
        self.search.open.set(true);
        // The field appears with the next frame.
        request_animation_frame(move || {
            if let Some(Some(field)) = self.search.field.try_get_untracked() {
                let _ = field.focus();
                field.select();
            }
        });
    }

    pub fn close_search(self) {
        let found = self.search.current.get_untracked();
        self.search.open.set(false);
        self.search.current.set(None);
        if let Some((file, start, end)) = found
            && file == self.active_file.get_untracked()
        {
            self.select_range(start, end);
        } else if let Some(area) = self.editor.get_untracked() {
            let _ = area.focus();
        }
    }

    fn found(self) -> Vec<std::ops::Range<usize>> {
        let needle = self.search.needle.get_untracked();
        let case_sensitive = self.search.case_sensitive.get_untracked();
        self.code.with_untracked(|code| search::matches(code, &needle, case_sensitive))
    }

    /// Marks the next match, or the one before.
    pub fn find(self, forward: bool) {
        let file = self.active_file.get_untracked();
        let from = match self.search.current.get_untracked() {
            Some((marked, start, end)) if marked == file => {
                if forward {
                    end
                } else {
                    start
                }
            }
            _ => self.caret().unwrap_or(0),
        };
        let found = self.found();
        let current = search::nearest(&found, from, forward).map(|at| (file, found[at].start, found[at].end));
        self.search.current.set(current);
    }

    /// Replaces the marked match and goes to the next one.
    pub fn replace(self) {
        let file = self.active_file.get_untracked();
        let marked = self.search.current.get_untracked();
        let still_there = marked.is_some_and(|(of, start, end)| of == file && self.found().contains(&(start..end)));
        let Some((_, start, end)) = marked.filter(|_| still_there) else {
            self.find(true);
            return;
        };
        let replacement = self.search.replacement.get_untracked();
        self.edit(move |code, _, _| editing::insert(code, start, end, &replacement));
        let after = start + self.search.replacement.with_untracked(String::len);
        self.search.current.set(Some((file, after, after)));
        self.find(true);
    }

    pub fn replace_all(self) {
        let needle = self.search.needle.get_untracked();
        let replacement = self.search.replacement.get_untracked();
        let case_sensitive = self.search.case_sensitive.get_untracked();
        self.edit(move |code, _, _| {
            let (text, _) = search::replace_all(code, &needle, &replacement, case_sensitive);
            Edit { text, start: 0, end: 0 }
        });
        self.search.current.set(None);
    }

    fn caret(self) -> Option<usize> {
        let area = self.editor.get_untracked()?;
        Some(byte_offset_of_utf16(&area.value(), area.selection_start().ok()?? as usize))
    }

    /// Selects a byte range of the file in the editor and brings it into view.
    fn select_range(self, start: usize, end: usize) {
        let Some(area) = self.editor.get_untracked() else { return };
        let code = area.value();
        let _ = area.focus();
        let _ = area.set_selection_range(utf16_offset(&code, start) as u32, utf16_offset(&code, end) as u32);
        // With more lines than fit, the scroll height is that of all lines.
        if area.scroll_height() > area.client_height() {
            let line = code[..start].matches('\n').count() as f64;
            let height = f64::from(area.scroll_height()) / (code.matches('\n').count() + 1) as f64;
            let top = line * height - f64::from(area.client_height()) / 2.0;
            area.set_scroll_top(top.max(0.0) as i32);
        }
    }

    fn ask_for_line(self) {
        let Some(answer) = browser::prompt(&untrack(|| self.text("Line number")), "") else { return };
        if let Ok(line) = answer.trim().parse::<u32>() {
            let start = self.code.with_untracked(|code| search::line_start(code, line));
            self.select_range(start, start);
        }
    }

    /// Shows a line of an open file, as named by an error.
    pub fn go_to(self, name: &str, line: u32) {
        let Some(id) = self.file_named(name) else { return };
        let show = move || {
            let start = self.code.with_untracked(|code| search::line_start(code, line));
            self.select_range(start, start);
        };
        // At once for the file on screen: a tablet opens its keyboard only for focus given in the tap.
        if self.active_file.get_untracked() == id {
            show();
            return;
        }
        self.select_file(id);
        // Another file means another text area, which appears with the next frame.
        request_animation_frame(move || request_animation_frame(show));
    }

    pub fn set_code(self, text: String) {
        self.workspace.update(|files| files.set_text(text));
    }

    /// Remembers caret and view of the file on screen before another one takes its place.
    fn remember_place(self) {
        let Some(area) = self.editor.get_untracked() else { return };
        let at = |units: Result<Option<u32>, wasm_bindgen::JsValue>| units.ok().flatten().unwrap_or(0);
        let place = Place {
            start: at(area.selection_start()),
            end: at(area.selection_end()),
            left: area.scroll_left(),
            top: area.scroll_top(),
        };
        let file = self.active_file.get_untracked();
        self.places.update_value(|places| {
            places.insert(file, place);
        });
    }

    /// Where the file in the editor was left.
    pub fn place(self) -> Option<Place> {
        let file = self.active_file.get_untracked();
        self.places.with_value(|places| places.get(&file).copied())
    }

    pub fn select_file(self, id: u64) {
        if self.active_file.get_untracked() != id {
            self.remember_place();
            self.workspace.update(|files| files.select(id));
        }
    }

    /// Shows a file from the device, after asking if that would lose work.
    pub fn open_file(self, name: String, text: &str) {
        let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");
        // Saving such a file again would change it.
        if text.contains(['\0', char::REPLACEMENT_CHARACTER]) {
            self.report_file(&name, "This is not a UTF-8 text file.");
            return;
        }
        let question = "A file with this name is open. Replace it? Changes that were not saved are lost.";
        if self.workspace.with_untracked(|files| files.open_would_lose_work(&name, &text))
            && !browser::confirm(&format!("{name}: {}", untrack(|| self.text(question))))
        {
            return;
        }
        self.remember_place();
        let mut refused = None;
        self.workspace.update(|files| refused = files.open(&name, text).err());
        self.exception.set(None);
        if let Some(error) = refused {
            self.report_file(&name, error.message());
        }
    }

    fn new_file(self) {
        self.remember_place();
        let mut refused = None;
        self.workspace.update(|files| refused = files.new_file().err());
        if let Some(error) = refused {
            self.report(error.message());
        }
    }

    pub fn close_file(self, id: u64) {
        if !CommandId::CloseFile.is_enabled(untrack(|| self.command_status())) {
            return;
        }
        self.select_file(id);
        let (name, loses_work) =
            self.workspace.with_untracked(|files| (files.active().name.clone(), files.active().has_unsaved_work()));
        let question = "Close this file? It is removed from this browser, and there is no other copy of these changes.";
        if loses_work && !browser::confirm(&format!("{name}: {}", untrack(|| self.text(question)))) {
            return;
        }
        self.places.update_value(|places| {
            places.remove(&id);
        });
        self.workspace.update(Workspace::close);
        self.exception.set(None);
    }

    /// Asks for a name. `false` when the file keeps its old one because the user or the name said no.
    fn rename_file(self) -> bool {
        let old = self.filename.get_untracked();
        let Some(name) = browser::prompt(&untrack(|| self.text("File name")), &old) else { return false };
        let mut refused = None;
        self.workspace.update(|files| refused = files.rename(name.trim()).err());
        self.exception.set(None);
        if let Some(error) = refused {
            self.report(error.message());
        }
        refused.is_none()
    }

    fn save_file(self) {
        let name = self.filename.get_untracked();
        if browser::download(&name, &self.code.get_untracked()).is_ok() {
            self.workspace.update(Workspace::mark_kept);
        } else {
            self.report("The browser refused the download.");
        }
    }

    /// Everything at once: the way to take work off a device that has no other copy.
    fn download_all(self) {
        let files = self.workspace.with_untracked(Workspace::sources);
        let archive = zip::archive(files.iter().map(|file| (file.name.as_str(), file.text.as_bytes())));
        if browser::download_bytes("thonny-files.zip", &archive).is_ok() {
            self.workspace.update(Workspace::mark_all_kept);
        } else {
            self.report("The browser refused the download.");
        }
    }

    fn save_as(self) {
        if self.rename_file() {
            self.save_file();
        }
    }

    /// Takes over what the program wrote and says what happened to it.
    fn take_files(self, written: Vec<SourceFile>, skipped: Vec<String>) {
        let sent = self.sent.get_value();
        let mut taken = Default::default();
        self.workspace.update(|files| taken = files.take_written(&sent, written));
        let thonny_app::Taken { written, kept_yours, mut refused } = taken;
        refused.extend(skipped);
        for (key, names) in [
            ("The program wrote", written),
            ("Your version was kept, because you changed the file meanwhile", kept_yours),
            ("Not kept (not text, too large, too many or in a folder)", refused),
        ] {
            if !names.is_empty() {
                let text = untrack(|| self.text(key));
                self.append(ShellStream::System, &format!("{text}: {}\n", names.join(", ")));
            }
        }
    }

    /// A message of the IDE in the shell, which is brought into view.
    pub fn report(self, key: &'static str) {
        self.tab.set(PanelId::Shell);
        let text = untrack(|| self.text(key));
        self.append(ShellStream::System, &format!("{text}\n"));
    }

    /// A message about one file, which matters when several were chosen at once.
    pub fn report_file(self, name: &str, key: &'static str) {
        self.tab.set(PanelId::Shell);
        let text = untrack(|| self.text(key));
        self.append(ShellStream::System, &format!("{name}: {text}\n"));
    }

    fn cursor_line(self) -> Option<u32> {
        let area = self.editor.get_untracked()?;
        let code = area.value();
        let at = byte_offset_of_utf16(&code, area.selection_start().ok()?? as usize);
        u32::try_from(code[..at].matches('\n').count() + 1).ok()
    }

    fn current_breakpoints(self) -> Breakpoints {
        self.workspace.with_untracked(|files| {
            files.files().iter().map(|file| (file.name.clone(), file.breakpoints.clone())).collect()
        })
    }

    fn start_program(self, debug: bool) {
        let can_block = self.runtime.with_value(|runtime| runtime.as_ref().is_some_and(Runtime::can_block));
        if debug && !can_block {
            self.notice.set(Some("input() and debugging need cross-origin isolation. Reload the page once."));
            return;
        }
        let source = self.code.get_untracked();
        let filename = self.filename.get_untracked();
        self.exception.set(None);
        // Without isolation the warning stays: the next input() would fail.
        if can_block {
            self.notice.set(None);
        }
        self.globals.set(Vec::new());
        self.close_drawing();
        self.append(ShellStream::System, &format!(">>> %{} {filename}\n", if debug { "Debug" } else { "Run" }));

        let files = self.send_files();
        let command = if debug {
            self.debugger.set_value(Some(Debugger::new(filename.clone(), self.current_breakpoints())));
            self.debug.set(DebugView::default());
            self.status.set(RuntimeStatus::Debugging);
            Command::Debug { source, filename, mode: DebugMode::Nicer, files }
        } else {
            self.status.set(RuntimeStatus::Running);
            Command::Run { source, filename, files }
        };
        self.send(&command);
    }

    fn step(self, command: StepCommand) {
        self.advance_debugger(|debugger| debugger.issue(command));
    }

    fn advance_debugger(self, act: impl FnOnce(&mut Debugger) -> DebugEffect) {
        let mut effect = DebugEffect::Ignore;
        self.debugger.update_value(|debugger| {
            if let Some(debugger) = debugger {
                effect = act(debugger);
            }
        });
        self.after_debugger(effect);
    }

    fn after_debugger(self, effect: DebugEffect) {
        if effect == DebugEffect::RequestNext {
            self.answer(&Command::DebugNext);
        }
        // Another file than before may be running now: one of the user's modules.
        let mut running = None;
        self.debugger.with_value(|debugger| {
            let Some(debugger) = debugger else { return };
            let busy = debugger.is_busy();
            // While a command runs, leave the last state on screen rather than flickering.
            if effect == DebugEffect::Show {
                running = debugger.current().and_then(DebugState::top).map(|frame| frame.filename.clone());
                self.debug.update(|view| {
                    view.state = debugger.current().cloned();
                    view.in_past = debugger.is_in_past();
                });
            }
            self.debug.update(|view| {
                view.can_step = !busy;
                view.can_step_back = debugger.can_step_back();
            });
        });
        if let Some(id) = running.and_then(|name| self.file_named(&name)) {
            self.select_file(id);
        }
    }

    /// The identity of the open file of that name.
    fn file_named(self, name: &str) -> Option<u64> {
        self.workspace.with_untracked(|files| files.files().iter().find(|file| file.name == name).map(|file| file.id))
    }

    /// A file as Python got it when the program being debugged started.
    pub fn debugged_source(self, name: &str) -> Option<String> {
        self.sent.with_value(|files| files.iter().find(|file| file.name == name).map(|file| file.text.clone()))
    }

    fn send(self, command: &Command) {
        let sent = self.runtime.with_value(|runtime| runtime.as_ref().map(|runtime| runtime.send(command)));
        if !matches!(sent, Some(Ok(()))) {
            self.report("The command could not be sent to Python.");
        }
    }

    fn answer(self, command: &Command) {
        let sent = self.runtime.with_value(|runtime| runtime.as_ref().map(|runtime| runtime.answer(command)));
        if let Some(Err(error)) = sent {
            let reason = error.as_string().unwrap_or_default();
            let text = untrack(|| self.text("Python could not be answered"));
            self.append(ShellStream::System, &format!("{text}: {reason}\n"));
        }
    }

    fn start_runtime(self) {
        self.status.set(RuntimeStatus::Loading);
        match Runtime::start(move |message| self.receive(message)) {
            Ok(runtime) => self.runtime.set_value(Some(runtime)),
            Err(_) => self.status.set(RuntimeStatus::Unavailable),
        }
    }

    /// Stop/Restart. A program that is being debugged or waits for input is told to end, which
    /// keeps the loaded Python. Anything else, and a second press, replaces Python.
    fn stop(self) {
        let status = self.status.get_untracked();
        let waiting_input = self.waiting_input.get_untracked();
        let running = matches!(status, RuntimeStatus::Running | RuntimeStatus::Debugging);
        let reachable = waiting_input || status == RuntimeStatus::Debugging;
        let can_block = self.runtime.with_value(|runtime| runtime.as_ref().is_some_and(Runtime::can_block));
        if self.stopping.get_value().is_some() || !running || !reachable || !can_block {
            self.restart();
            return;
        }
        // Python sleeps when it asked for input, or when no step command is on its way. Otherwise
        // it is told when it next reports.
        let asleep = waiting_input
            || self.debugger.with_value(|debugger| debugger.as_ref().is_some_and(|debugger| !debugger.is_busy()));
        self.stopping.set_value(Some(Stopping::ToTell));
        self.waiting_input.set(false);
        self.end_debugging();
        if asleep {
            self.tell_to_end();
        }
        let asked = self.stops.get_value().wrapping_add(1);
        self.stops.set_value(asked);
        // A program may catch the request, or compute without ever reporting again.
        set_timeout(
            move || {
                if self.stops.get_value() == asked && self.stopping.get_value().is_some() {
                    self.restart();
                }
            },
            STOP_WAIT,
        );
    }

    fn tell_to_end(self) {
        self.stopping.set_value(Some(Stopping::Told));
        self.answer(&Command::DebugStop);
    }

    /// The program that was told to end has ended, or Python has forgotten it.
    fn finish_stop(self, stage: Stopping) {
        self.waiting_input.set(false);
        self.end_debugging();
        match stage {
            // Stop means a fresh start, as in Thonny, so what the program defined is forgotten.
            Stopping::ToTell | Stopping::Told => {
                self.stopping.set_value(Some(Stopping::Namespace));
                self.send(&Command::Reset);
            }
            Stopping::Namespace => {
                self.stopping.set_value(None);
                self.status.set(RuntimeStatus::Idle);
                self.forget_results();
                let text = untrack(|| self.text("The program was stopped."));
                self.append(ShellStream::System, &format!("\n{text}\n"));
            }
        }
    }

    /// Variables, errors and drawings of a program that was stopped.
    fn forget_results(self) {
        self.globals.set(Vec::new());
        self.exception.set(None);
        self.notice.set(None);
        self.close_drawing();
    }

    fn restart(self) {
        self.stopping.set_value(None);
        self.runtime.set_value(None);
        self.end_debugging();
        self.waiting_input.set(false);
        // Nothing of the old Python is left, so neither are its variables or errors.
        self.forget_results();
        self.append(ShellStream::System, &format!("\n{}\n", untrack(|| self.text("Python was restarted."))));
        self.start_runtime();
    }

    fn end_debugging(self) {
        self.debugger.set_value(None);
        self.debug.set(DebugView::default());
    }

    fn receive(self, message: Message) {
        match message {
            Message::Event(event) => self.handle(event),
            Message::Unavailable(reason) => {
                self.status.set(RuntimeStatus::Unavailable);
                self.notice.set(Some("The Python runtime is not installed on this server."));
                self.append(ShellStream::System, &format!("{reason}\n"));
            }
            Message::Broken(reason) => {
                self.append(ShellStream::System, &format!("{reason}\n"));
                self.report("Python stopped working. Press Stop to restart it.");
                self.status.set(RuntimeStatus::Unavailable);
                self.waiting_input.set(false);
                self.end_debugging();
                self.stopping.set_value(None);
            }
        }
    }

    fn handle(self, event: Event) {
        // A program that is to end is told so as soon as it waits for the page again. One that
        // waits again after that has caught the request, and only a new Python ends it.
        if matches!(event, Event::InputRequest | Event::Debug(_)) {
            match self.stopping.get_value() {
                Some(Stopping::ToTell) => return self.tell_to_end(),
                Some(Stopping::Told) => return self.restart(),
                Some(Stopping::Namespace) | None => {}
            }
        }
        match event {
            Event::Ready { python_version, .. } => {
                self.status.set(RuntimeStatus::Idle);
                self.append(ShellStream::System, &format!("Python {python_version} (Pyodide)\n"));
                browser::keep_for_offline();
                if !self.runtime.with_value(|runtime| runtime.as_ref().is_some_and(Runtime::can_block)) {
                    self.notice.set(Some("input() and debugging need cross-origin isolation. Reload the page once."));
                }
            }
            Event::Stdout { text } => self.append(ShellStream::Out, &text),
            Event::Stderr { text } => self.append(ShellStream::Err, &text),
            Event::InputRequest => {
                // The shell takes the focus once its field is shown and enabled.
                self.tab.set(PanelId::Shell);
                self.waiting_input.set(true);
            }
            Event::Debug(state) => {
                let mut effect = DebugEffect::Ignore;
                self.debugger.update_value(|debugger| {
                    if let Some(debugger) = debugger {
                        effect = debugger.on_state(state);
                    }
                });
                self.after_debugger(effect);
            }
            Event::Files { written, skipped } => self.take_files(written, skipped),
            Event::Draw { ops } => self.draw(ops),
            Event::Finished { exception, globals, .. } => {
                if let Some(stage) = self.stopping.get_value() {
                    self.finish_stop(stage);
                    return;
                }
                self.status.set(RuntimeStatus::Idle);
                self.waiting_input.set(false);
                self.end_debugging();
                self.globals.set(globals);
                self.exception.set(exception);
            }
            Event::Error { message } => self.append(ShellStream::System, &format!("{message}\n")),
        }
    }

    /// Takes drawing steps; the canvas is painted at most once per redraw interval.
    fn draw(self, ops: Vec<Draw>) {
        self.drawing.update_untracked(|drawing| drawing.apply(ops));
        let shown = !self.drawing.with_untracked(Drawing::is_empty);
        if shown != self.drawn.get_untracked() {
            self.drawn.set(shown);
            if shown {
                self.tab.set(PanelId::Turtle);
            }
        }
        if !self.repaint_pending.get_value() {
            self.repaint_pending.set_value(true);
            set_timeout(
                move || {
                    self.repaint_pending.set_value(false);
                    self.drawing.notify();
                },
                REDRAW_AFTER,
            );
        }
    }

    pub fn close_drawing(self) {
        self.drawing.set(Drawing::default());
        self.drawn.set(false);
    }

    fn append(self, stream: ShellStream, text: &str) {
        self.shell.update_untracked(|log| log.push(stream, text));
        if !self.redraw_pending.get_value() {
            self.redraw_pending.set_value(true);
            set_timeout(
                move || {
                    self.redraw_pending.set_value(false);
                    self.shell.notify();
                },
                REDRAW_AFTER,
            );
        }
    }
}

/// The stored files, and whether there were some that could not be read.
fn load_workspace() -> (Workspace, bool) {
    if let Some(text) = browser::load(FILES_KEY) {
        return match Workspace::from_json(&text) {
            Some(files) => (files, false),
            None => {
                browser::store(BROKEN_KEY, &text);
                (Workspace::default(), true)
            }
        };
    }
    let files = browser::load(OLD_CODE_KEY)
        .map(|code| Workspace::from_single(&browser::load(OLD_NAME_KEY).unwrap_or_default(), &code));
    (files.unwrap_or_default(), false)
}

/// Replaces only the changed middle, through the editing command that records undo.
fn replace_changed(area: &web_sys::HtmlTextAreaElement, before: &str, after: &str) {
    let prefix: usize = before.chars().zip(after.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum();
    let suffix: usize = before[prefix..]
        .chars()
        .rev()
        .zip(after[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    let removed = prefix..before.len() - suffix;
    let added = &after[prefix..after.len() - suffix];
    if removed.is_empty() && added.is_empty() {
        return;
    }
    let _ =
        area.set_selection_range(utf16_offset(before, removed.start) as u32, utf16_offset(before, removed.end) as u32);
    if added.is_empty() {
        run_editing_command("delete", "");
    } else {
        insert_at_caret(added);
    }
    if area.value() != after {
        area.set_value(after);
    }
}

/// Types into the focused field.
fn insert_at_caret(text: &str) {
    run_editing_command("insertText", text);
}

fn run_editing_command(command: &str, value: &str) {
    if let Ok(document) = document().dyn_into::<web_sys::HtmlDocument>() {
        let _ = document.exec_command_with_show_ui_and_value(command, false, value);
    }
}
