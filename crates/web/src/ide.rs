//! The page's state and the one place where commands are carried out.

use std::collections::BTreeSet;
use std::time::Duration;

use leptos::ev;
use leptos::html;
use leptos::prelude::*;
use thonny_app::editing::{self, Edit};
use thonny_app::{
    CommandId, LayoutClass, PanelId, Platform, RuntimeStatus, Settings, ShellLog, ShellStream, Status, tr,
};
use thonny_debugger::position::{byte_offset_of_utf16, utf16_offset};
use thonny_debugger::{Breakpoints, Debugger, Effect as DebugEffect, StepCommand};
use thonny_protocol::{Command, DebugMode, DebugState, Event, ExceptionInfo, Variable};
use wasm_bindgen::JsCast;

use crate::browser;
use crate::runtime::{Message, Runtime};

const CODE_KEY: &str = "thonny.code";
const NAME_KEY: &str = "thonny.filename";
const SETTINGS_KEY: &str = "thonny.settings";
const DEFAULT_NAME: &str = "main.py";
/// Larger files would freeze the plain text editor.
pub const MAX_FILE_BYTES: f64 = 1_000_000.0;
/// Output is drawn at most this often, so a printing loop leaves time for the Stop button.
const REDRAW_AFTER: Duration = Duration::from_millis(30);

/// What of the debugger the panels draw.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DebugView {
    pub state: Option<DebugState>,
    pub in_past: bool,
    pub can_step: bool,
    pub can_step_back: bool,
    /// The program as it was when debugging started.
    pub source: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Editor,
    Shell,
}

#[derive(Clone, Copy)]
pub struct Ide {
    pub platform: Platform,
    pub settings: RwSignal<Settings>,
    pub code: RwSignal<String>,
    pub filename: RwSignal<String>,
    pub breakpoints: RwSignal<BTreeSet<u32>>,
    pub shell: RwSignal<ShellLog>,
    /// The browser refused to keep the program.
    pub not_stored: RwSignal<bool>,
    pub status: RwSignal<RuntimeStatus>,
    pub waiting_input: RwSignal<bool>,
    pub debug: RwSignal<DebugView>,
    pub globals: RwSignal<Vec<Variable>>,
    pub exception: RwSignal<Option<ExceptionInfo>>,
    /// Why something is not possible; the text is a translation key.
    pub notice: RwSignal<Option<&'static str>>,
    pub tab: RwSignal<PanelId>,
    pub layout: RwSignal<LayoutClass>,
    pub focus: RwSignal<Focus>,
    pub editor: NodeRef<html::Textarea>,
    pub shell_input: NodeRef<html::Input>,
    pub file_input: NodeRef<html::Input>,
    /// The program as last opened or saved as a file; replacing anything else asks first.
    saved: StoredValue<Option<String>>,
    redraw_pending: StoredValue<bool>,
    debugger: StoredValue<Option<Debugger>>,
    runtime: StoredValue<Option<Runtime>, LocalStorage>,
}

