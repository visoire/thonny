//! The window, on craft-ui and egui. It draws what [`Ide`] holds and passes commands on; what the
//! commands, menus, shortcuts and texts are comes from `thonny-app`, as in the web shell. Only what
//! belongs to the screen is kept here.

mod dialogs;
mod editor;
mod keys;
mod shell;
mod side;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use craft_behavior::placement::Defaults;
use craft_theme::ModeChoice;
use craft_ui::fonts::{OnDemandFonts, SystemCandidates, han_for_locale, on_demand_registered};
use craft_ui::runtime::env::RootEnv;
use craft_ui::runtime::frame::FrameInput;
use craft_ui::shell::app::{AppSpec, ShellApp};
use craft_ui::shell::embed::CloseDecision;
use egui::{Button, Color32, Context, FontId, Ui, vec2};
use thonny_app::menu::{LANGUAGE_MENU, MENUS, MenuItem, toolbar};
use thonny_app::{
    CommandId, Language, Layout, Region, RuntimeStatus, Settings, ShellStream, Theme, UiMode, shortcuts, tr,
};
use thonny_debugger::StepCommand;
use thonny_protocol::{DebugMode, TextRange};

use crate::backend::{find_python, install_runtime};
use crate::ide::{Ide, Refused, Wake};
use crate::picker::Picker;
use crate::places::{data_dir, home_dir, load_settings, save_settings};

use dialogs::{After, Dialog};
use editor::Find;

const APP_ID: &str = "org.thonny.rs";

/// Features the web app has and this one does not have yet. Shown disabled.
fn not_yet(command: CommandId) -> bool {
    use CommandId as C;
    matches!(
        command,
        C::RenameFile
            | C::ToggleHeap
            | C::ToggleInspector
            | C::TogglePlotter
            | C::ToggleFiles
            | C::Options
            | C::Complete
            | C::CallTip
    )
}

/// Commands that only make sense in a browser. Not shown.
fn web_only(command: CommandId) -> bool {
    matches!(command, CommandId::DownloadAll | CommandId::ShareLink)
}

/// The colours of code and of the shell, as in the web app, on backgrounds they are readable on.
#[derive(Clone, Copy)]
struct Colors {
    background: Color32,
    text: Color32,
    muted: Color32,
    error: Color32,
    keyword: Color32,
    builtin: Color32,
    definition: Color32,
    number: Color32,
    string: Color32,
    comment: Color32,
    decorator: Color32,
    /// Behind the place the debugger is at.
    focus: Color32,
    /// Behind names that belong together.
    name: Color32,
    /// Behind what was searched for.
    found: Color32,
}

impl Colors {
    fn new(dark: bool) -> Self {
        let rgb = |value: u32| {
            let [_, red, green, blue] = value.to_be_bytes();
            Color32::from_rgb(red, green, blue)
        };
        if dark {
            Self {
                background: rgb(0x1b1c20),
                text: rgb(0xe8e9ec),
                muted: rgb(0x9da0a8),
                error: rgb(0xff7b72),
                keyword: rgb(0xd3a4f5),
                builtin: rgb(0x6fc7e8),
                definition: rgb(0x8ab4ff),
                number: rgb(0xf0b072),
                string: rgb(0x8fd18f),
                comment: rgb(0x969ca6),
                decorator: rgb(0xe5c07b),
                focus: rgb(0x4d4210),
                name: rgb(0x2d3b52),
                found: rgb(0x3f4d1c),
            }
        } else {
            Self {
                background: rgb(0xffffff),
                text: rgb(0x1d1e21),
                muted: rgb(0x63666e),
                error: rgb(0xb3262b),
                keyword: rgb(0x7a3e9d),
                builtin: rgb(0x0a678f),
                definition: rgb(0x1f4fbf),
                number: rgb(0x9a4b00),
                string: rgb(0x17722f),
                comment: rgb(0x646970),
                decorator: rgb(0x855600),
                focus: rgb(0xfdeaa0),
                name: rgb(0xdfe8f7),
                found: rgb(0xe6f2b8),
            }
        }
    }
}

/// What was picked in a menu or on the toolbar.
#[derive(Clone, Copy)]
enum Choice {
    Command(CommandId),
    Theme(Theme),
    Language(Language),
}

