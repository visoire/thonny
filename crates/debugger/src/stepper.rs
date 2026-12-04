//! Step commands over a recorded history of debug states.
//!
//! In the faster mode the runtime decides where to stop, and every state it reports is shown.
//!
//! The completion rules of the step commands, and the way a command walks the history before it
//! lets the program run on, are ported from `NiceTracer` in Thonny 5.0.1
//! (`thonny/plugins/cpython_backend/cp_tracers.py`), MIT, Copyright (c) 2026 Aivar Annamaa.
//! See `NOTICE`.

use std::collections::VecDeque;

use thonny_protocol::{Breakpoints, Command, DebugState, FastStep, Frame, StepEvent, TextRange};

/// States kept for stepping back. Older ones are dropped so a long loop cannot exhaust memory.
const DEFAULT_HISTORY_LIMIT: usize = 20_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepCommand {
    StepInto,
    StepOver,
    StepOut,
    Resume,
    /// Resume until the given line is reached, in the main file unless given with [`Debugger::run_to_cursor`].
    RunToCursor {
        line: u32,
    },
    StepBack,
}

/// What the caller has to do after an input to the debugger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// The command completed: render [`Debugger::current`].
    Show,
    /// The program has to run on: send [`Debugger::request`] and pass the answer to
    /// [`Debugger::on_state`].
    RequestNext,
    /// Nothing changed.
    Ignore,
}

/// A command and where execution stood when it was given.
#[derive(Clone, Copy, Debug)]
struct Issued {
    command: StepCommand,
    at: Option<(u64, TextRange, StepEvent)>,
}

#[derive(Debug)]
struct Recorded {
    state: DebugState,
    /// Shown to the user and not stepped back over since.
    logged: bool,
}

#[derive(Debug)]
pub struct Debugger {
    /// Where the line of a run to the cursor lies.
    target_file: String,
    breakpoints: Breakpoints,
    history: VecDeque<Recorded>,
    history_limit: usize,
    /// The state being examined; equals `history.len()` while waiting for the runtime.
    cursor: usize,
    shown: Option<usize>,
    pending: Option<Issued>,
    faster: bool,
    /// What the faster mode is to run to, and its temporary breakpoint for "run to cursor".
    step: FastStep,
    to_cursor: Option<(String, u32)>,
}

impl Debugger {
    /// A new session. As in Thonny, it starts by stepping into the program, or by resuming to the
    /// first breakpoint when there are any.
    pub fn new(main_file: impl Into<String>, breakpoints: Breakpoints) -> Self {
        let command = if breakpoints.values().any(|lines| !lines.is_empty()) {
            StepCommand::Resume
        } else {
            StepCommand::StepInto
        };
        Self {
            target_file: main_file.into(),
            breakpoints,
            history: VecDeque::new(),
            history_limit: DEFAULT_HISTORY_LIMIT,
            cursor: 0,
            shown: None,
            pending: Some(Issued { command, at: None }),
            faster: false,
            step: FastStep::StepInto,
            to_cursor: None,
        }
    }

    /// A session of the faster mode, which steps by lines and cannot go back.
    pub fn faster(main_file: impl Into<String>, breakpoints: Breakpoints) -> Self {
        Self { faster: true, history_limit: 2, ..Self::new(main_file, breakpoints) }
    }

    /// What to send the runtime after [`Effect::RequestNext`].
    pub fn request(&self) -> Command {
        if !self.faster {
            return Command::DebugNext;
        }
        let mut breakpoints = self.breakpoints.clone();
        if let Some((file, line)) = &self.to_cursor {
            breakpoints.entry(file.clone()).or_default().insert(*line);
        }
        Command::DebugRun { step: self.step, breakpoints }
    }

    pub fn with_history_limit(mut self, limit: usize) -> Self {
        self.history_limit = limit.max(2);
        self
    }

    pub fn set_breakpoints(&mut self, breakpoints: Breakpoints) {
        self.breakpoints = breakpoints;
    }

    /// The state to render. Stays on the last shown one while a command is still running.
    pub fn current(&self) -> Option<&DebugState> {
        self.history.get(self.shown?).map(|recorded| &recorded.state)
    }