impl Ide {
    pub fn new() -> Self {
        let settings = browser::load(SETTINGS_KEY).map(|text| Settings::from_json(&text)).unwrap_or_default();
        let ide = Self {
            platform: browser::platform(),
            settings: RwSignal::new(settings),
            code: RwSignal::new(browser::load(CODE_KEY).unwrap_or_default()),
            filename: RwSignal::new(browser::load(NAME_KEY).unwrap_or_else(|| DEFAULT_NAME.to_owned())),
            breakpoints: RwSignal::new(BTreeSet::new()),
            shell: RwSignal::new(ShellLog::default()),
            not_stored: RwSignal::new(false),
            status: RwSignal::new(RuntimeStatus::Loading),
            waiting_input: RwSignal::new(false),
            debug: RwSignal::new(DebugView::default()),
            globals: RwSignal::new(Vec::new()),
            exception: RwSignal::new(None),
            notice: RwSignal::new(None),
            tab: RwSignal::new(PanelId::Shell),
            layout: RwSignal::new(LayoutClass::Wide),
            focus: RwSignal::new(Focus::Editor),
            editor: NodeRef::new(),
            shell_input: NodeRef::new(),
            file_input: NodeRef::new(),
            saved: StoredValue::new(None),
            redraw_pending: StoredValue::new(false),
            debugger: StoredValue::new(None),
            runtime: StoredValue::new_local(None),
        };

        Effect::new(move |_| {
            let refused = !ide.code.with(|code| browser::store(CODE_KEY, code));
            if ide.not_stored.get_untracked() != refused {
                ide.not_stored.set(refused);
            }
        });
        // Leaving the page would lose the program when the browser does not keep it.
        let leaving = window_event_listener(ev::beforeunload, move |event| {
            if ide.not_stored.get_untracked() {
                event.prevent_default();
                event.set_return_value("unsaved");
            }
        });
        on_cleanup(move || leaving.remove());
        Effect::new(move |_| {
            ide.filename.with(|name| browser::store(NAME_KEY, name));
        });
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
        ide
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
            C::SaveFile => {
                let code = self.code.get_untracked();
                if browser::download(&self.filename.get_untracked(), &code).is_ok() {
                    self.saved.set_value(Some(code));
                } else {
                    self.report("The browser refused the download.");
                }
            }
            C::ToggleComment => self.edit(editing::toggle_comment),
            C::Run => self.start_program(false),
            C::DebugNicer => self.start_program(true),
            C::StepOver => self.step(StepCommand::StepOver),
            C::StepInto => self.step(StepCommand::StepInto),
            C::StepOut => self.step(StepCommand::StepOut),
            C::Resume => self.step(StepCommand::Resume),
            C::StepBack => self.step(StepCommand::StepBack),
            C::RunToCursor => {
                if let Some(line) = self.cursor_line() {
                    self.step(StepCommand::RunToCursor { line });
                }
            }
            C::StopRestart => self.restart(),
            C::SendEof => {
                if self.waiting_input.get_untracked() {
                    self.answer(&Command::Eof);
                    self.waiting_input.set(false);
                }
            }
            C::ClearShell => self.shell.update(ShellLog::clear),
            // Handled by `Settings::apply` or never enabled.
            C::DebugFaster
            | C::ToggleVariables
            | C::ToggleStack
            | C::ToggleAssistant
            | C::SimpleMode
            | C::RegularMode
            | C::CycleTheme
            | C::CycleLanguage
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
            self.append(ShellStream::Echo, &format!(">>> {text}\n"));
            self.status.set(RuntimeStatus::Running);
            self.send(&Command::Shell { source: text });
        }
    }

    pub fn toggle_breakpoint(self, line: u32) {
        self.breakpoints.update(|lines| {
            if !lines.remove(&line) {
                lines.insert(line);
            }
        });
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
        self.code.set(area.value());
    }

    /// Replaces the program by a file, after asking if that would lose work.
    pub fn open_file(self, name: String, text: &str) {
        let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");
        let loses_work = self.code.with_untracked(|code| {
            !code.trim().is_empty() && *code != text && self.saved.with_value(|saved| saved.as_ref() != Some(code))
        });
        let question = "Replace the current program? Changes that were not saved are lost.";
        if loses_work && !browser::confirm(&untrack(|| self.text(question))) {
            return;
        }
        self.saved.set_value(Some(text.clone()));
        self.filename.set(name);
        self.code.set(text);
        self.breakpoints.set(BTreeSet::new());
        self.exception.set(None);
    }

    fn new_file(self) {
        self.open_file(DEFAULT_NAME.to_owned(), "");
    }

    /// A message of the IDE in the shell, which is brought into view.
    pub fn report(self, key: &'static str) {
        self.tab.set(PanelId::Shell);
        let text = untrack(|| self.text(key));
        self.append(ShellStream::System, &format!("{text}\n"));
    }

    fn cursor_line(self) -> Option<u32> {
        let area = self.editor.get_untracked()?;
        let code = area.value();
        let at = byte_offset_of_utf16(&code, area.selection_start().ok()?? as usize);
        u32::try_from(code[..at].matches('\n').count() + 1).ok()
    }

    fn current_breakpoints(self) -> Breakpoints {
        Breakpoints::from([(self.filename.get_untracked(), self.breakpoints.get_untracked())])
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
        self.append(ShellStream::System, &format!(">>> %{} {filename}\n", if debug { "Debug" } else { "Run" }));

        let command = if debug {
            self.debugger.set_value(Some(Debugger::new(filename.clone(), self.current_breakpoints())));
            self.debug.set(DebugView { source: source.clone(), ..DebugView::default() });
            self.status.set(RuntimeStatus::Debugging);
            Command::Debug { source, filename, mode: DebugMode::Nicer }
        } else {
            self.status.set(RuntimeStatus::Running);
            Command::Run { source, filename }
        };
        self.send(&command);
    }

    fn step(self, command: StepCommand) {
        let mut effect = DebugEffect::Ignore;
        self.debugger.update_value(|debugger| {
            if let Some(debugger) = debugger {
                effect = debugger.issue(command);
            }
        });
        self.after_debugger(effect);
    }

    fn after_debugger(self, effect: DebugEffect) {
        if effect == DebugEffect::RequestNext {
            self.answer(&Command::DebugNext);
        }
        self.debugger.with_value(|debugger| {
            let Some(debugger) = debugger else { return };
            let busy = debugger.is_busy();
            // While a command runs, leave the last state on screen rather than flickering.
            if effect == DebugEffect::Show {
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

    fn restart(self) {
        self.runtime.set_value(None);
        self.end_debugging();
        self.waiting_input.set(false);
        // Nothing of the old Python is left, so neither are its variables or errors.
        self.globals.set(Vec::new());
        self.exception.set(None);
        self.notice.set(None);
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
            }
        }
    }

    fn handle(self, event: Event) {
        match event {
            Event::Ready { python_version, .. } => {
                self.status.set(RuntimeStatus::Idle);
                self.append(ShellStream::System, &format!("Python {python_version} (Pyodide)\n"));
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
            Event::Finished { exception, globals, .. } => {
                self.status.set(RuntimeStatus::Idle);
                self.waiting_input.set(false);
                self.end_debugging();
                self.globals.set(globals);
                self.exception.set(exception);
            }
            Event::Error { message } => self.append(ShellStream::System, &format!("{message}\n")),
        }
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