pub struct App {
    ide: Ide,
    /// Where the settings are kept; `None` keeps none.
    data: Option<PathBuf>,
    stored: Settings,
    dialog: Option<Dialog>,
    find: Option<Find>,
    /// A command that works on the editor's own state, applied when it is drawn.
    pending: Option<CommandId>,
    /// Bytes of the active file to select and bring into view, and whether the editor takes the
    /// keyboard.
    select: Option<(usize, usize, bool)>,
    focus_editor: bool,
    focus_shell: bool,
    /// The line the caret is on, from 1.
    caret_line: u32,
    shell_input: String,
    /// The place in the history while going through it.
    history_at: Option<usize>,
    was_waiting: bool,
    /// The call chosen in the stack; `None` follows the program.
    viewed: Option<u64>,
    /// The debugger's place last brought into view.
    shown_place: Option<(u64, TextRange)>,
    /// Closing was confirmed.
    quit: bool,
    /// The language whose forms of Chinese characters the font lookup prefers.
    fonts_for: Option<Language>,
}

impl App {
    pub fn with(ide: Ide, data: Option<PathBuf>) -> Self {
        let stored = ide.settings.clone();
        Self {
            ide,
            data,
            stored,
            dialog: None,
            find: None,
            pending: None,
            select: None,
            focus_editor: true,
            focus_shell: false,
            caret_line: 1,
            shell_input: String::new(),
            history_at: None,
            was_waiting: false,
            viewed: None,
            shown_place: None,
            quit: false,
            fonts_for: None,
        }
    }

    /// Characters the app's own fonts lack, such as Chinese ones, are drawn with the computer's
    /// installed fonts. Nothing is downloaded.
    fn fonts(&mut self, ctx: &Context) {
        let language = self.ide.settings.language;
        // Once a face is loaded it stays; until then the preferred forms may still change.
        let fresh = match self.fonts_for {
            None => true,
            Some(old) => old != language && on_demand_registered(ctx).is_empty(),
        };
        if fresh {
            OnDemandFonts::new(Arc::new(SystemCandidates), han_for_locale(language.tag(), None)).install(ctx);
            self.fonts_for = Some(language);
        }
    }

    /// The app as the program starts it: the stored settings, the system's Python and, when one was
    /// named, that file.
    pub fn start(wake: Wake, file: Option<PathBuf>) -> Self {
        let data = data_dir();
        let settings = data.as_deref().map(load_settings).unwrap_or_default();
        let file = file.and_then(|file| std::path::absolute(file).ok());
        let folder = file
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .or_else(home_dir)
            .unwrap_or_else(|| PathBuf::from("."));
        // Python reads the runtime only from the user's own folder, never from a shared one.
        let runtime = data
            .as_deref()
            .ok_or_else(|| "no folder for the app's data".to_owned())
            .and_then(|data| install_runtime(data).map_err(|error| format!("{}: {error}", data.display())));
        let (python, runtime, problem) = match runtime {
            Ok(runtime) => (find_python(), runtime, None),
            Err(problem) => (None, PathBuf::new(), Some(problem)),
        };
        let mut ide = Ide::new(settings, python, runtime, folder, wake);
        if let Some(problem) = problem {
            ide.shell.push(ShellStream::System, &format!("{problem}\n"));
        }
        if let Some(file) = &file
            && let Err(problem) = ide.documents.open_file(file)
        {
            ide.report_problem(&file.display().to_string(), &problem);
        }
        Self::with(ide, data)
    }

    pub fn ide(&self) -> &Ide {
        &self.ide
    }

    pub fn ide_mut(&mut self) -> &mut Ide {
        &mut self.ide
    }

