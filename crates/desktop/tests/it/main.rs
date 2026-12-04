//! The desktop app without its window, with a real Python.
//!
//! Needs a Python 3.10 or newer. Without one the tests say so and pass, unless
//! `THONNY_REQUIRE_PYTHON` is set, as it is in CI.

// Helpers here fail a test the way tests do; clippy.toml's test exemption does not reach them.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers fail by panicking")]

#[cfg(feature = "gui")]
mod window;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use thonny_app::{Language, RuntimeStatus, Settings, ShellStream};
use thonny_debugger::StepCommand;
use thonny_desktop::backend::{find_python, install_runtime};
use thonny_desktop::documents::{Documents, Problem};
use thonny_desktop::ide::{Ide, Refused};
use thonny_protocol::DebugMode;

const LONGEST: Duration = Duration::from_secs(30);

/// A folder of the test's own, removed afterwards.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        // As the app and Python will name it.
        Self(std::path::absolute(path).unwrap())
    }

    fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn ide(folder: &Folder) -> Option<Ide> {
    let Some(python) = find_python() else {
        assert!(std::env::var_os("THONNY_REQUIRE_PYTHON").is_none(), "no usable Python found");
        eprintln!("SKIPPED: no usable Python found");
        return None;
    };
    let runtime = install_runtime(&folder.0.join("app-data")).unwrap();
    let settings = Settings { language: Language::English, ..Settings::default() };
    let mut ide = Ide::new(settings, Some(python), runtime, folder.0.clone(), Arc::new(|| {}));
    until(&mut ide, |ide| ide.status == RuntimeStatus::Idle);
    Some(ide)
}

fn shown(ide: &Ide) -> String {
    ide.shell.chunks().map(|chunk| chunk.text.as_str()).collect()
}

fn printed(ide: &Ide, stream: ShellStream) -> String {
    ide.shell.chunks().filter(|chunk| chunk.stream == stream).map(|chunk| chunk.text.as_str()).collect()
}

/// Handles messages until `done`.
fn until(ide: &mut Ide, done: impl Fn(&Ide) -> bool) {
    let end = Instant::now() + LONGEST;
    while !done(ide) {
        assert!(Instant::now() < end, "waited in vain; the shell shows:\n{}", shown(ide));
        ide.wait(Duration::from_millis(100));
    }
}

fn idle(ide: &Ide) -> bool {
    ide.status == RuntimeStatus::Idle
}

fn global<'a>(ide: &'a Ide, name: &str) -> Option<&'a str> {
    ide.globals.iter().find(|variable| variable.name == name).map(|variable| variable.value.repr.as_str())
}

#[test]
fn a_saved_program_runs_in_its_folder_and_the_shell_goes_on_with_its_names() {
    let folder = Folder::new("run");
    folder.file("helfer.py", "def doppelt(x):\n    return 2 * x\n");
    // A file named like a module the runtime uses must not get in its way.
    folder.file("ast.py", "raise SystemExit('shadowed')\n");
    let path = folder.file("main.py", "import helfer, os\nwert = helfer.doppelt(21)\nwhere = os.path.basename(__file__)\nopen('out.txt', 'w').write(str(wert))\nprint(wert)\n");
    let Some(mut ide) = ide(&folder) else { return };
    ide.documents.open_file(&path).unwrap();

    ide.run(None).unwrap();
    until(&mut ide, idle);
    assert_eq!(printed(&ide, ShellStream::Out), "42\n", "{}", shown(&ide));
    assert_eq!(global(&ide, "where"), Some("'main.py'"));
    assert_eq!(std::fs::read_to_string(folder.0.join("out.txt")).unwrap(), "42");

    ide.submit("wert + 1");
    until(&mut ide, idle);
    assert!(printed(&ide, ShellStream::Out).ends_with("43\n"), "{}", shown(&ide));
    assert_eq!(ide.history, ["wert + 1"]);
}

