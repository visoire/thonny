//! Our debugger against Thonny 5.0.1's, step by step on the programs of `tests/corpus`.
//!
//! The expectations in `tests/golden` were recorded from the unchanged Thonny tracer by
//! `tools/golden_thonny.py`; see there for the format.

use std::fmt::Write as _;
use std::path::PathBuf;

use thonny_debugger::{Breakpoints, Debugger, Effect, StepCommand};
use thonny_protocol::{Command, DebugMode, DebugState, Event, StepEvent, TextRange};

use crate::Runtime;

const LIMIT: usize = 1500;

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn place(area: Option<TextRange>) -> String {
    area.map_or_else(|| "-".into(), |area| format!("{}:{}-{}:{}", area.line, area.col, area.end_line, area.end_col))
}

fn short(text: &str) -> String {
    // Addresses differ from run to run.
    let mut plain = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("0x") {
        plain.push_str(&rest[..at]);
        plain.push_str("0x?");
        rest = rest[at + 2..].trim_start_matches(|c: char| c.is_ascii_hexdigit());
    }
    plain.push_str(rest);
    let plain = in_order(&plain.replace('\n', "\\n"));
    match plain.char_indices().nth(40) {
        Some((end, _)) => format!("{}…", &plain[..end]),
        None => plain,
    }
}

/// The order of a set's elements differs from process to process.
fn in_order(text: &str) -> String {
    let Some(inner) = text.strip_prefix('{').and_then(|rest| rest.strip_suffix('}')) else { return text.into() };
    if inner.contains(':') {
        return text.into();
    }
    let mut parts: Vec<&str> = inner.split(", ").collect();
    parts.sort_unstable();
    format!("{{{}}}", parts.join(", "))
}

/// Where ours differs from Thonny on purpose.
fn as_thonny_would(program: &str, line: String) -> String {
    // Thonny puts a marker in front of a docstring, which loses it, so that these programs print
    // `None` for `__doc__`. We keep it working.
    match program {
        "03_fizzbuzz" => line.replace("15:6-15:22='Gibt das Wort zu einer Zahl zurück.'", "15:6-15:22=None"),
        "08_klassen" => line.replace("35:19-35:31='Ein Tier mit Namen.'", "35:19-35:31=None"),
        _ => line,
    }
}

fn event_name(event: StepEvent) -> &'static str {
    match event {
        StepEvent::BeforeStatement => "before_statement",
        StepEvent::BeforeStatementAgain => "before_statement_again",
        StepEvent::AfterStatement => "after_statement",
        StepEvent::BeforeExpression => "before_expression",
        StepEvent::BeforeExpressionAgain => "before_expression_again",
        StepEvent::AfterExpression => "after_expression",
    }
}

fn describe(state: &DebugState) -> String {
    let frame = state.top().expect("a state has a frame");
    let mut values = String::new();
    for evaluation in &frame.evaluations {
        let separator = if values.is_empty() { "" } else { "; " };
        let _ = write!(values, "{separator}{}={}", place(Some(evaluation.range)), short(&evaluation.value.repr));
    }
    format!(
        "{} {} {} {} | {} | {values}",
        state.stack.len(),
        frame.code_name,
        event_name(frame.event),
        place(Some(frame.focus)),
        place(frame.root_expression),
    )
}

/// The states shown when `command` is pressed until the program ends.
fn record(source: &str, input: &str, command: StepCommand) -> Option<Vec<String>> {
    let mut runtime = Runtime::start()?;
    runtime.send(&Command::Debug {
        source: source.into(),
        filename: "main.py".into(),
        mode: DebugMode::Nicer,
        files: Vec::new(),
        breakpoints: Breakpoints::new(),
    });
    let mut debugger = Debugger::new("main.py", Breakpoints::new());
    let mut input = input.lines();
    let mut lines = Vec::new();
    loop {
        match runtime.receive() {
            Event::Debug(state) => {
                let mut effect = debugger.on_state(state);
                while effect == Effect::Show {
                    lines.push(describe(debugger.current().expect("shown")));
                    if lines.len() >= LIMIT {
                        return Some(lines);
                    }
                    effect = debugger.issue(command);
                }
                runtime.send(&Command::DebugNext);
            }
            Event::InputRequest => match input.next() {
                Some(line) => runtime.send(&Command::Input { text: line.into() }),
                None => runtime.send(&Command::Eof),
            },
            Event::Finished { .. } => return Some(lines),
            Event::Error { message } => panic!("{message}"),
            _ => {}
        }
    }
}

fn compare(command: StepCommand, name: &str) {
    let mut programs: Vec<PathBuf> = std::fs::read_dir(repository().join("tests/corpus"))
        .expect("the corpus")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "py"))
        .collect();
    programs.sort();
    assert!(programs.len() >= 10, "{programs:?}");

    let mut differences = Vec::new();
    for program in programs {
        let stem = program.file_stem().expect("a name").to_string_lossy().into_owned();
        let source = std::fs::read_to_string(&program).expect("the program").replace("\r\n", "\n");
        let input = std::fs::read_to_string(program.with_extension("stdin")).unwrap_or_default();
        let golden = repository().join(format!("tests/golden/{stem}.{name}.txt"));
        let expected = std::fs::read_to_string(&golden).unwrap_or_else(|error| panic!("{}: {error}", golden.display()));
        let expected: Vec<&str> = expected.lines().collect();

        let Some(actual) = record(&source, &input, command) else { return };
        let actual: Vec<String> = actual.into_iter().map(|line| as_thonny_would(&stem, line)).collect();
        let at = (0..actual.len().max(expected.len()))
            .find(|&at| actual.get(at).map(String::as_str) != expected.get(at).copied());
        if let Some(at) = at {
            differences.push(format!(
                "{stem}: state {at} of {} (Thonny: {})\n  Thonny: {:?}\n  ours:   {:?}",
                actual.len(),
                expected.len(),
                expected.get(at),
                actual.get(at),
            ));
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
fn step_into_shows_what_thonny_shows() {
    compare(StepCommand::StepInto, "step_into");
}

#[test]
fn step_over_shows_what_thonny_shows() {
    compare(StepCommand::StepOver, "step_over");
}
