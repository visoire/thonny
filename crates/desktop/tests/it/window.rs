//! The window without a screen: real frames, real key presses, a real Python. What it looks like
//! is not checked here.

use std::path::Path;
use std::time::{Duration, Instant};

use craft_ui::shell::app::ShellApp;
use craft_ui::shell::embed::CloseDecision;
use egui::{Context, Event, Key, Modifiers, Pos2, RawInput, Rect, vec2};
use thonny_app::{CommandId, Language, RuntimeStatus, UiMode};
use thonny_desktop::window::App;

use super::{Folder, LONGEST, ide, printed, shown};

struct Screen {
    context: Context,
    app: App,
    time: f64,
}

impl Screen {
    fn new(folder: &Folder) -> Option<Self> {
        Self::with_file(folder, None)
    }

    /// As when the app is started with a file.
    fn with_file(folder: &Folder, file: Option<&Path>) -> Option<Self> {
        let mut ide = ide(folder)?;
        if let Some(file) = file {
            ide.documents.open_file(file).unwrap();
        }
        let app = App::with(ide, None);
        let mut screen = Self { context: Context::default(), app, time: 0.0 };
        // The first frames lay the window out and give the editor the keyboard.
        screen.frames(3);
        Some(screen)
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 1.0 / 60.0;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
            time: Some(self.time),
            focused: true,
            events,
            ..RawInput::default()
        };
        self.app.ide_mut().poll();
        self.context.run_ui(input, |ui| self.app.show(ui)).drop_without_applying_deltas();
    }

    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.frame(Vec::new());
        }
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            let held = if pressed { modifiers } else { Modifiers::NONE };
            let event = Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
            self.frame(vec![Event::ModifiersChanged(held), event]);
        }
        self.frames(1);
    }

    fn type_text(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.to_owned())]);
    }

    fn until(&mut self, what: &str, done: impl Fn(&App) -> bool) {
        let end = Instant::now() + LONGEST;
        while !done(&self.app) {
            assert!(Instant::now() < end, "waited in vain for {what}; the shell shows:\n{}", shown(self.app.ide()));
            std::thread::sleep(Duration::from_millis(10));
            self.frames(1);
        }
        self.frames(2);
    }

    fn until_idle(&mut self) {
        self.until("Python", |app| app.ide().status == RuntimeStatus::Idle);
    }

    fn code(&self) -> &str {
        &self.app.ide().documents.active().text
    }

    fn output(&self) -> String {
        printed(self.app.ide(), thonny_app::ShellStream::Out)
    }
}

#[test]
fn typed_code_is_indented_and_f5_saves_and_runs_it() {
    let folder = Folder::new("window-type");
    let path = folder.file("main.py", "");
    let Some(mut screen) = Screen::with_file(&folder, Some(&path)) else { return };

    screen.type_text("def f():");
    screen.key(Key::Enter, Modifiers::NONE);
    screen.type_text("return 7");
    screen.key(Key::Enter, Modifiers::NONE);
    screen.key(Key::Tab, Modifiers::SHIFT);
    screen.type_text("print(f())");
    assert_eq!(screen.code(), "def f():\n    return 7\nprint(f())");
    // Tab indents, here by one step.
    screen.key(Key::Enter, Modifiers::NONE);
    screen.key(Key::Tab, Modifiers::NONE);
    assert!(screen.code().ends_with("print(f())\n    "), "{:?}", screen.code());
    screen.key(Key::Backspace, Modifiers::NONE);

    screen.key(Key::F5, Modifiers::NONE);
    screen.until("the output", |app| printed(app.ide(), thonny_app::ShellStream::Out) == "7\n");
    screen.until_idle();
    assert!(std::fs::read_to_string(&path).unwrap().starts_with("def f():"), "saved before running");
}

#[test]
fn input_and_the_prompt_are_answered_in_the_shell() {
    let folder = Folder::new("window-shell");
    let path = folder.file("main.py", "name = input('Name? ')\nprint('Hallo ' + name)\n");
    let Some(mut screen) = Screen::new(&folder) else { return };
    screen.app.ide_mut().documents.open_file(&path).unwrap();
    screen.frames(2);

    screen.key(Key::F5, Modifiers::NONE);
    screen.until("the question", |app| app.ide().waiting_input);
    screen.type_text("Ada");
    screen.key(Key::Enter, Modifiers::NONE);
    screen.until_idle();
    assert!(screen.output().ends_with("Hallo Ada\n"), "{}", shown(screen.app.ide()));

    screen.type_text("len(name) * 14");
    screen.key(Key::Enter, Modifiers::NONE);
    screen.until("the result", |app| printed(app.ide(), thonny_app::ShellStream::Out).ends_with("42\n"));
    screen.until_idle();
    // A block runs only after an empty line.
    screen.type_text("for i in range(2):");
    screen.key(Key::Enter, Modifiers::NONE);
    screen.type_text("print(i)");
    screen.key(Key::Enter, Modifiers::NONE);
    assert_eq!(screen.app.ide().history.len(), 1, "not run yet");
    screen.key(Key::Enter, Modifiers::NONE);
    screen.until("the loop", |app| printed(app.ide(), thonny_app::ShellStream::Out).ends_with("0\n1\n"));
    screen.until_idle();
    // Up brings the last entry back.
    screen.app.ide_mut().shell.clear();
    screen.key(Key::ArrowUp, Modifiers::NONE);
    screen.key(Key::ArrowUp, Modifiers::NONE);
    assert_eq!(screen.app.ide().history.last().map(String::as_str), Some("for i in range(2):\n    print(i)"));
}