    fn text(&self, key: &'static str) -> &'static str {
        tr(self.ide.settings.language, key)
    }

    fn enabled(&self, command: CommandId) -> bool {
        command.is_enabled(self.ide.command_status()) && !not_yet(command) && !web_only(command)
    }

    /// Does what a menu entry, button or shortcut stands for.
    pub fn execute(&mut self, command: CommandId) {
        use CommandId as C;
        if !self.enabled(command) || self.ide.settings.apply(command) {
            return;
        }
        match command {
            C::NewFile => {
                self.ide.documents.new_document();
                self.focus_editor = true;
            }
            C::OpenFile => self.dialog = Some(Dialog::open(Picker::new(&self.folder(), ""))),
            C::SaveFile => {
                self.save();
            }
            C::SaveAs => self.save_as(After::Nothing),
            C::CloseFile => {
                if self.ide.documents.active().is_modified() {
                    self.dialog = Some(Dialog::CloseFile);
                } else {
                    self.ide.documents.close();
                }
            }
            C::Undo | C::Redo | C::SelectAll | C::Indent | C::Dedent | C::ToggleComment => self.pending = Some(command),
            C::Find => self.find.get_or_insert_default().focus = true,
            C::GoToLine => self.dialog = Some(Dialog::go_to_line()),
            C::Run => self.run_program(None),
            C::DebugNicer => self.run_program(Some(DebugMode::Nicer)),
            C::DebugFaster => self.run_program(Some(DebugMode::Faster)),
            C::StepOver => self.step(StepCommand::StepOver),
            C::StepInto => self.step(StepCommand::StepInto),
            C::StepOut => self.step(StepCommand::StepOut),
            C::Resume => self.step(StepCommand::Resume),
            C::StepBack => self.step(StepCommand::StepBack),
            C::RunToCursor => {
                self.viewed = None;
                self.ide.run_to_cursor(self.caret_line);
            }
            C::ToggleBreakpoint => self.ide.toggle_breakpoint(self.caret_line),
            C::StopRestart => self.ide.restart(),
            C::Interrupt => self.ide.interrupt(),
            C::SendEof => self.ide.send_eof(),
            C::ClearShell => self.ide.shell.clear(),
            C::About => self.dialog = Some(Dialog::About),
            _ => {}
        }
    }

    fn step(&mut self, command: StepCommand) {
        self.viewed = None;
        self.ide.step(command);
    }

    fn run_program(&mut self, debug: Option<DebugMode>) {
        self.viewed = None;
        self.shown_place = None;
        match self.ide.run(debug) {
            Err(Refused::NeedsName) => self.save_as(After::Run(debug)),
            // The program's output and questions are in the shell.
            Ok(()) if debug.is_none() => self.focus_shell = true,
            Ok(()) | Err(Refused::Busy | Refused::Failed) => {}
        }
    }

    /// Where choosing a file starts.
    fn folder(&self) -> PathBuf {
        let beside = self.ide.documents.active().path.as_deref().and_then(Path::parent);
        beside.unwrap_or_else(|| self.ide.folder()).to_path_buf()
    }

    /// Saves the active file; a new one is asked for its name first.
    fn save(&mut self) {
        if self.ide.documents.active().path.is_none() {
            self.save_as(After::Nothing);
            return;
        }
        let name = self.ide.documents.active().name();
        if let Err(problem) = self.ide.documents.save(None) {
            self.ide.report_problem(&name, &problem);
        }
    }

    fn save_as(&mut self, then: After) {
        let document = self.ide.documents.active();
        let name = if document.path.is_some() { document.name() } else { String::new() };
        self.dialog = Some(Dialog::save_as(Picker::new(&self.folder(), &name), then));
    }

    /// Selects the file and line, as a traceback or the debugger name them.
    fn show_place(&mut self, file: &str, line: u32) {
        if self.ide.show_file(file) {
            let start = thonny_app::search::line_start(&self.ide.documents.active().text, line);
            self.select = Some((start, start, true));
        }
    }

    fn menu_command(&self, ui: &mut Ui, command: CommandId, chosen: &mut Option<Choice>) {
        if web_only(command) {
            return;
        }
        // The web app's longer label names the web app.
        let key = if command == CommandId::About { command.caption() } else { command.label() };
        let checked = self.ide.settings.is_checked(command);
        // A tick, so that colour is not the only sign.
        let label = if checked == Some(true) { format!("✓ {}", self.text(key)) } else { self.text(key).to_owned() };
        let mut button = Button::new(label);
        if let Some(chord) = shortcuts(command, keys::platform()).first() {
            button = button.shortcut_text(chord.label(keys::platform()));
        }
        let response = ui.add_enabled(self.enabled(command), button);
        if not_yet(command) {
            response.clone().on_disabled_hover_text(self.text("Not in the desktop app yet"));
        }
        if response.clicked() {
            *chosen = Some(Choice::Command(command));
            ui.close();
        }
    }

    fn theme_menu(&self, ui: &mut Ui, chosen: &mut Option<Choice>) {
        ui.menu_button(self.text("Theme"), |ui| {
            for (theme, key) in [(Theme::System, "Auto"), (Theme::Light, "Light"), (Theme::Dark, "Dark")] {
                if ui.radio(self.ide.settings.theme == theme, self.text(key)).clicked() {
                    *chosen = Some(Choice::Theme(theme));
                    ui.close();
                }
            }
        });
    }

    fn language_menu(&self, ui: &mut Ui, chosen: &mut Option<Choice>) {
        ui.menu_button(self.text(LANGUAGE_MENU.title), |ui| {
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                for language in Language::ALL {
                    if ui.radio(self.ide.settings.language == language, language.name()).clicked() {
                        *chosen = Some(Choice::Language(language));
                        ui.close();
                    }
                }
            });
        });
    }

    fn tool_button(&self, ui: &mut Ui, command: CommandId, chosen: &mut Option<Choice>) {
        let large = self.ide.settings.mode == UiMode::Simple;
        let size = if large { vec2(72.0, 36.0) } else { vec2(0.0, 24.0) };
        let mut tip = self.text(command.label()).to_owned();
        if let Some(chord) = shortcuts(command, keys::platform()).first() {
            tip = format!("{tip} ({})", chord.label(keys::platform()));
        }
        let button = Button::new(self.text(command.caption())).min_size(size);
        let response = ui.add_enabled(self.enabled(command), button).on_hover_text(tip);
        if response.clicked() {
            *chosen = Some(Choice::Command(command));
        }
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        let mut chosen = None;
        let mode = self.ide.settings.mode;
        if mode == UiMode::Regular {
            egui::MenuBar::new().ui(ui, |ui| {
                for menu in MENUS {
                    ui.menu_button(self.text(menu.title), |ui| {
                        for item in menu.items {
                            match item {
                                MenuItem::Command(command) => self.menu_command(ui, *command, &mut chosen),
                                MenuItem::Separator => {
                                    ui.separator();
                                }
                                MenuItem::Themes => self.theme_menu(ui, &mut chosen),
                                MenuItem::Languages => self.language_menu(ui, &mut chosen),
                            }
                        }
                    });
                }
                self.language_menu(ui, &mut chosen);
            });
        }
        ui.horizontal_wrapped(|ui| {
            for (index, group) in toolbar(mode).iter().enumerate() {
                if index > 0 {
                    ui.separator();
                }
                for command in group.commands {
                    self.tool_button(ui, *command, &mut chosen);
                }
            }
            if mode == UiMode::Simple {
                ui.separator();
                self.language_menu(ui, &mut chosen);
                self.theme_menu(ui, &mut chosen);
                if ui.button(self.text(CommandId::RegularMode.label())).clicked() {
                    chosen = Some(Choice::Command(CommandId::RegularMode));
                }
                if ui.button(self.text(CommandId::About.caption())).clicked() {
                    chosen = Some(Choice::Command(CommandId::About));
                }
            }
        });
        match chosen {
            Some(Choice::Command(command)) => self.execute(command),
            Some(Choice::Theme(theme)) => self.ide.settings.theme = theme,
            Some(Choice::Language(language)) => self.ide.settings.language = language,
            None => {}
        }
    }

    fn status_text(&self) -> &'static str {
        self.text(match self.ide.status {
            RuntimeStatus::Loading => "Loading Python…",
            RuntimeStatus::Unavailable => "Python is not available",
            RuntimeStatus::Idle => "Ready",
            RuntimeStatus::Running => "Running",
            RuntimeStatus::Debugging if self.ide.in_past() => "Looking at an earlier step",
            RuntimeStatus::Debugging => "Debugging",
        })
    }

    fn status_bar(&self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(self.status_text());
            if let Some(version) = self.ide.python_version() {
                ui.separator();
                ui.label(format!("Python {version}"));
            }
            if self.ide.documents.active().is_modified() {
                ui.separator();
                ui.label(self.text("Not saved"));
            }
            ui.separator();
            self.note(ui, "Pre-alpha, partly usable · not a 1:1 copy of Thonny");
        });
    }

    /// A quieter text that can still be read.
    fn note(&self, ui: &mut Ui, key: &'static str) {
        let muted = Colors::new(ui.visuals().dark_mode).muted;
        ui.label(egui::RichText::new(self.text(key)).color(muted));
    }

    fn mono(&self) -> FontId {
        FontId::monospace(f32::from(self.ide.settings.font_size))
    }

    /// Draws one frame.
    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.fonts(&ctx);
        // The craft theme gets the mode in `frame_input`; egui's own widgets are told here.
        ctx.set_theme(match self.ide.settings.theme {
            Theme::System => egui::ThemePreference::System,
            Theme::Light => egui::ThemePreference::Light,
            Theme::Dark => egui::ThemePreference::Dark,
        });
        // The craft theme's link and weak colours are too faint for text.
        ui.visuals_mut().hyperlink_color = Colors::new(ui.visuals().dark_mode).definition;
        // The font size commands have these keys.
        ctx.options_mut(|options| options.zoom_with_keyboard = false);
        if self.dialog.is_none() {
            self.shortcuts(&ctx);
        }
        // A question from the program takes the keyboard.
        if self.ide.waiting_input && !self.was_waiting {
            self.focus_shell = true;
        }
        self.was_waiting = self.ide.waiting_input;
        if self.ide.status != RuntimeStatus::Debugging {
            self.viewed = None;
            self.shown_place = None;
        }

        egui::Panel::top("top").show(ui, |ui| self.top_bar(ui));
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        let settings = &self.ide.settings;
        let debugging = self.ide.status == RuntimeStatus::Debugging;
        let advice = self.ide.exception.is_some() || self.ide.warnings.is_some();
        let layout = Layout::new(settings, debugging, advice, false);
        let (side_width, editor_share) = (settings.side_width, settings.editor_share);
        let side: Vec<_> =
            [Region::RightTop, Region::RightBottom].into_iter().flat_map(|region| layout.in_region(region)).collect();
        if !side.is_empty() {
            let width = if side_width == 0 { 320.0 } else { f32::from(side_width) };
            egui::Panel::right("side")
                .resizable(true)
                .default_size(width.min(ui.available_width() * 0.5))
                .size_range(180.0..=800.0)
                .show(ui, |ui| self.side(ui, &side));
        }
        let shell_share = f32::from(100 - editor_share.min(100)) / 100.0;
        egui::Panel::bottom("shell")
            .resizable(true)
            .default_size(ui.available_height() * shell_share)
            .size_range(90.0..=(ui.available_height() - 120.0).max(90.0))
            .show(ui, |ui| self.shell(ui));
        egui::CentralPanel::default().show(ui, |ui| self.editor(ui));
        self.dialogs(&ctx);

        if self.ide.settings != self.stored {
            self.stored = self.ide.settings.clone();
            if let Some(data) = &self.data
                && let Err(error) = save_settings(data, &self.stored)
            {
                self.ide.shell.push(ShellStream::System, &format!("{}: {error}\n", data.display()));
            }
        }
    }
}