#[test]
fn input_is_answered_and_unsaved_changes_are_saved_before_running() {
    let folder = Folder::new("input");
    let path = folder.file("main.py", "pass\n");
    let Some(mut ide) = ide(&folder) else { return };
    ide.documents.open_file(&path).unwrap();
    ide.documents.active_mut().text = "name = input('Name? ')\nprint('Hallo ' + name)\n".to_owned();

    ide.run(None).unwrap();
    assert!(std::fs::read_to_string(&path).unwrap().contains("input("), "saved first");
    until(&mut ide, |ide| ide.waiting_input);
    ide.submit("Ada Grüße");
    until(&mut ide, idle);
    assert!(printed(&ide, ShellStream::Out).ends_with("Hallo Ada Grüße\n"), "{}", shown(&ide));
}

#[test]
fn a_computing_and_a_sleeping_program_can_be_interrupted_and_stopped() {
    let folder = Folder::new("stop");
    let path = folder.file("main.py", "x = 7\nprint('los')\nwhile True:\n    pass\n");
    let Some(mut ide) = ide(&folder) else { return };
    ide.documents.open_file(&path).unwrap();

    ide.run(None).unwrap();
    until(&mut ide, |ide| printed(ide, ShellStream::Out).contains("los"));
    ide.interrupt();
    until(&mut ide, idle);
    assert!(printed(&ide, ShellStream::Err).contains("KeyboardInterrupt"), "{}", shown(&ide));
    assert_eq!(global(&ide, "x"), Some("7"), "Interrupt keeps what Python knows");

    ide.shell.clear();
    ide.submit("import time; print('schlafe'); time.sleep(600)");
    until(&mut ide, |ide| printed(ide, ShellStream::Out).contains("schlafe"));
    let asked = Instant::now();
    ide.interrupt();
    until(&mut ide, idle);
    assert!(asked.elapsed() < Duration::from_secs(10), "a sleeping program wakes");

    ide.run(None).unwrap();
    until(&mut ide, |ide| printed(ide, ShellStream::Out).contains("los"));
    ide.restart();
    until(&mut ide, idle);
    assert!(ide.globals.is_empty());
    ide.submit("print('x' in dir())");
    until(&mut ide, idle);
    assert!(printed(&ide, ShellStream::Out).ends_with("False\n"), "{}", shown(&ide));
}

#[test]
fn the_debugger_steps_into_a_module_beside_the_program_and_stops_at_breakpoints() {
    let folder = Folder::new("debug");
    folder.file("helfer.py", "def doppelt(x):\n    return 2 * x\n");
    let path = folder.file("main.py", "import helfer\na = helfer.doppelt(4)\nb = a + 1\nprint(b)\n");
    let Some(mut ide) = ide(&folder) else { return };
    ide.documents.open_file(&path).unwrap();

    ide.run(Some(DebugMode::Nicer)).unwrap();
    assert_eq!(ide.run(None), Err(Refused::Busy));
    let can_step = |ide: &Ide| ide.command_status().can_step;
    let mut files = std::collections::BTreeSet::new();
    for _ in 0..60 {
        until(&mut ide, |ide| can_step(ide) || idle(ide));
        if idle(&ide) {
            break;
        }
        let name = ide.debug_state().unwrap().top().unwrap().filename.clone();
        assert_eq!(ide.documents.active().name(), name, "the running file is shown");
        assert!(ide.debugged_source(&name).is_some());
        files.insert(name);
        ide.step(StepCommand::StepInto);
    }
    assert_eq!(files.into_iter().collect::<Vec<_>>(), ["helfer.py", "main.py"]);
    until(&mut ide, idle);
    assert_eq!(global(&ide, "b"), Some("9"));

    // A breakpoint set in the program is where the faster debugger stops first.
    ide.documents.open_file(&path).unwrap();
    ide.toggle_breakpoint(3);
    ide.run(Some(DebugMode::Faster)).unwrap();
    until(&mut ide, can_step);
    assert_eq!(ide.debug_state().unwrap().top().unwrap().focus.line, 3);
    ide.step(StepCommand::Resume);
    until(&mut ide, idle);
    assert_eq!(global(&ide, "b"), Some("9"));
}

