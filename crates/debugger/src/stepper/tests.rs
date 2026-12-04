use std::collections::BTreeSet;

use super::*;
use thonny_protocol::{Command, FastStep, Variable};

const FILE: &str = "main.py";

fn range(line: u32, col: u32, end_col: u32) -> TextRange {
    TextRange { line, col, end_line: line, end_col }
}

fn frame(id: u64, event: StepEvent, focus: TextRange) -> Frame {
    Frame {
        id,
        code_name: "<module>".into(),
        filename: FILE.into(),
        first_line: 1,
        event,
        focus,
        current_statement: None,
        root_expression: None,
        evaluations: Vec::new(),
        locals: None,
        globals: Vec::<Variable>::new(),
    }
}

fn state(stack: Vec<Frame>) -> DebugState {
    DebugState { stack, visible: true, exception: None, breakpoint: false }
}

/// `f()` on line 1, whose body is line 5, followed by a statement on line 2.
fn call_then_statement() -> Vec<DebugState> {
    use StepEvent::{AfterExpression, BeforeExpression, BeforeStatement};
    let outer = |event, focus| frame(1, event, focus);
    let call = range(1, 0, 3);
    vec![
        state(vec![outer(BeforeStatement, call)]),
        state(vec![outer(BeforeExpression, call)]),
        state(vec![outer(BeforeExpression, call), frame(2, BeforeStatement, range(5, 4, 8))]),
        state(vec![outer(BeforeExpression, call), frame(2, BeforeExpression, range(5, 4, 8))]),
        state(vec![outer(AfterExpression, call)]),
        state(vec![outer(BeforeStatement, range(2, 0, 5))]),
    ]
}

/// Gives `command` and answers every request for a state from `remaining`.
fn run(debugger: &mut Debugger, command: StepCommand, remaining: &mut impl Iterator<Item = DebugState>) -> (u32, u64) {
    let mut effect = debugger.issue(command);
    while effect == Effect::RequestNext {
        effect = debugger.on_state(remaining.next().expect("the command should complete before the program ends"));
    }
    shown(debugger)
}

fn shown(debugger: &Debugger) -> (u32, u64) {
    let frame = debugger.current().and_then(DebugState::top).expect("a state is shown");
    (frame.focus.line, frame.id)
}

fn started(states: Vec<DebugState>, breakpoints: Breakpoints) -> (Debugger, std::vec::IntoIter<DebugState>) {
    let mut debugger = Debugger::new(FILE, breakpoints);
    let mut states = states.into_iter();
    while debugger.is_busy() {
        debugger.on_state(states.next().expect("the first command completes"));
    }
    (debugger, states)
}

#[test]
fn step_into_enters_the_call_and_step_over_does_not() {
    let (mut into, mut states) = started(call_then_statement(), Breakpoints::new());
    run(&mut into, StepCommand::StepInto, &mut states);
    assert_eq!(run(&mut into, StepCommand::StepInto, &mut states), (5, 2));

    let (mut over, mut states) = started(call_then_statement(), Breakpoints::new());
    let (line, frame) = run(&mut over, StepCommand::StepOver, &mut states);
    assert_eq!((line, frame), (2, 1), "the whole of line 1, callee included, was passed over");
}

#[test]
fn step_out_leaves_the_call() {
    let (mut debugger, mut states) = started(call_then_statement(), Breakpoints::new());
    run(&mut debugger, StepCommand::StepInto, &mut states);
    run(&mut debugger, StepCommand::StepInto, &mut states);
    let (_, frame) = run(&mut debugger, StepCommand::StepOut, &mut states);
    assert_eq!(frame, 1);
}

#[test]
fn step_back_replays_history_without_asking_the_runtime() {
    let (mut debugger, mut states) = started(call_then_statement(), Breakpoints::new());
    assert!(!debugger.can_step_back());
    let first = shown(&debugger);
    let second = run(&mut debugger, StepCommand::StepInto, &mut states);
    let third = run(&mut debugger, StepCommand::StepInto, &mut states);

    assert_eq!(debugger.issue(StepCommand::StepBack), Effect::Show);
    assert_eq!(shown(&debugger), second);
    assert!(debugger.is_in_past());
    assert_eq!(debugger.issue(StepCommand::StepBack), Effect::Show);
    assert_eq!(shown(&debugger), first);
    assert!(!debugger.can_step_back());

    // Forward again comes from history too.
    assert_eq!(debugger.issue(StepCommand::StepInto), Effect::Show);
    assert_eq!(debugger.issue(StepCommand::StepInto), Effect::Show);
    assert_eq!(shown(&debugger), third);
    assert!(!debugger.is_in_past());
    assert_eq!(debugger.issue(StepCommand::StepInto), Effect::RequestNext);
}

