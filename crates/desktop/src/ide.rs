//! What the desktop app does, without a window, so that it is tested with a real Python.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use thonny_app::{RuntimeStatus, Settings, ShellLog, ShellStream, Status, tr};
use thonny_debugger::{Breakpoints, Debugger, Effect, StepCommand};
use thonny_protocol::{Command, DebugMode, DebugState, Event, ExceptionInfo, Variable, Warning};

use crate::backend::{Backend, Interpreter, Message};
use crate::documents::{Documents, Problem};

pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// Messages handled at once, so that a printing loop leaves time to draw and to press Stop.
const EVENTS_PER_POLL: usize = 500;
const HISTORY: usize = 100;

pub const NO_PYTHON: &str = "Python was not found. Install Python 3.10 or newer, or set THONNY_PYTHON to one.";

/// Why a program was not started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The file has to be saved under a name first.
    NeedsName,
    Busy,
    /// The reason is in the shell.
    Failed,
}

pub struct Ide {
    pub settings: Settings,
    pub documents: Documents,
    pub shell: ShellLog,
    pub status: RuntimeStatus,
    pub waiting_input: bool,
    /// Of the program or entry that ran last.
    pub globals: Vec<Variable>,
    pub exception: Option<ExceptionInfo>,
    /// What reading the last program that was run found, with the name of its file.
    pub warnings: Option<(String, Vec<Warning>)>,
    /// What was typed at the prompt, oldest first.
    pub history: Vec<String>,
    debugger: Option<Debugger>,
    /// The program's files as they were when it started, by name.
    sources: BTreeMap<String, String>,
    /// Where the program that runs or ran last lies.
    folder: PathBuf,
    python: Option<Interpreter>,
    runtime: PathBuf,
    wake: Wake,
    backend: Option<Backend>,
    /// Python is starting for a program, which has its own line in the shell.
    quiet_start: bool,
}

impl Ide {
    /// `runtime` is what [`crate::backend::install_runtime`] returned; `folder` is where the shell
    /// starts.
    pub fn new(settings: Settings, python: Option<Interpreter>, runtime: PathBuf, folder: PathBuf, wake: Wake) -> Self {
        let mut ide = Self {
            settings,
            documents: Documents::default(),
            shell: ShellLog::default(),
            status: RuntimeStatus::Loading,
            waiting_input: false,
            globals: Vec::new(),
            exception: None,
            warnings: None,
            history: Vec::new(),
            debugger: None,
            sources: BTreeMap::new(),
            folder,
            python,
            runtime,
            wake,
            backend: None,
            quiet_start: false,
        };
        ide.start_python(false);
        ide
    }

