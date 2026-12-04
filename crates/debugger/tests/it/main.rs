//! The real Python runtime (`python/thonny_rt`, over stdio) driving the real debugger.
//!
//! Needs a Python 3.10 or newer. Without one the tests say so and pass, unless
//! `THONNY_REQUIRE_PYTHON` is set, as it is in CI.

// Helpers here fail a test the way tests do; clippy.toml's test exemption does not reach them.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers fail by panicking")]

mod golden;

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command as Process, Stdio};

use thonny_debugger::{Breakpoints, Debugger, Effect, StepCommand, expression_box};
use thonny_protocol::{Command, DebugMode, Draw, Event, RunStatus, decode, encode};

struct Runtime {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Runtime {
    fn start() -> Option<Self> {
        Self::start_with(&[])
    }

    fn start_with(options: &[&str]) -> Option<Self> {
        let python_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../python");
        for candidate in ["python3", "python", "py"] {
            // Windows has `python` aliases that only print an advertisement for the Store.
            let probe = Process::new(candidate).arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status();
            if !probe.is_ok_and(|status| status.success()) {
                continue;
            }
            let spawned = Process::new(candidate)
                .args(["-B", "-m", "thonny_rt"])
                .args(options)
                .current_dir(&python_dir)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn();
            let Ok(mut child) = spawned else { continue };
            let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else {
                continue;
            };
            let mut runtime = Self { child, input, output: BufReader::new(output) };
            // A store alias or an old Python exits without greeting.
            if matches!(runtime.try_receive(), Some(Event::Ready { .. })) {
                return Some(runtime);
            }
        }
        assert!(std::env::var_os("THONNY_REQUIRE_PYTHON").is_none(), "no usable Python found");
        eprintln!("SKIPPED: no usable Python found");
        None
    }

    fn send(&mut self, command: &Command) {
        writeln!(self.input, "{}", encode(command).unwrap()).unwrap();
        self.input.flush().unwrap();
    }

    fn try_receive(&mut self) -> Option<Event> {
        let mut line = String::new();
        if self.output.read_line(&mut line).ok()? == 0 {
            return None;
        }
        Some(decode(&line).unwrap_or_else(|error| panic!("{error}: {line}")))
    }