#[test]
fn likely_mistakes_are_reported_before_the_program_runs() {
    let folder = Folder::new("warnings");
    let path = folder.file("main.py", "x = 1\nx == 2\n");
    let Some(mut ide) = ide(&folder) else { return };
    ide.documents.open_file(&path).unwrap();
    ide.run(None).unwrap();
    until(&mut ide, |ide| ide.status == RuntimeStatus::Idle && ide.warnings.is_some());
    let (file, found) = ide.warnings.clone().unwrap();
    assert_eq!(file, "main.py");
    assert_eq!(found.iter().map(|warning| warning.line).collect::<Vec<_>>(), [2]);
    assert_eq!(found[0].key, thonny_app::assist::ONLY_COMPARES);
}

#[test]
fn errors_name_the_file_and_a_new_program_needs_a_name() {
    let folder = Folder::new("error");
    let path = folder.file("main.py", "def f():\n    return 1 / 0\n\nf()\n");
    let Some(mut ide) = ide(&folder) else { return };
    assert_eq!(ide.run(None), Err(Refused::NeedsName));
    ide.documents.open_file(&path).unwrap();
    ide.run(None).unwrap();
    until(&mut ide, idle);
    let error = ide.exception.clone().unwrap();
    assert_eq!(
        (error.type_name.as_str(), error.filename.as_deref(), error.line),
        ("ZeroDivisionError", Some("main.py"), Some(2))
    );
    assert!(printed(&ide, ShellStream::Err).contains("File \"main.py\", line 2"), "{}", shown(&ide));
    // Python ending by itself is said, and Stop brings a new one.
    ide.submit("import os; os._exit(3)");
    until(&mut ide, |ide| ide.status == RuntimeStatus::Unavailable);
    ide.restart();
    until(&mut ide, idle);
}

#[test]
fn files_are_saved_whole_keep_their_line_ends_and_refuse_what_is_not_text() {
    let folder = Folder::new("files");
    let windows = folder.file("a.py", "\u{feff}x = 1\r\ny = 2\r\n");
    let mut documents = Documents::default();
    documents.open_file(&windows).unwrap();
    assert_eq!(documents.all().len(), 1, "the untouched empty tab is used");
    assert_eq!(documents.active().text, "x = 1\ny = 2\n");
    assert!(!documents.active().is_modified());
    documents.active_mut().text.push_str("z = 3\n");
    assert!(documents.any_modified());
    documents.save(None).unwrap();
    assert_eq!(std::fs::read(&windows).unwrap(), b"x = 1\r\ny = 2\r\nz = 3\r\n");

    documents.new_document();
    documents.active_mut().text = "neu\n".to_owned();
    // Saved over the open file: one tab of it remains, with the new text.
    documents.save(Some(&windows)).unwrap();
    assert_eq!(documents.all().len(), 1);
    assert_eq!(documents.active().name(), "a.py");

    let binary = folder.0.join("bild.bin");
    std::fs::write(&binary, [0xff, 0x00]).unwrap();
    assert_eq!(documents.open_file(&binary), Err(Problem::NotText));
    assert!(documents.open_file(&folder.0.join("fehlt.py")).is_err());
    assert!(documents.save(Some(&folder.0.join("no-such-folder/b.py"))).is_err());
    assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 2, "nothing half written is left");

    // What a program writes shows up, unless the tab has changes of its own.
    std::fs::write(&windows, "von Python\n").unwrap();
    documents.reload_unchanged();
    assert_eq!(documents.active().text, "von Python\n");
    documents.active_mut().text = "meins\n".to_owned();
    std::fs::write(&windows, "wieder Python\n").unwrap();
    documents.reload_unchanged();
    assert_eq!(documents.active().text, "meins\n");
    documents.close();
    assert_eq!(documents.active().name(), "<untitled>");
}