impl ShellApp for App {
    fn frame_input(&mut self) -> FrameInput {
        let mode = match self.ide.settings.theme {
            Theme::System => ModeChoice::System,
            Theme::Light => ModeChoice::Light,
            Theme::Dark => ModeChoice::Dark,
        };
        FrameInput::new(RootEnv::new().mode(mode))
    }

    fn ui(&mut self, ui: &mut Ui) {
        self.show(ui);
    }

    fn logic(&mut self, ctx: &Context) {
        if self.ide.poll() {
            ctx.request_repaint();
        }
    }

    fn close_requested(&mut self) -> CloseDecision {
        if self.quit || !self.ide.documents.any_modified() {
            CloseDecision::Close
        } else {
            self.dialog = Some(Dialog::Quit);
            CloseDecision::Hold
        }
    }
}

/// Opens the window; `file` is opened in it.
pub fn run(file: Option<PathBuf>) -> ExitCode {
    let spec = AppSpec::new(APP_ID, "Thonny (pre-alpha)", Defaults::new([1100.0, 750.0], [700.0, 480.0]));
    let made = craft_ui::shell::app::run(spec, move |ctx| {
        let ctx = ctx.clone();
        App::start(Arc::new(move || ctx.request_repaint()), file)
    });
    match made {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("the window could not be opened: {error}");
            ExitCode::FAILURE
        }
    }
}