#[test]
fn the_debugger_is_driven_by_its_keys() {
    let folder = Folder::new("window-debug");
    let path = folder.file("main.py", "def f(x):\n    return x + 1\na = f(1)\nb = f(a)\nprint(b)\n");
    let Some(mut screen) = Screen::new(&folder) else { return };
    screen.app.ide_mut().documents.open_file(&path).unwrap();
    screen.app.ide_mut().toggle_breakpoint(4);
    screen.frames(2);
    let can_step = |app: &App| app.ide().command_status().can_step;

    screen.key(Key::F5, Modifiers::CTRL);
    screen.until("the first stop", can_step);
    let line = |app: &App| app.ide().debug_state().and_then(|state| state.top()).map(|frame| frame.focus.line);
    // As in Thonny, a session with breakpoints starts by running to the first one.
    assert_eq!(line(&screen.app), Some(4));
    // Stepping goes into the call.
    for _ in 0..20 {
        screen.key(Key::F7, Modifiers::NONE);
        screen.until("a step", |app| can_step(app) || app.ide().status == RuntimeStatus::Idle);
        if line(&screen.app) == Some(2) {
            break;
        }
    }
    assert_eq!(line(&screen.app), Some(2), "inside f");
    // The program cannot be typed into meanwhile.
    let before = screen.code().to_owned();
    screen.type_text("x");
    assert_eq!(screen.code(), before);
    screen.key(Key::F8, Modifiers::NONE);
    screen.until_idle();
    assert_eq!(screen.output(), "3\n");
}

#[test]
fn a_new_program_is_named_before_it_runs() {
    let folder = Folder::new("window-new");
    let Some(mut screen) = Screen::new(&folder) else { return };
    screen.type_text("print(6 * 7)");
    screen.key(Key::F5, Modifiers::NONE);
    screen.type_text("neu");
    screen.key(Key::Enter, Modifiers::NONE);
    screen.until("the output", |app| printed(app.ide(), thonny_app::ShellStream::Out) == "42\n");
    screen.until_idle();
    assert_eq!(std::fs::read_to_string(folder.0.join("neu.py")).unwrap().trim_end(), "print(6 * 7)");
}

/// Windows always has a Chinese font; other systems may not.
#[cfg(windows)]
#[test]
fn chinese_is_drawn_with_the_computers_fonts() {
    let folder = Folder::new("window-fonts");
    let Some(mut screen) = Screen::new(&folder) else { return };
    screen.app.ide_mut().settings.language = Language::ChineseSimplified;
    screen.frames(8);
    let font = egui::FontId::default();
    assert!(screen.context.fonts_mut(|fonts| fonts.has_glyph(&font, '\u{4e2d}')));
}

#[test]
fn every_language_mode_and_dialog_draws_and_unsaved_changes_hold_the_window() {
    let folder = Folder::new("window-draw");
    folder.file("andere.py", "pass\n");
    let Some(mut screen) = Screen::new(&folder) else { return };
    assert_eq!(screen.app.close_requested(), CloseDecision::Close);
    screen.type_text("class A:\n    def f(self):\n        return 1 /\n");
    assert_eq!(screen.app.close_requested(), CloseDecision::Hold, "unsaved changes");
    screen.key(Key::Escape, Modifiers::NONE);

    screen.app.ide_mut().settings.show_outline = true;
    for mode in [UiMode::Simple, UiMode::Regular] {
        for language in Language::ALL {
            let settings = &mut screen.app.ide_mut().settings;
            (settings.mode, settings.language) = (mode, language);
            screen.frames(2);
        }
    }
    screen.app.ide_mut().settings.language = Language::English;
    for command in [CommandId::About, CommandId::GoToLine, CommandId::OpenFile, CommandId::SaveAs, CommandId::CloseFile]
    {
        screen.app.execute(command);
        screen.frames(3);
        screen.key(Key::Escape, Modifiers::NONE);
    }
    screen.app.execute(CommandId::Find);
    screen.frames(2);
    screen.type_text("return");
    screen.key(Key::Enter, Modifiers::NONE);
    screen.key(Key::Escape, Modifiers::NONE);
    // Undo takes the typing back.
    let typed = screen.code().to_owned();
    screen.app.execute(CommandId::Undo);
    screen.frames(3);
    assert_ne!(screen.code(), typed);
    screen.app.execute(CommandId::Redo);
    screen.frames(3);
    assert_eq!(screen.code(), typed);
}
