//! The page's state and the one place where commands are carried out.

use std::collections::BTreeSet;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use leptos::ev;
use leptos::html;
use leptos::prelude::*;
use thonny_app::call_view::Viewed;
use thonny_app::drawing::Drawing;
use thonny_app::editing::{self, Edit};
use thonny_app::search;
use thonny_app::share;
use thonny_app::workspace::{MAX_BINARY_BYTES, MAX_TEXT_BYTES};
use thonny_app::zip;
use thonny_app::{
    CommandId, Content, FileError, LayoutClass, PanelId, Platform, RuntimeStatus, Settings, ShellLog, ShellStream,
    Status, Taken, Workspace, tr,
};
use thonny_debugger::position::{byte_offset_of_utf16, utf16_offset};
use thonny_debugger::{Breakpoints, Debugger, Effect as DebugEffect, StepCommand};
use thonny_protocol::{
    Command, DebugMode, DebugState, Draw, Event, ExceptionInfo, SourceFile, ValueInfo, Variable, Warning,
};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{JsFuture, spawn_local};

use crate::blobs;
use crate::browser;
use crate::codemirror::{self, CodeEditor};
use crate::completion::Help;
use crate::inspect::{Asking, Inspected};
use crate::runtime::{Message, Runtime};
use crate::ui::Question;