    /// A command is waiting for further states from the runtime.
    pub fn is_busy(&self) -> bool {
        self.pending.is_some()
    }

    /// The shown state is history, not where the program really is.
    pub fn is_in_past(&self) -> bool {
        self.shown.is_some_and(|shown| shown + 1 < self.history.len())
    }

    pub fn can_step_back(&self) -> bool {
        !self.faster
            && !self.is_busy()
            && self.shown.is_some_and(|shown| self.history.iter().take(shown).any(|recorded| recorded.logged))
    }

    /// Records a state sent by the runtime.
    pub fn on_state(&mut self, state: DebugState) -> Effect {
        // `breakpoint()` stops whatever command is running. In the nicer mode it repeats the state
        // already recorded.
        let stops = state.breakpoint || self.faster;
        if state.breakpoint && !self.faster && !self.history.is_empty() {
            return self.show(self.history.len() - 1);
        }
        self.history.push_back(Recorded { state, logged: false });
        self.trim();
        if stops {
            // Every state of the faster mode is where a step ended.
            self.shown = self.shown.map(|shown| shown.min(self.history.len() - 1));
            return self.show(self.history.len() - 1);
        }
        if self.pending.is_none() {
            return Effect::Ignore;
        }
        self.advance()
    }

    fn show(&mut self, at: usize) -> Effect {
        if let Some(recorded) = self.history.get_mut(at) {
            recorded.logged = true;
        }
        self.cursor = at;
        self.shown = Some(at);
        self.pending = None;
        self.to_cursor = None;
        Effect::Show
    }

    /// Gives a step command. Ignored while an earlier one is still running or before the first
    /// state was shown.
    pub fn issue(&mut self, command: StepCommand) -> Effect {
        if self.is_busy() {
            return Effect::Ignore;
        }
        let Some(frame) = self.current().and_then(DebugState::top) else {
            return Effect::Ignore;
        };
        let at = Some((frame.id, frame.focus, frame.event));

        if self.faster {
            self.step = match command {
                StepCommand::StepInto => FastStep::StepInto,
                StepCommand::StepOver => FastStep::StepOver,
                StepCommand::StepOut => FastStep::StepOut,
                StepCommand::Resume | StepCommand::RunToCursor { .. } => FastStep::Resume,
                StepCommand::StepBack => return Effect::Ignore,
            };
            self.to_cursor = match command {
                StepCommand::RunToCursor { line } => Some((self.target_file.clone(), line)),
                _ => None,
            };
            self.pending = Some(Issued { command, at });
            return Effect::RequestNext;
        }

        if command == StepCommand::StepBack {
            if !self.can_step_back() {
                return Effect::Ignore;
            }
            self.pending = Some(Issued { command, at });
            self.step_cursor_back();
        } else {
            self.pending = Some(Issued { command, at });
            self.cursor += 1;
        }
        self.advance()
    }

    /// Runs until `line` of `file`, which may be one of the program's modules. Ignored while an
    /// earlier command is still running.
    pub fn run_to_cursor(&mut self, file: &str, line: u32) -> Effect {
        if self.is_busy() {
            return Effect::Ignore;
        }
        file.clone_into(&mut self.target_file);
        self.issue(StepCommand::RunToCursor { line })
    }

    fn step_cursor_back(&mut self) {
        if self.cursor > 0 {
            if let Some(recorded) = self.history.get_mut(self.cursor) {
                recorded.logged = false;
            }
            self.cursor -= 1;
        }
    }

    /// Walks the recorded states until the pending command completes or history runs out.
    fn advance(&mut self) -> Effect {
        while self.cursor < self.history.len() {
            let Some(issued) = self.pending else {
                return Effect::Ignore;
            };
            let visible = self.history.get(self.cursor).is_some_and(|recorded| recorded.state.visible);
            if visible && self.is_completed(issued) {
                if let Some(recorded) = self.history.get_mut(self.cursor) {
                    recorded.logged = true;
                }
                self.shown = Some(self.cursor);
                self.pending = None;
                return Effect::Show;
            }
            if issued.command == StepCommand::StepBack {
                if self.cursor == 0 {
                    // Nothing older is left: stay where the user was.
                    self.cursor = self.shown.unwrap_or(0);
                    self.pending = None;
                    return Effect::Show;
                }
                self.step_cursor_back();
            } else {
                self.cursor += 1;
            }
        }
        Effect::RequestNext
    }