    fn receive(&mut self) -> Event {
        self.try_receive().expect("the runtime closed its output")
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A debug session: the runtime, the debugger and what the program printed.
struct Session {
    runtime: Runtime,
    debugger: Debugger,
    output: String,
    finished: Option<(RunStatus, Vec<(String, String)>)>,
}

impl Session {
    fn debug(source: &str) -> Option<Self> {
        let mut runtime = Runtime::start()?;
        runtime.send(&Command::Debug {
            source: source.into(),
            filename: "main.py".into(),
            mode: DebugMode::Nicer,
            files: Vec::new(),
            breakpoints: Breakpoints::new(),
        });
        let debugger = Debugger::new("main.py", Breakpoints::new());
        let mut session = Self { runtime, debugger, output: String::new(), finished: None };
        session.pump();
        Some(session)
    }

    /// Reads events until the debugger shows a state or the program ends.
    fn pump(&mut self) {
        loop {
            match self.runtime.receive() {
                Event::Debug(state) => match self.debugger.on_state(state) {
                    Effect::Show => return,
                    _ => self.runtime.send(&Command::DebugNext),
                },
                Event::Stdout { text } => self.output.push_str(&text),
                Event::Finished { status, globals, .. } => {
                    let globals = globals.into_iter().map(|variable| (variable.name, variable.value.repr)).collect();
                    self.finished = Some((status, globals));
                    return;
                }
                other => panic!("unexpected event: {other:?}"),
            }
        }
    }

    fn step(&mut self, command: StepCommand) {
        match self.debugger.issue(command) {
            Effect::RequestNext => {
                self.runtime.send(&Command::DebugNext);
                self.pump();
            }
            Effect::Show => {}
            Effect::Ignore => panic!("{command:?} was ignored"),
        }
    }

    fn box_text(&self, source: &str) -> Option<String> {
        let frame = self.debugger.current()?.top()?;
        expression_box(source, frame).map(|shown| shown.text())
    }

    fn global<'a>(globals: &'a [(String, String)], name: &str) -> Option<&'a str> {
        globals.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
    }
}

#[test]
fn stepping_into_an_expression_fills_the_box_value_by_value() {
    let source = "breite = 3\nfläche = breite * (4 + 1)\nprint(fläche)\n";
    let Some(mut session) = Session::debug(source) else { return };

    let mut boxes = Vec::new();
    for _ in 0..200 {
        if session.finished.is_some() {
            break;
        }
        if let Some(text) = session.box_text(source)
            && boxes.last() != Some(&text)
        {
            boxes.push(text);
        }
        session.step(StepCommand::StepInto);
    }

    let position = |wanted: &str| boxes.iter().position(|text| text == wanted);
    let before = position("breite * (4 + 1)").expect("the untouched expression");
    let left = position("3 * (4 + 1)").expect("the left operand replaced");
    // Python's AST ranges leave the parentheses outside the sum, so they stay around its value.
    let right = position("3 * (5)").expect("the sum replaced");
    assert!(before < left && left < right, "{boxes:?}");

    let (status, globals) = session.finished.expect("the program ends");
    assert_eq!(status, RunStatus::Ok);
    assert_eq!(Session::global(&globals, "fläche"), Some("15"));
    assert_eq!(session.output, "15\n");
}

#[test]
fn step_over_passes_recursion_and_step_back_returns() {
    let source = "def fakultaet(n):\n    if n <= 1:\n        return 1\n    return n * fakultaet(n - 1)\n\n\
                  ergebnis = fakultaet(4)\nprint(ergebnis)\n";
    let Some(mut session) = Session::debug(source) else { return };
    let line = |session: &Session| session.debugger.current().unwrap().top().unwrap().focus.line;

    assert_eq!(line(&session), 1);
    session.step(StepCommand::StepOver);
    // The `def` statement leaves an after-state before the next line.
    while line(&session) < 6 {
        session.step(StepCommand::StepOver);
    }
    let depth = session.debugger.current().unwrap().stack.len();
    while session.debugger.current().is_some_and(|state| state.top().unwrap().focus.line == 6) {
        session.step(StepCommand::StepOver);
        assert_eq!(session.debugger.current().unwrap().stack.len(), depth, "the callee stays hidden");
    }
    assert_eq!(line(&session), 7);

    session.step(StepCommand::StepBack);
    assert_eq!(line(&session), 6);
    assert!(session.debugger.is_in_past());
}

#[test]
fn stepping_into_recursion_stacks_one_frame_per_call() {
    let source = "def summe(n):\n    if n == 0:\n        return 0\n    return n + summe(n - 1)\n\nsumme(3)\n";
    let Some(mut session) = Session::debug(source) else { return };

    let mut deepest = 0;
    for _ in 0..500 {
        if session.finished.is_some() {
            break;
        }
        deepest = deepest.max(session.debugger.current().map_or(0, |state| state.stack.len()));
        session.step(StepCommand::StepInto);
    }
    assert_eq!(deepest, 5, "the module and four calls of summe");
    assert_eq!(session.finished.map(|finished| finished.0), Some(RunStatus::Ok));
}

/// What the object inspector is told is written by hand in Python too.
#[test]
fn the_runtime_describes_objects_as_the_rust_types_read_them() {
    let Some(mut runtime) = Runtime::start() else { return };
    let source = "zahlen = [1, 2.5]\nwoerter = {'a': zahlen}\ntext = 'hallo'\n\ndef f():\n    pass\n";
    runtime.send(&Command::Run { source: source.into(), filename: "main.py".into(), files: Vec::new() });
    let Event::Finished { globals, .. } = runtime.receive() else { panic!("the program prints nothing") };
    assert_eq!(globals.len(), 4);

    for variable in globals {
        let id = variable.value.id;
        runtime.send(&Command::Inspect { object: Some(id), attributes: true, heap: true });
        let Event::Inspected(inspection) = runtime.receive() else { panic!("no answer for {}", variable.name) };
        assert_eq!(inspection.object_id, Some(id));
        assert!(inspection.heap.unwrap().iter().any(|value| value.id == id));
        let object = inspection.object.unwrap();
        assert!(object.attributes.is_some());
        match variable.name.as_str() {
            "zahlen" => assert_eq!(object.elements.unwrap().len(), 2),
            "woerter" => assert_eq!(object.entries.unwrap().len(), 1),
            "text" => assert_eq!(object.text.as_deref(), Some("hallo")),
            _ => assert!(object.source.unwrap().starts_with("def f()")),
        }
    }
}

/// The drawing steps are written by hand in Python and read by the Rust types: every kind must fit.
#[test]
fn every_drawing_step_of_the_turtle_module_can_be_read() {
    let Some(mut runtime) = Runtime::start_with(&["--graphics"]) else { return };
    let source = "import turtle\n\
                  turtle.speed(0)\n\
                  turtle.bgcolor('light blue')\n\
                  turtle.begin_fill()\n\
                  for _ in range(3):\n    turtle.forward(30)\n    turtle.left(120)\n\
                  turtle.end_fill()\n\
                  turtle.dot(5, 'red')\n\
                  turtle.write('Hallo', font=('Arial', 10, 'bold'))\n\
                  turtle.stamp()\n\
                  turtle.clear()\n\
                  turtle.clearscreen()\n";
    runtime.send(&Command::Run { source: source.into(), filename: "main.py".into(), files: Vec::new() });
    let mut seen = std::collections::BTreeSet::new();
    loop {
        match runtime.receive() {
            Event::Draw { ops } => {
                for op in ops {
                    seen.insert(match op {
                        Draw::Line { .. } => "line",
                        Draw::Dot { .. } => "dot",
                        Draw::Text { .. } => "text",
                        Draw::FillStart { .. } => "fill_start",
                        Draw::Fill { .. } => "fill",
                        Draw::Stamp { .. } => "stamp",
                        Draw::Turtle { .. } => "turtle",
                        Draw::Clear { .. } => "clear",
                        Draw::Background { .. } => "background",
                        Draw::Reset => "reset",
                    });
                }
            }
            Event::Finished { status, exception, .. } => {
                assert_eq!(status, RunStatus::Ok, "{exception:?}");
                break;
            }
            Event::Error { message } => panic!("{message}"),
            _ => {}
        }
    }
    assert_eq!(seen.len(), 10, "{seen:?}");
}