const FILES_KEY: &str = "thonny.files";
/// Where unreadable stored files are set aside, so that nothing is overwritten unread.
const BROKEN_KEY: &str = "thonny.files.broken";
/// The single program of version 0.1.0-alpha.2 and earlier.
const OLD_CODE_KEY: &str = "thonny.code";
const OLD_NAME_KEY: &str = "thonny.filename";
const SETTINGS_KEY: &str = "thonny.settings";
/// Set once the user has read the hint about the Home Screen.
const HOME_HINT_KEY: &str = "thonny.home-hint";
/// What the program wrote or an archive held that has no place in the editor.
const NOT_KEPT: &str = "Not kept (too large, too many or not a usable name)";
const LOST: &str = "The content of this file is no longer in this browser. Delete it or open it again.";
/// Output is drawn at most this often, so a printing loop leaves time for the Stop button.
const REDRAW_AFTER: Duration = Duration::from_millis(30);
/// Typing stores the files at most this often; leaving or hiding the page stores them at once.
const STORE_AFTER: Duration = Duration::from_millis(400);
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
    /// The file on screen is not text.
    pub binary: Memo<bool>,
    pub shell: RwSignal<ShellLog>,
    /// Where the caret of the editor is, in UTF-16 units.
    pub caret: RwSignal<u32>,
    /// The browser refused to keep the program.
    pub not_stored: RwSignal<bool>,
    /// Another tab of the app stored different files. This one stops storing until the user chooses.
    pub changed_elsewhere: RwSignal<bool>,
    /// The page is about to be reloaded to take the other tab's files.
    giving_up: StoredValue<bool>,
    pub status: RwSignal<RuntimeStatus>,
    pub waiting_input: RwSignal<bool>,
    pub debug: RwSignal<DebugView>,
    /// While debugging: the running call, another one, or the editor. Every step goes back to the
    /// running call.
    pub viewed: RwSignal<Viewed>,
    pub globals: RwSignal<Vec<Variable>>,
    pub inspected: RwSignal<Inspected>,
    /// `None` until Python has said what is there.
    pub heap: RwSignal<Option<Vec<ValueInfo>>>,
    pub asking: StoredValue<Asking>,
    /// What to tell Python once it has answered a question of the inspector.
    pub held: StoredValue<Option<Command>>,
    pub exception: RwSignal<Option<ExceptionInfo>>,
    /// What reading the last program that was run found, with the name of its file.
    pub warnings: RwSignal<Option<(String, Vec<Warning>)>>,
    /// Completions and call tips.
    pub help: Help,
    /// Turtle graphics, and whether there is anything of it to show.
    pub drawing: RwSignal<Drawing>,
    pub drawn: RwSignal<bool>,
    /// Why something is not possible; the text is a translation key.
    pub notice: RwSignal<Option<&'static str>>,
    /// Whether to say once that Safari may delete files.
    pub home_hint: RwSignal<bool>,
    pub tab: RwSignal<PanelId>,
    pub layout: RwSignal<LayoutClass>,
    pub focus: RwSignal<Focus>,
    editor: StoredValue<Option<CodeEditor>, LocalStorage>,
    /// After Escape the next Tab leaves the editor, so the keyboard is never trapped.
    pub tab_leaves: StoredValue<bool>,
    pub shell_input: NodeRef<html::Textarea>,
    pub file_input: NodeRef<html::Input>,
    pub about: NodeRef<html::Dialog>,
    pub options: NodeRef<html::Dialog>,
    pub question: Question,
    /// What Python was given last, to tell its changes from the user's.
    sent: StoredValue<Vec<SourceFile>>,

    /// The files have changed and are not stored yet.
    store_pending: StoredValue<bool>,
    /// The contents of files that are not text which the browser has, or was given to keep.
    blobs: StoredValue<BTreeSet<String>>,
    /// Those it could not keep.
    refused_blobs: StoredValue<BTreeSet<String>>,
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
            binary: Memo::new(move |_| workspace.with(|files| files.active().is_binary())),
            shell: RwSignal::new(ShellLog::default()),
            caret: RwSignal::new(0),
            not_stored: RwSignal::new(false),
            changed_elsewhere: RwSignal::new(false),
            giving_up: StoredValue::new(false),
            status: RwSignal::new(RuntimeStatus::Loading),
            waiting_input: RwSignal::new(false),
            debug: RwSignal::new(DebugView::default()),
            viewed: RwSignal::new(Viewed::Active),
            globals: RwSignal::new(Vec::new()),
            inspected: RwSignal::new(Inspected::default()),
            heap: RwSignal::new(None),
            asking: StoredValue::new(Asking::No),
            held: StoredValue::new(None),
            exception: RwSignal::new(None),
            warnings: RwSignal::new(None),
            help: Help::new(),
            drawing: RwSignal::new(Drawing::default()),
            drawn: RwSignal::new(false),
            notice: RwSignal::new(None),
            home_hint: RwSignal::new(browser::in_ios_browser_tab() && browser::load(HOME_HINT_KEY).is_none()),
            tab: RwSignal::new(PanelId::Shell),
            layout: RwSignal::new(LayoutClass::Wide),
            focus: RwSignal::new(Focus::Editor),
            editor: StoredValue::new_local(None),
            tab_leaves: StoredValue::new(false),
            shell_input: NodeRef::new(),
            file_input: NodeRef::new(),
            about: NodeRef::new(),
            options: NodeRef::new(),
            question: Question::new(),
            sent: StoredValue::new(Vec::new()),
            store_pending: StoredValue::new(false),
            blobs: StoredValue::new(BTreeSet::new()),
            refused_blobs: StoredValue::new(BTreeSet::new()),
            redraw_pending: StoredValue::new(false),
            repaint_pending: StoredValue::new(false),
            debugger: StoredValue::new(None),
            stopping: StoredValue::new(None),
            stops: StoredValue::new(0),
            runtime: StoredValue::new_local(None),
        };

        Effect::new(move |_| {
            ide.workspace.track();
            if !ide.changed_elsewhere.get() {
                ide.store_soon();
            }
        });
        // A tablet may end a hidden page without another word.
        let hidden = window_event_listener_untyped("visibilitychange", move |_| ide.store_now());
        let gone = window_event_listener_untyped("pagehide", move |_| ide.store_now());
        on_cleanup(move || {
            hidden.remove();
            gone.remove();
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
            ide.store_now();
            let only_here = ide.changed_elsewhere.get_untracked()
                && !ide.giving_up.get_value()
                && browser::load(FILES_KEY)
                    .and_then(|text| Workspace::from_json(&text))
                    .is_none_or(|stored| !ide.workspace.with_untracked(|ours| ours.same_files(&stored)));
            // A content the browser could not keep, of a file that exists nowhere else.
            let only_in_memory = ide.workspace.with_untracked(|files| {
                files.files().iter().any(|file| {
                    !file.kept
                        && file.blob.as_ref().is_some_and(|key| ide.refused_blobs.with_value(|all| all.contains(key)))
                })
            });
            if ide.not_stored.get_untracked() || only_here || only_in_memory {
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
        ide.load_contents();
        ide.start_runtime();
        if unreadable {
            ide.report("The stored files could not be read. A copy was set aside.");
        }
        // A link with a program in it, opened or pasted into this tab.
        let pasted = window_event_listener(ev::hashchange, move |_| ide.take_shared_program());
        on_cleanup(move || pasted.remove());
        ide.take_shared_program();
        ide
    }

    /// Opens the program that came with the page's address, if there is one. It is only shown,
    /// never run.
    fn take_shared_program(self) {
        let Some(fragment) = shared_fragment() else { return };
        // Until Python is ready the page may still reload itself once (see
        // `browser::register_service_worker`), and has to find the link again then. Opening the
        // same program twice only selects it.
        if self.status.get_untracked() != RuntimeStatus::Loading {
            browser::drop_fragment();
        }
        let Some((name, text)) = share::read(&fragment) else {
            self.report("This link does not hold a program. It may have been cut off.");
            return;
        };
        let mut opened = Ok(String::new());
        self.workspace.update(|files| opened = files.open_shared(&name, text));
        match opened {
            Ok(name) => {
                // At once: the page may be about to reload.
                self.store_pending.set_value(true);
                self.store_now();
                self.report_file(&name, "This program came with a link. Read it before you run it.");
            }
            Err(error) => self.report(error.message()),
        }
    }

    /// A link that holds the program in the editor.
    fn share_link(self) {
        let name = self.filename.get_untracked();
        let Some(fragment) = self.code.with_untracked(|code| share::fragment(&name, code)) else {
            self.report("The program is too long for a link.");
            return;
        };
        let link = format!("{}#{fragment}", browser::page_address());
        // Now, while the browser still counts this as the user's own click.
        let copying = browser::copy(&link);
        spawn_local(async move {
            let copied = match copying {
                Some(promise) => JsFuture::from(promise).await.is_ok(),
                None => false,
            };
            let text = if copied {
                "The link is copied. It holds the program itself; nothing is uploaded."
            } else {
                "Copy this link. It holds the program itself; nothing is uploaded."
            };
            let _ = self.question.line(untrack(|| self.text(text)), &link).await;
        });
    }

    fn store_soon(self) {
        if !self.store_pending.get_value() {
            self.store_pending.set_value(true);
            set_timeout(move || self.store_now(), STORE_AFTER);
        }
    }

    /// Stores the files, if a change is waiting and no other tab is in the way.
    fn store_now(self) {
        if !self.store_pending.get_value() {
            return;
        }
        self.store_pending.set_value(false);
        if self.changed_elsewhere.get_untracked() {
            return;
        }
        let json = self.workspace.with_untracked(Workspace::to_json);
        let refused = !browser::store(FILES_KEY, &json);
        if self.not_stored.get_untracked() != refused {
            self.not_stored.set(refused);
        }
        if !refused {
            self.store_contents();
        }
    }

    /// The contents the stored files name.
    fn named_contents(self) -> BTreeSet<String> {
        self.workspace.with_untracked(|files| files.files().iter().filter_map(|file| file.blob.clone()).collect())
    }

    /// Gives the browser the contents it does not have yet, and drops those no file names any more.
    fn store_contents(self) {
        let fresh: Vec<(String, Arc<[u8]>)> = self
            .workspace
            .with_untracked(|files| files.contents().map(|(key, data)| (key.to_owned(), data.clone())).collect());
        for (key, data) in fresh {
            if self.blobs.with_value(|known| known.contains(&key)) {
                continue;
            }
            self.blobs.update_value(|known| {
                known.insert(key.clone());
            });
            spawn_local(async move {
                if blobs::put(&key, &data).await {
                    return;
                }
                let name = self.workspace.with_untracked(|files| {
                    files.files().iter().find(|file| file.blob.as_ref() == Some(&key)).map(|file| file.name.clone())
                });
                self.refused_blobs.update_value(|refused| {
                    refused.insert(key);
                });
                if let Some(name) = name {
                    self.report_file(&name, "The browser could not store this file. Download it to keep it.");
                }
            });
        }
        let named = self.named_contents();
        let gone: Vec<String> = self.blobs.with_value(|known| known.difference(&named).cloned().collect());
        for key in gone {
            self.blobs.update_value(|known| {
                known.remove(&key);
            });
            spawn_local(async move { blobs::remove(&key).await });
        }
    }

    /// Reads back the contents of the files that are not text, then clears away left over ones.
    fn load_contents(self) {
        let missing: BTreeSet<String> =
            self.workspace.with_untracked(|files| files.missing_contents().into_iter().collect());
        spawn_local(async move {
            for key in missing {
                let Some(data) = blobs::get(&key).await else { continue };
                self.blobs.update_value(|known| {
                    known.insert(key.clone());
                });
                let mut right = false;
                self.workspace.update(|files| right = files.provide_content(&key, data.into()));
                if !right {
                    self.blobs.update_value(|known| {
                        known.remove(&key);
                    });
                }
            }
            let lost: Vec<String> = self.workspace.with_untracked(|files| {
                let lost = files.files().iter().filter(|file| file.is_binary() && file.data.is_none());
                lost.map(|file| file.name.clone()).collect()
            });
            for name in lost {
                self.report_file(&name, LOST);
            }
            // What this tab holds and what is stored, which another tab may have written.
            let mut wanted = self.named_contents();
            if let Some(stored) = browser::load(FILES_KEY).and_then(|text| Workspace::from_json(&text)) {
                wanted.extend(stored.files().iter().filter_map(|file| file.blob.clone()));
            }
            blobs::keep_only(&wanted).await;
        });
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
        // The other tab may have cleared away contents this one needs.
        self.blobs.update_value(BTreeSet::clear);
        self.changed_elsewhere.set(false);
    }

    pub fn close_home_hint(self) {
        browser::store(HOME_HINT_KEY, "read");
        self.home_hint.set(false);
    }

    pub fn text(self, key: &'static str) -> String {
        tr(self.settings.with(|settings| settings.language), key).to_owned()
    }

    /// What command enablement depends on. Reading it tracks.
    pub fn command_status(self) -> Status {
        let waiting = self.waiting_input.get();
        let binary_file = self.binary.get();
        self.debug.with(|debug| Status {
            runtime: self.status.get(),
            can_step: debug.can_step && !waiting,
            can_step_back: debug.can_step_back && !waiting,
            binary_file,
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
            if matches!(command, C::ToggleHeap | C::ToggleInspector) {
                self.refresh_inspection();
            }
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
            C::ShareLink => self.share_link(),
            C::RenameFile => {
                let renamed = self.rename_file();
                spawn_local(async move {
                    renamed.await;
                });
            }
            C::CloseFile => self.close_file(self.active_file.get_untracked()),
            C::ToggleComment => self.edit(editing::toggle_comment),
            C::Complete => self.complete(),
            C::CallTip => self.ask_call_tip(),
            C::Indent => self.edit(editing::indent),
            C::Dedent => self.edit(editing::dedent),
            C::Undo => self.in_editor(|editor| {
                editor.focus();
                editor.undo();
            }),
            C::Redo => self.in_editor(|editor| {
                editor.focus();
                editor.redo();
            }),
            C::SelectAll => self.in_editor(CodeEditor::select_all),
            C::ToggleBreakpoint => {
                if let Some(line) = self.cursor_line() {
                    self.toggle_breakpoint(line);
                }
            }
            C::Find => self.open_search(),
            C::GoToLine => self.ask_for_line(),
            C::Run => self.start_program(None),
            C::DebugNicer => self.start_program(Some(DebugMode::Nicer)),
            C::DebugFaster => self.start_program(Some(DebugMode::Faster)),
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
            C::About => open_dialog(self.about),
            C::Options => open_dialog(self.options),
            // Handled by `Settings::apply` or never enabled.
            C::ToggleOutline
            | C::ToggleFiles
            | C::ToggleVariables
            | C::ToggleStack
            | C::ToggleAssistant
            | C::ToggleHeap
            | C::ToggleInspector
            | C::TogglePlotter
            | C::ToggleNameHighlight
            | C::ToggleLocalHighlight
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
        let can = self.runtime.with_value(|runtime| runtime.as_ref().is_some_and(Runtime::can_interrupt));
        if !can {
            self.report("A computing program cannot be interrupted on this page. Stop restarts Python.");
            return;
        }
        let sent = self.runtime.with_value(|runtime| runtime.as_ref().map(Runtime::interrupt));
        if let Some(Err(_)) = sent {
            self.notice.set(Some(browser::cannot_wait_message()));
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
            Focus::Editor if symbol == "Tab" => self.tab_in_editor(),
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

    /// The one editor of the app, made when it is first shown.
    pub fn code_editor(self) -> CodeEditor {
        if let Some(editor) = self.editor.get_value() {
            return editor;
        }
        let editor = codemirror::create(self);
        self.editor.set_value(Some(editor.clone()));
        editor
    }

    /// The editor, if it has been made.
    pub fn editor_made(self) -> Option<CodeEditor> {
        self.editor.get_value()
    }

    /// Does something with the editor, if it has been shown yet.
    fn in_editor(self, act: impl FnOnce(&CodeEditor)) {
        if let Some(editor) = self.editor.get_value() {
            act(&editor);
        }
    }

    /// The editor while it is on screen, with its text and the selected byte range.
    pub fn on_screen(self) -> Option<(CodeEditor, String, usize, usize)> {
        let editor = self.editor.get_value()?;
        let code = editor.text()?;
        let selection = editor.selection();
        let at = |end: u32| byte_offset_of_utf16(&code, selection.get(end).as_f64().unwrap_or(0.0) as usize);
        let (start, end) = (at(0), at(1));
        Some((editor, code, start, end))
    }

    /// Applies a text rule to the editor's selection, as one step of its undo history.
    pub fn edit(self, rule: impl FnOnce(&str, usize, usize) -> Edit) {
        if self.status.get_untracked() == RuntimeStatus::Debugging {
            return;
        }
        let Some((editor, before, start, end)) = self.on_screen() else { return };
        let edit = rule(&before, start, end);
        let (removed, added) = editing::difference(&before, &edit.text);
        let units = |text: &str, at: usize| utf16_offset(text, at) as u32;
        editor.focus();
        editor.change(
            units(&before, removed.start),
            units(&before, removed.end),
            added,
            units(&edit.text, edit.start),
            units(&edit.text, edit.end),
            false,
        );
    }

    fn open_search(self) {
        // What is selected is usually what is looked for.
        if let Some((_, code, start, end)) = self.on_screen()
            && start < end
            && !code[start..end].contains('\n')
        {
            self.search.needle.set(code[start..end].to_owned());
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
        } else {
            self.in_editor(CodeEditor::focus);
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
        self.on_screen().map(|(_, _, start, _)| start)
    }

    /// Selects a byte range of the file in the editor and brings it into view.
    fn select_range(self, start: usize, end: usize) {
        // The place is in the editor, which a call's view would cover.
        self.viewed.set(Viewed::Program);
        let Some((editor, code, ..)) = self.on_screen() else { return };
        editor.select(utf16_offset(&code, start) as u32, utf16_offset(&code, end) as u32);
    }

    fn ask_for_line(self) {
        let answer = self.question.line(untrack(|| self.text("Line number")), "");
        spawn_local(async move {
            if let Some(Ok(line)) = answer.await.map(|answer| answer.trim().parse::<u32>()) {
                let start = self.code.with_untracked(|code| search::line_start(code, line));
                self.select_range(start, start);
            }
        });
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
        // Another file means another editor view, which appears with the next frame.
        request_animation_frame(move || request_animation_frame(show));
    }

    pub fn set_code(self, text: String) {
        self.workspace.update(|files| files.set_text(text));
    }

    /// Shows one of the active calls: a function in its own view, module level code in the editor.
    pub fn view_call(self, id: u64) {
        let found = self.debug.with_untracked(|debug| {
            let frame = debug.state.as_ref()?.stack.iter().find(|frame| frame.id == id)?;
            Some((frame.locals.is_none(), frame.filename.clone()))
        });
        let Some((module, filename)) = found else { return };
        if !module {
            self.viewed.set(Viewed::Call(id));
            return;
        }
        if let Some(file) = self.file_named(&filename) {
            self.select_file(file);
        }
        self.viewed.set(Viewed::Program);
    }

    pub fn select_file(self, id: u64) {
        if self.active_file.get_untracked() != id {
            self.workspace.update(|files| files.select(id));
        }
    }

    /// Shows a file from the device, after asking if that would lose work. A ZIP archive is
    /// unpacked into its files.
    pub async fn open_file(self, name: String, bytes: Vec<u8>) {
        let lower = name.to_lowercase();
        if lower.ends_with(".zip") {
            self.import_zip(&name, &bytes).await;
            return;
        }
        let program = lower.ends_with(".py") || lower.ends_with(".pyw");
        if program && bytes.len() > MAX_TEXT_BYTES || bytes.len() > MAX_BINARY_BYTES {
            self.report_file(&name, FileError::TooLarge.message());
            return;
        }
        let content = Content::of(bytes);
        if program && matches!(content, Content::Binary(_)) {
            self.report_file(&name, "This is not a UTF-8 text file.");
            return;
        }
        let question = "A file with this name is open. Replace it? Changes that were not saved are lost.";
        if self.workspace.with_untracked(|files| files.open_would_lose_work(&name, &content)) {
            let question = format!("{name}: {}", untrack(|| self.text(question)));
            if !self.question.confirm(question, "Replace").await {
                return;
            }
        }
        let mut refused = None;
        self.workspace.update(|files| refused = files.open(&name, content).err());
        self.exception.set(None);
        if let Some(error) = refused {
            self.report_file(&name, error.message());
        }
    }

    async fn import_zip(self, archive: &str, bytes: &[u8]) {
        let entries = match zip::entries(bytes) {
            Ok(entries) if entries.is_empty() => {
                self.report_file(archive, "There are no files in this ZIP archive.");
                return;
            }
            Ok(entries) => entries,
            Err(zip::ZipError::Damaged) => {
                self.report_file(archive, "This ZIP file is damaged or not a ZIP file.");
                return;
            }
            Err(zip::ZipError::Unsupported) => {
                self.report_file(archive, "This ZIP file is encrypted or packed in a way that cannot be read here.");
                return;
            }
        };
        let (mut files, mut left) = (Vec::new(), Vec::new());
        for (name, content) in entries {
            match content {
                Some(bytes) => files.push((name, Content::of(bytes))),
                None => left.push(name),
            }
        }
        let loses = self
            .workspace
            .with_untracked(|open| files.iter().any(|(name, content)| open.open_would_lose_work(name, content)));
        if loses {
            let question = "The ZIP archive holds files with the names of open files. Replace them? Changes that were not saved are lost.";
            let question = format!("{archive}: {}", untrack(|| self.text(question)));
            if !self.question.confirm(question, "Replace").await {
                return;
            }
        }
        let mut taken = Taken::default();
        self.workspace.update(|open| taken = open.import(files));
        self.exception.set(None);
        left.extend(taken.refused);
        self.list_files(NOT_KEPT, &left);
    }

    /// A line of the shell naming files, when there are any.
    fn list_files(self, key: &'static str, names: &[String]) {
        if !names.is_empty() {
            let text = untrack(|| self.text(key));
            self.append(ShellStream::System, &format!("{text}: {}\n", names.join(", ")));
        }
    }

    fn new_file(self) {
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
        if !loses_work {
            self.remove_file(id);
            return;
        }
        let question = "Close this file? It is removed from this browser, and there is no other copy of these changes.";
        let yes = self.question.confirm(format!("{name}: {}", untrack(|| self.text(question))), "Close");
        spawn_local(async move {
            if yes.await {
                self.remove_file(id);
            }
        });
    }

    fn remove_file(self, id: u64) {
        // Only the file that was asked about.
        if self.active_file.get_untracked() == id {
            self.workspace.update(Workspace::close);
            self.exception.set(None);
        }
    }

    /// Asks for a name, at once. `false` when the file keeps its old one because the user or the
    /// name said no.
    fn rename_file(self) -> impl Future<Output = bool> {
        let id = self.active_file.get_untracked();
        let old = self.filename.get_untracked();
        let name = self.question.line(untrack(|| self.text("File name")), &old);
        async move {
            let Some(name) = name.await else { return false };
            if self.active_file.get_untracked() != id {
                return false;
            }
            let mut refused = None;
            self.workspace.update(|files| refused = files.rename(name.trim()).err());
            self.exception.set(None);
            if let Some(error) = refused {
                self.report(error.message());
            }
            refused.is_none()
        }
    }

    fn save_file(self) {
        let name = self.filename.get_untracked();
        // A download has no folders.
        let name = name.rsplit('/').next().unwrap_or_default();
        let saved = if self.binary.get_untracked() {
            let data = self.workspace.with_untracked(|files| files.active().data.clone());
            let Some(data) = data else {
                self.report(LOST);
                return;
            };
            browser::download_bytes(name, &data)
        } else {
            browser::download(name, &self.code.get_untracked())
        };
        if saved.is_ok() {
            self.workspace.update(Workspace::mark_kept);
        } else {
            self.report("The browser refused the download.");
        }
    }

    /// Everything at once: the way to take work off a device that has no other copy.
    fn download_all(self) {
        let archive = self.workspace.with_untracked(|open| {
            zip::archive(open.files().iter().filter_map(|file| {
                let content = if file.is_binary() { file.data.as_deref()? } else { file.text.as_bytes() };
                Some((file.name.as_str(), content))
            }))
        });
        if browser::download_bytes("thonny-files.zip", &archive).is_ok() {
            self.workspace.update(Workspace::mark_all_kept);
        } else {
            self.report("The browser refused the download.");
        }
    }

    fn save_as(self) {
        let renamed = self.rename_file();
        spawn_local(async move {
            if renamed.await {
                self.save_file();
            }
        });
    }

    /// Takes over what the program wrote and says what happened to it.
    fn take_files(self, written: Vec<SourceFile>, skipped: Vec<String>) {
        let sent = self.sent.get_value();
        let mut taken = Taken::default();
        self.workspace.update(|files| taken = files.take_written(&sent, written));
        let Taken { written, kept_yours, mut refused } = taken;
        refused.extend(skipped);
        self.list_files("The program wrote", &written);
        self.list_files("Your version was kept, because you changed the file meanwhile", &kept_yours);
        self.list_files(NOT_KEPT, &refused);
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
        let (_, code, start, _) = self.on_screen()?;
        u32::try_from(code[..start].matches('\n').count() + 1).ok()
    }

    fn current_breakpoints(self) -> Breakpoints {
        self.workspace.with_untracked(|files| {
            files.files().iter().map(|file| (file.name.clone(), file.breakpoints.clone())).collect()
        })
    }

    /// Runs the program in the editor, under the debugger when a mode is given.
    fn start_program(self, debug: Option<DebugMode>) {
        let can_block = self.runtime.with_value(|runtime| runtime.as_ref().is_some_and(Runtime::can_block));
        if debug.is_some() && !can_block {
            self.notice.set(Some(browser::cannot_wait_message()));
            return;
        }
        let source = self.code.get_untracked();
        let filename = self.filename.get_untracked();
        self.exception.set(None);
        self.warnings.set(None);
        self.drop_completion();
        self.hide_call_tip();
        // Without isolation the warning stays: the next input() would fail.
        if can_block {
            self.notice.set(None);
        }
        self.globals.set(Vec::new());
        self.close_drawing();
        self.forget_inspection();
        let magic = match debug {
            None => "Run",
            Some(DebugMode::Nicer) => "Debug",
            Some(DebugMode::Faster) => "FastDebug",
        };
        self.append(ShellStream::System, &format!(">>> %{magic} {filename}\n"));

        let files = self.send_files();
        let command = if let Some(mode) = debug {
            let breakpoints = self.current_breakpoints();
            self.debugger.set_value(Some(match mode {
                DebugMode::Nicer => Debugger::new(filename.clone(), breakpoints.clone()),
                DebugMode::Faster => Debugger::faster(filename.clone(), breakpoints.clone()),
            }));
            self.debug.set(DebugView::default());
            self.status.set(RuntimeStatus::Debugging);
            Command::Debug { source, filename, mode, files, breakpoints }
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
            let request = self.debugger.with_value(|debugger| debugger.as_ref().map(Debugger::request));
            if let Some(request) = request {
                self.answer(&request);
            }
        }
        // Another file than before may be running now: one of the user's modules.
        let mut running = None;
        self.debugger.with_value(|debugger| {
            let Some(debugger) = debugger else { return };
            let busy = debugger.is_busy();
            // While a command runs, leave the last state on screen rather than flickering.
            if effect == DebugEffect::Show {
                running = debugger.current().and_then(DebugState::top).map(|frame| frame.filename.clone());
                self.viewed.set(Viewed::Active);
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
        if effect == DebugEffect::Show && !self.debug.with_untracked(|view| view.in_past) {
            self.refresh_inspection();
        }
    }

    /// Whether Python sleeps at a debug state that is also the one on screen.
    pub fn waits_at_a_state(self) -> bool {
        self.stopping.get_value().is_none()
            && !self.waiting_input.get_untracked()
            && self.debugger.with_value(|debugger| {
                debugger.as_ref().is_some_and(|debugger| {
                    debugger.current().is_some() && !debugger.is_busy() && !debugger.is_in_past()
                })
            })
    }

    /// The identity of the open file of that name.
    fn file_named(self, name: &str) -> Option<u64> {
        self.workspace.with_untracked(|files| files.files().iter().find(|file| file.name == name).map(|file| file.id))
    }

    /// A file as Python got it when the program being debugged started.
    pub fn debugged_source(self, name: &str) -> Option<String> {
        self.sent.with_value(|files| files.iter().find(|file| file.name == name).map(|file| file.text.clone()))
    }

    pub fn send(self, command: &Command) {
        let sent = self.runtime.with_value(|runtime| runtime.as_ref().map(|runtime| runtime.send(command)));
        if !matches!(sent, Some(Ok(()))) {
            self.report("The command could not be sent to Python.");
        }
    }

    pub fn answer(self, command: &Command) {
        // A debugged program that was asked something has not taken that message yet.
        if self.asking.get_value() != Asking::No && self.status.get_untracked() == RuntimeStatus::Debugging {
            self.held.set_value(Some(command.clone()));
            return;
        }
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
                self.refresh_inspection();
                let text = untrack(|| self.text("The program was stopped."));
                self.append(ShellStream::System, &format!("\n{text}\n"));
            }
        }
    }

    /// Variables, errors and drawings of a program that was stopped.
    fn forget_results(self) {
        self.globals.set(Vec::new());
        self.exception.set(None);
        self.warnings.set(None);
        self.drop_completion();
        self.hide_call_tip();
        self.notice.set(None);
        self.close_drawing();
        self.forget_inspection();
    }

    fn restart(self) {
        self.stopping.set_value(None);
        self.runtime.set_value(None);
        self.drop_questions();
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
                self.drop_questions();
                self.drop_completion();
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
                if shared_fragment().is_some() {
                    browser::drop_fragment();
                }
                if !self.runtime.with_value(|runtime| runtime.as_ref().is_some_and(Runtime::can_block)) {
                    self.notice.set(Some(browser::cannot_wait_message()));
                }
                self.refresh_inspection();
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
                self.refresh_inspection();
            }
            Event::Inspected(inspection) => self.take_inspection(inspection),
            Event::Completions { id, prefix, items } => self.take_completions(id, &prefix, items),
            Event::Signature { id, label, doc } => self.take_signature(id, label, &doc),
            Event::Warnings { filename, items } => {
                // Not those of a program that is already being stopped.
                if self.stopping.get_value().is_none() {
                    self.warnings.set(Some((filename, items)));
                }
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

fn open_dialog(node: NodeRef<html::Dialog>) {
    if let Some(dialog) = node.get_untracked()
        && !dialog.open()
        && dialog.show_modal().is_ok()
    {
        dialog.set_scroll_top(0);
    }
}

/// The part of the address that holds a shared program, if there is one.
fn shared_fragment() -> Option<String> {
    window().location().hash().ok().filter(|hash| share::is_shared(hash))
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

/// Types into the focused field.
fn insert_at_caret(text: &str) {
    run_editing_command("insertText", text);
}

fn run_editing_command(command: &str, value: &str) {
    if let Ok(document) = document().dyn_into::<web_sys::HtmlDocument>() {
        let _ = document.exec_command_with_show_ui_and_value(command, false, value);
    }
}