    /// The state under the cursor completes `issued`.
    fn is_completed(&self, issued: Issued) -> bool {
        let Some(state) = self.history.get(self.cursor).map(|recorded| &recorded.state) else {
            return false;
        };
        let Some(frame) = state.top() else {
            return false;
        };
        match issued.command {
            StepCommand::StepInto => frame.event != StepEvent::AfterStatement,
            StepCommand::Resume => self.at_breakpoint(frame, issued),
            StepCommand::RunToCursor { line } => {
                self.at_breakpoint(frame, issued)
                    || (frame.event == StepEvent::BeforeStatement
                        && frame.filename == self.target_file
                        && frame.focus.line == line
                        && issued.at.is_none_or(|(id, focus, _)| focus.line != line || frame.id != id))
            }
            StepCommand::StepOver => self.step_over_completed(state, frame, issued),
            StepCommand::StepOut => self.step_out_completed(state, frame, issued),
            StepCommand::StepBack => {
                self.cursor == 0 || self.history.get(self.cursor).is_some_and(|recorded| recorded.logged)
            }
        }
    }

    /// The code focused when the command was given has finished, successfully or not.
    fn step_over_completed(&self, state: &DebugState, frame: &Frame, issued: Issued) -> bool {
        if self.at_breakpoint(frame, issued) {
            return true;
        }
        let Some((frame_id, focus, event)) = issued.at else {
            return true;
        };
        if frame.id != frame_id {
            // In a callee: keep going. Otherwise the original call is gone.
            return !is_alive(state, frame_id);
        }
        if event.is_before() {
            !focus.contains(&frame.focus)
        } else {
            frame.focus != focus
                || frame.event.is_before()
                || event.is_expression() && frame.event.is_statement()
                || event.is_statement() && frame.event.is_expression()
        }
    }

    /// Execution has moved to something that encloses what was focused, or left the call.
    fn step_out_completed(&self, state: &DebugState, frame: &Frame, issued: Issued) -> bool {
        if self.cursor == 0 || frame.event == StepEvent::AfterStatement {
            return false;
        }
        if self.at_breakpoint(frame, issued) {
            return true;
        }
        let Some((frame_id, focus, _)) = issued.at else {
            return true;
        };
        let previous = self.history.get(self.cursor - 1).and_then(|recorded| recorded.state.top());
        !is_alive(state, frame_id)
            || frame.id == frame_id && frame.focus.contains_smaller(&focus)
            || previous.is_some_and(|previous| previous.id == frame_id && previous.focus.contains_smaller(&focus))
    }

    /// The first event on a breakpoint line, counting a line again when it is re-entered.
    fn at_breakpoint(&self, frame: &Frame, issued: Issued) -> bool {
        matches!(frame.event, StepEvent::BeforeStatement | StepEvent::BeforeExpression)
            && self.breakpoints.get(&frame.filename).is_some_and(|lines| lines.contains(&frame.focus.line))
            && issued.at.is_none_or(|(id, focus, event)| {
                focus.line != frame.focus.line || (focus == frame.focus && event == frame.event) || frame.id != id
            })
    }

    fn trim(&mut self) {
        while self.history.len() > self.history_limit {
            // Never drop the state on screen or the one being examined.
            if !self.faster && (self.shown == Some(0) || self.cursor == 0) {
                break;
            }
            self.history.pop_front();
            self.cursor = self.cursor.saturating_sub(1);
            self.shown = self.shown.map(|shown| shown.saturating_sub(1));
        }
    }
}

fn is_alive(state: &DebugState, frame_id: u64) -> bool {
    state.stack.iter().any(|frame| frame.id == frame_id)
}

#[cfg(test)]
mod tests;