    /// Where the program that runs or ran last lies; before the first run, where the shell started.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn python_version(&self) -> Option<&str> {
        self.python.as_ref().map(|python| python.version.as_str())
    }

    pub fn command_status(&self) -> Status {
        let debugger = self.debugger.as_ref();
        Status {
            runtime: self.status,
            can_step: debugger.is_some_and(|debugger| debugger.current().is_some() && !debugger.is_busy()),
            can_step_back: debugger.is_some_and(Debugger::can_step_back),
            // The desktop app opens text files only.
            binary_file: false,
        }
    }

    /// A message of the app in the shell.
    pub fn report(&mut self, key: &'static str) {
        let text = tr(self.settings.language, key);
        self.shell.push(ShellStream::System, &format!("{text}\n"));
    }

    /// A message about one file.
    pub fn report_problem(&mut self, name: &str, problem: &Problem) {
        let language = self.settings.language;
        let reason = match problem {
            Problem::TooLarge => tr(language, "The file is too large for the editor (more than 1 MB)."),
            Problem::NotText => tr(language, "This is not a UTF-8 text file."),
            Problem::System(reason) => reason.as_str(),
        };
        self.shell.push(ShellStream::System, &format!("{name}: {reason}\n"));
    }

    /// Replaces Python with a new one in `self.folder`.
    fn start_python(&mut self, quiet: bool) -> bool {
        // The old process ends first.
        self.backend = None;
        self.quiet_start = quiet;
        let Some(python) = &self.python else {
            self.status = RuntimeStatus::Unavailable;
            self.report(NO_PYTHON);
            return false;
        };
        match Backend::start(python, &self.runtime, &self.folder, Arc::clone(&self.wake)) {
            Ok(backend) => {
                self.backend = Some(backend);
                self.status = RuntimeStatus::Loading;
                true
            }
            Err(error) => {
                self.status = RuntimeStatus::Unavailable;
                self.shell.push(ShellStream::System, &format!("{error}\n"));
                false
            }
        }
    }

    /// Stop/Restart: a new Python, whatever the old one was doing.
    pub fn restart(&mut self) {
        self.end_program();
        self.globals.clear();
        self.exception = None;
        self.warnings = None;
        self.shell.push(ShellStream::System, "\n");
        self.report("Python was restarted.");
        self.start_python(false);
    }

    fn end_program(&mut self) {
        self.debugger = None;
        self.waiting_input = false;
    }

    fn send(&mut self, command: &Command) {
        let sent = self.backend.as_mut().map(|backend| backend.send(command));
        if !matches!(sent, Some(Ok(()))) {
            self.report("The command could not be sent to Python.");
        }
    }

    /// Takes in what Python has sent. `true` when more may be waiting.
    pub fn poll(&mut self) -> bool {
        for _ in 0..EVENTS_PER_POLL {
            let Some(message) = self.backend.as_ref().and_then(Backend::receive) else { return false };
            self.handle(message);
        }
        true
    }

    /// Handles one message, waiting for it; for tests. `false` when none came.
    pub fn wait(&mut self, longest: std::time::Duration) -> bool {
        let Some(message) = self.backend.as_ref().and_then(|backend| backend.receive_within(longest)) else {
            return false;
        };
        self.handle(message);
        true
    }

    fn handle(&mut self, message: Message) {
        let event = match message {
            Message::Event(event) => event,
            Message::Ended => {
                self.backend = None;
                self.end_program();
                self.status = RuntimeStatus::Unavailable;
                self.report("Python stopped working. Press Stop to restart it.");
                return;
            }
        };
        match event {
            Event::Ready { python_version, .. } => {
                // A program may be on its way already; then it stays running.
                if self.status == RuntimeStatus::Loading {
                    self.status = RuntimeStatus::Idle;
                }
                if !self.quiet_start {
                    self.shell.push(ShellStream::System, &format!("Python {python_version}\n"));
                }
            }
            Event::Stdout { text } => self.shell.push(ShellStream::Out, &text),
            Event::Stderr { text } => self.shell.push(ShellStream::Err, &text),
            Event::InputRequest => self.waiting_input = true,
            Event::Debug(state) => {
                let effect = self.debugger.as_mut().map_or(Effect::Ignore, |debugger| debugger.on_state(state));
                self.after_debugger(effect);
            }
            Event::Finished { exception, globals, .. } => {
                self.end_program();
                self.status = RuntimeStatus::Idle;
                self.globals = globals;
                self.exception = exception;
                // The program may have written files that are open.
                self.documents.reload_unchanged();
            }
            Event::Error { message } => self.shell.push(ShellStream::System, &format!("{message}\n")),
            Event::Warnings { filename, items } => self.warnings = Some((filename, items)),
            // Not asked for: files are on disk, turtle opens its own window, and there is no
            // inspector, completion or call tip here yet.
            Event::Files { .. }
            | Event::Draw { .. }
            | Event::Inspected(_)
            | Event::Completions { .. }
            | Event::Signature { .. } => {}
        }
    }

    /// Runs the active document, under a debugger when a mode is given. Its changes are saved
    /// first, as in Thonny.
    pub fn run(&mut self, debug: Option<DebugMode>) -> Result<(), Refused> {
        if self.status != RuntimeStatus::Idle {
            return Err(Refused::Busy);
        }
        let document = self.documents.active();
        let Some(path) = document.path.clone() else { return Err(Refused::NeedsName) };
        let name = document.name();
        if document.is_modified()
            && let Err(problem) = self.documents.save(None)
        {
            self.report_problem(&name, &problem);
            return Err(Refused::Failed);
        }
        let source = self.documents.active().text.clone();
        self.folder = path.parent().map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        self.exception = None;
        self.warnings = None;
        self.globals.clear();
        let magic = match debug {
            None => "Run",
            Some(DebugMode::Nicer) => "Debug",
            Some(DebugMode::Faster) => "FastDebug",
        };
        self.shell.push(ShellStream::System, &format!(">>> %{magic} {name}\n"));
        // Every run has a fresh Python, so no module or variable is left from the one before.
        if !self.start_python(true) {
            return Err(Refused::Failed);
        }
        let command = if let Some(mode) = debug {
            let breakpoints = self.breakpoints();
            self.sources = self
                .documents
                .all()
                .iter()
                .filter(|open| open.path.as_deref().and_then(Path::parent) == Some(&self.folder))
                .map(|open| (open.name(), open.text.clone()))
                .collect();
            self.debugger = Some(match mode {
                DebugMode::Nicer => Debugger::new(name.clone(), breakpoints.clone()),
                DebugMode::Faster => Debugger::faster(name.clone(), breakpoints.clone()),
            });
            self.status = RuntimeStatus::Debugging;
            Command::Debug { source, filename: name, mode, files: Vec::new(), breakpoints }
        } else {
            self.status = RuntimeStatus::Running;
            Command::Run { source, filename: name, files: Vec::new() }
        };
        self.send(&command);
        Ok(())
    }

    /// Breakpoints of the open files in the program's folder, by file name.
    fn breakpoints(&self) -> Breakpoints {
        self.documents
            .all()
            .iter()
            .filter(|open| open.path.as_deref().and_then(Path::parent) == Some(&self.folder))
            .map(|open| (open.name(), open.breakpoints.clone()))
            .collect()
    }

    pub fn toggle_breakpoint(&mut self, line: u32) {
        let breakpoints = &mut self.documents.active_mut().breakpoints;
        if !breakpoints.remove(&line) {
            breakpoints.insert(line);
        }
        let all = self.breakpoints();
        if let Some(debugger) = &mut self.debugger {
            debugger.set_breakpoints(all);
        }
    }

    pub fn step(&mut self, command: StepCommand) {
        let effect = self.debugger.as_mut().map_or(Effect::Ignore, |debugger| debugger.issue(command));
        self.after_debugger(effect);
    }

    /// Runs to `line` of the active document.
    pub fn run_to_cursor(&mut self, line: u32) {
        let name = self.documents.active().name();
        let effect = self.debugger.as_mut().map_or(Effect::Ignore, |debugger| debugger.run_to_cursor(&name, line));
        self.after_debugger(effect);
    }

    fn after_debugger(&mut self, effect: Effect) {
        match effect {
            Effect::RequestNext => {
                if let Some(request) = self.debugger.as_ref().map(Debugger::request) {
                    self.send(&request);
                }
            }
            Effect::Show => {
                // The program may now be in one of its modules.
                let running = self.debug_state().and_then(DebugState::top).map(|frame| frame.filename.clone());
                if let Some(name) = running {
                    self.show_file(&name);
                }
            }
            Effect::Ignore => {}
        }
    }

    /// Selects the file of that name in the program's folder, opening it if need be.
    pub fn show_file(&mut self, name: &str) -> bool {
        // A traceback may give a full path; a debug state gives the bare name.
        let path = if Path::new(name).is_absolute() { PathBuf::from(name) } else { self.folder.join(name) };
        let found = self.documents.open_file(&path).is_ok();
        if found {
            let document = self.documents.active();
            self.sources.entry(document.name()).or_insert_with(|| document.text.clone());
        }
        found
    }

    /// The state the debugger shows.
    pub fn debug_state(&self) -> Option<&DebugState> {
        self.debugger.as_ref().and_then(Debugger::current)
    }

    /// Whether the shown state is from the past.
    pub fn in_past(&self) -> bool {
        self.debugger.as_ref().is_some_and(Debugger::is_in_past)
    }

    /// A file as it was when the debugged program started: what its positions refer to.
    pub fn debugged_source(&self, name: &str) -> Option<&str> {
        self.sources.get(name).map(String::as_str)
    }

    /// A line typed into the shell: an answer to `input()`, or Python to run.
    pub fn submit(&mut self, line: &str) {
        if self.waiting_input {
            self.shell.push(ShellStream::Echo, &format!("{line}\n"));
            self.waiting_input = false;
            self.send(&Command::Input { text: line.to_owned() });
        } else if self.status == RuntimeStatus::Idle && !line.trim().is_empty() {
            let line = line.trim_end();
            if self.history.last().map(String::as_str) != Some(line) {
                self.history.push(line.to_owned());
                if self.history.len() > HISTORY {
                    self.history.remove(0);
                }
            }
            self.shell.push(ShellStream::Echo, &format!(">>> {}\n", line.replace('\n', "\n... ")));
            self.exception = None;
            self.status = RuntimeStatus::Running;
            self.send(&Command::Shell { source: line.to_owned(), files: Vec::new() });
        }
    }

    pub fn interrupt(&mut self) {
        if self.status == RuntimeStatus::Running || self.waiting_input {
            self.waiting_input = false;
            self.send(&Command::Interrupt);
        }
    }

    pub fn send_eof(&mut self) {
        if self.waiting_input {
            self.waiting_input = false;
            self.send(&Command::Eof);
        }
    }
}
