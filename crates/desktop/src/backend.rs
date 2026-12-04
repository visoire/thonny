//! CPython as a child process: finding it, giving it `thonny_rt`, and talking JSON lines with it.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command as Process, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;

use thonny_protocol::{Command, Event, decode, encode};

/// The runtime, built into the app so that it does not depend on where the app lies.
const RUNTIME: &[(&str, &str)] = &[
    ("__init__.py", include_str!("../../../python/thonny_rt/__init__.py")),
    ("__main__.py", include_str!("../../../python/thonny_rt/__main__.py")),
    ("files.py", include_str!("../../../python/thonny_rt/files.py")),
    ("inspector.py", include_str!("../../../python/thonny_rt/inspector.py")),
    ("io.py", include_str!("../../../python/thonny_rt/io.py")),
    ("tracer.py", include_str!("../../../python/thonny_rt/tracer.py")),
    ("analysis.py", include_str!("../../../python/thonny_rt/analysis.py")),
    ("turtle_graphics.py", include_str!("../../../python/thonny_rt/turtle_graphics.py")),
    ("values.py", include_str!("../../../python/thonny_rt/values.py")),
];

/// Starts `thonny_rt` without letting the program's folder shadow what the runtime imports; the
/// folder comes first only afterwards, as under `python program.py`.
const BOOTSTRAP: &str = "import os, sys; sys.path[0] = sys.argv.pop(1); \
                         from thonny_rt.__main__ import main; sys.path[0] = os.getcwd(); main()";

/// Programs printing faster than the window draws wait, instead of filling memory.
const WAITING_EVENTS: usize = 1_000;

/// A Python that can run the runtime.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interpreter {
    pub program: PathBuf,
    pub version: String,
}

fn quiet(program: impl AsRef<std::ffi::OsStr>) -> Process {
    let mut process = Process::new(program);
    hide_console(&mut process);
    process
}

/// A windowed app must not open a console for Python.
#[cfg(windows)]
fn hide_console(process: &mut Process) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    process.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console(_process: &mut Process) {}

/// Asks `program` whether it is a usable Python.
fn probe(program: &str, arguments: &[&str]) -> Option<Interpreter> {
    const QUESTION: &str = "import sys; print(sys.executable); print('%d.%d.%d' % sys.version_info[:3]); \
                            print(sys.version_info >= (3, 10))";
    let output = quiet(program)
        .args(arguments)
        .args(["-I", "-c", QUESTION])
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let mut lines = text.lines();
    let (path, version, new_enough) = (lines.next()?, lines.next()?, lines.next()?);
    (output.status.success() && new_enough == "True")
        .then(|| Interpreter { program: PathBuf::from(path), version: version.to_owned() })
}

/// The Python named by `THONNY_PYTHON`, else the first of the usual names that is 3.10 or newer.
pub fn find_python() -> Option<Interpreter> {
    if let Some(chosen) = std::env::var_os("THONNY_PYTHON").filter(|chosen| !chosen.is_empty()) {
        return probe(chosen.to_str()?, &[]);
    }
    // On Windows `python` may be a Store alias that only advertises; the launcher comes first.
    let usual: &[(&str, &[&str])] = if cfg!(windows) {
        &[("py", &["-3"]), ("python", &[]), ("python3", &[])]
    } else {
        &[("python3", &[]), ("python", &[])]
    };
    usual.iter().find_map(|(program, arguments)| probe(program, arguments))
}

/// Writes the runtime below `folder` and returns the folder Python must find it in. `folder` must
/// be the user's own, never a shared temporary one: what lies there is run.
pub fn install_runtime(folder: &Path) -> io::Result<PathBuf> {
    let home = folder.join(concat!("runtime-", env!("CARGO_PKG_VERSION")));
    let package = home.join("thonny_rt");
    std::fs::create_dir_all(&package)?;
    for (name, source) in RUNTIME {
        let path = package.join(name);
        if std::fs::read_to_string(&path).ok().as_deref() != Some(*source) {
            std::fs::write(path, source)?;
        }
    }
    Ok(home)
}

/// Something from the Python process.
#[derive(Debug)]
pub enum Message {
    Event(Event),
    /// The process closed its output: it ended or crashed.
    Ended,
}

/// One Python process. Dropping it ends the process.
pub struct Backend {
    child: Child,
    input: ChildStdin,
    output: Receiver<Message>,
}

impl Backend {
    /// Starts Python in `folder`, which is where the program's files are. `wake` is called from
    /// other threads whenever there is something to read.
    pub fn start(
        python: &Interpreter,
        runtime: &Path,
        folder: &Path,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> io::Result<Self> {
        let mut child = quiet(&python.program)
            .args(["-u", "-B", "-c", BOOTSTRAP])
            .arg(runtime)
            .arg("--user-folder")
            .current_dir(folder)
            .env("PYTHONIOENCODING", "utf-8")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let (Some(input), Some(output), Some(errors)) = (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            return Err(io::Error::other("Python's streams could not be opened"));
        };
        let (sender, receiver) = sync_channel(WAITING_EVENTS);
        let (to_ide, ring) = (sender.clone(), Arc::clone(&wake));
        thread::spawn(move || read_events(output, &to_ide, &*ring));
        thread::spawn(move || read_errors(errors, &sender, &*wake));
        Ok(Self { child, input, output: receiver })
    }

    pub fn send(&mut self, command: &Command) -> io::Result<()> {
        let line = encode(command).map_err(io::Error::other)?;
        writeln!(self.input, "{line}")?;
        self.input.flush()
    }

    /// The next message that has arrived, if any.
    pub fn receive(&self) -> Option<Message> {
        self.output.try_recv().ok()
    }

    /// Waits for the next message; for tests.
    pub fn receive_within(&self, wait: std::time::Duration) -> Option<Message> {
        self.output.recv_timeout(wait).ok()
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        // Failing means it has already ended.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The protocol, one message per line.
fn read_events(output: impl Read, to_ide: &SyncSender<Message>, wake: &(dyn Fn() + Send + Sync)) {
    for line in BufReader::new(output).split(b'\n') {
        let Ok(line) = line else { break };
        let text = String::from_utf8_lossy(&line);
        if text.trim().is_empty() {
            continue;
        }
        // Not a message, so it is shown rather than dropped.
        let event = decode(&text).unwrap_or_else(|_| Event::Stderr { text: format!("{text}\n") });
        // Fails once the process has been replaced.
        if to_ide.send(Message::Event(event)).is_err() {
            return;
        }
        wake();
    }
    let _ = to_ide.send(Message::Ended);
    wake();
}

/// Output that bypassed Python's own streams, such as a subprocess's or a crash report.
fn read_errors(errors: impl Read, to_ide: &SyncSender<Message>, wake: &(dyn Fn() + Send + Sync)) {
    let mut reader = BufReader::new(errors);
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line).is_ok_and(|read| read > 0) {
        let text = String::from_utf8_lossy(&line).replace("\r\n", "\n");
        if to_ide.send(Message::Event(Event::Stderr { text })).is_err() {
            return;
        }
        line.clear();
        wake();
    }
}