#[test]
fn resume_and_run_to_cursor_stop_on_their_line() {
    let breakpoints = Breakpoints::from([(FILE.to_owned(), BTreeSet::from([2]))]);
    let (debugger, _) = started(call_then_statement(), breakpoints);
    assert_eq!(shown(&debugger), (2, 1), "with a breakpoint the session starts there");

    let (mut debugger, mut states) = started(call_then_statement(), Breakpoints::new());
    assert_eq!(run(&mut debugger, StepCommand::RunToCursor { line: 5 }, &mut states), (5, 2));
}

#[test]
fn run_to_cursor_tells_files_apart() {
    let mut states = call_then_statement();
    // The callee lives in a module.
    for state in &mut states[2..4] {
        state.stack[1].filename = "helfer.py".into();
    }
    let (mut debugger, rest) = started(states, Breakpoints::new());
    let mut rest = rest;

    let mut effect = debugger.run_to_cursor("helfer.py", 5);
    while effect == Effect::RequestNext {
        effect = debugger.on_state(rest.next().expect("line 5 of the module is reached"));
    }
    assert_eq!(shown(&debugger), (5, 2));
}

#[test]
fn invisible_states_are_never_shown() {
    let mut states = call_then_statement();
    states[1].visible = false;
    let (mut debugger, mut states) = started(states, Breakpoints::new());
    assert_eq!(run(&mut debugger, StepCommand::StepInto, &mut states), (5, 2));
}

#[test]
fn commands_are_ignored_while_one_is_running() {
    let (mut debugger, _) = started(call_then_statement(), Breakpoints::new());
    assert_eq!(debugger.issue(StepCommand::Resume), Effect::RequestNext);
    assert_eq!(debugger.issue(StepCommand::StepInto), Effect::Ignore);
}

#[test]
fn history_is_bounded_and_stepping_back_still_works() {
    let mut debugger = Debugger::new(FILE, Breakpoints::new()).with_history_limit(3);
    let mut states = (1..=10).map(|line| state(vec![frame(1, StepEvent::BeforeStatement, range(line, 0, 1))]));
    debugger.on_state(states.next().unwrap());
    for _ in 0..8 {
        run(&mut debugger, StepCommand::StepInto, &mut states);
    }
    assert!(debugger.history.len() <= 3);
    let before = shown(&debugger).0;
    debugger.issue(StepCommand::StepBack);
    assert!(shown(&debugger).0 < before);
}

#[test]
fn the_faster_mode_shows_every_state_and_asks_for_the_step() {
    let breakpoints = Breakpoints::from([(FILE.to_owned(), BTreeSet::from([2]))]);
    let mut debugger = Debugger::faster(FILE, breakpoints.clone());
    let at = |line| state(vec![frame(1, StepEvent::BeforeStatement, range(line, 0, 1))]);

    assert_eq!(debugger.on_state(at(2)), Effect::Show);
    assert!(!debugger.can_step_back());
    assert_eq!(debugger.issue(StepCommand::StepBack), Effect::Ignore);

    assert_eq!(debugger.issue(StepCommand::StepOver), Effect::RequestNext);
    assert_eq!(debugger.request(), Command::DebugRun { step: FastStep::StepOver, breakpoints: breakpoints.clone() });
    assert_eq!(debugger.issue(StepCommand::StepInto), Effect::Ignore, "one step at a time");
    assert_eq!(debugger.on_state(at(3)), Effect::Show);
    assert_eq!(shown(&debugger).0, 3);

    // Running to the cursor adds a breakpoint for this one step.
    assert_eq!(debugger.run_to_cursor(FILE, 7), Effect::RequestNext);
    let with_cursor = Breakpoints::from([(FILE.to_owned(), BTreeSet::from([2, 7]))]);
    assert_eq!(debugger.request(), Command::DebugRun { step: FastStep::Resume, breakpoints: with_cursor });
    assert_eq!(debugger.on_state(at(7)), Effect::Show);
    debugger.issue(StepCommand::Resume);
    assert_eq!(debugger.request(), Command::DebugRun { step: FastStep::Resume, breakpoints });
}

#[test]
fn breakpoint_in_the_program_ends_the_running_command() {
    let mut debugger = Debugger::new(FILE, Breakpoints::new());
    let first = state(vec![frame(1, StepEvent::BeforeStatement, range(1, 0, 1))]);
    assert_eq!(debugger.on_state(first), Effect::Show);
    assert_eq!(debugger.issue(StepCommand::Resume), Effect::RequestNext);
    assert_eq!(debugger.request(), Command::DebugNext);
    let call = state(vec![frame(1, StepEvent::BeforeExpression, range(2, 0, 12))]);
    assert_eq!(debugger.on_state(call.clone()), Effect::RequestNext, "no breakpoint set there");
    assert_eq!(debugger.on_state(DebugState { breakpoint: true, ..call }), Effect::Show);
    assert_eq!(shown(&debugger).0, 2);
    assert!(!debugger.is_busy() && debugger.can_step_back());
}
