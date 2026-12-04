use std::collections::{BTreeMap, BTreeSet};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};

/// Breakpoint lines per file name.
pub type Breakpoints = BTreeMap<String, BTreeSet<u32>>;

/// How a debug session instruments the program.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DebugMode {
    /// Statement and sub-expression stepping.
    #[default]
    Nicer,
    /// Line stepping. The runtime runs on by itself until the step is complete.
    Faster,
}

/// What the faster debugger runs to next. It has no expression steps and no way back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FastStep {
    StepInto,
    StepOver,
    StepOut,
    Resume,
}

/// A file of the user's project.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceFile {
    /// With `/` between folders and the file's name, such as `daten/werte.csv`.
    pub name: String,
    pub text: String,
    /// The content of a file that is not text, in standard Base64; `text` is then empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base64: Option<String>,
}

impl SourceFile {
    pub fn text(name: impl Into<String>, text: impl Into<String>) -> Self {
        Self { name: name.into(), text: text.into(), base64: None }
    }

    /// A file that is not text.
    pub fn binary(name: impl Into<String>, content: &[u8]) -> Self {
        Self { name: name.into(), text: String::new(), base64: Some(STANDARD.encode(content)) }
    }

    /// The content of a file that is not text; `None` for a text file. The inner `None` stands for
    /// content that could not be read.
    pub fn content(&self) -> Option<Option<Vec<u8>>> {
        self.base64.as_ref().map(|encoded| STANDARD.decode(encoded).ok())
    }
}

/// From the IDE core to the runtime.
///
/// In the nicer mode step into, over, out, back and run to cursor are not commands: the core records
/// every debug state and decides which to show, so the runtime only ever advances by one state. The
/// faster mode is told the step with [`Command::DebugRun`] and reports where it ends.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    /// Run a program in a fresh namespace.
    Run {
        source: String,
        filename: String,
        /// All files of the project, which the program can import, read and change.
        #[serde(default)]
        files: Vec<SourceFile>,
    },
    /// Run a program under the debugger. The runtime stops at every state until told to go on.
    Debug {
        source: String,
        filename: String,
        #[serde(default)]
        mode: DebugMode,
        #[serde(default)]
        files: Vec<SourceFile>,
        /// Where the faster mode stops. The nicer mode ignores them.
        #[serde(default)]
        breakpoints: Breakpoints,
    },
    /// Go on to the next debug state.
    DebugNext,
    /// Faster mode: run until this step is complete or a breakpoint is reached.
    DebugRun { step: FastStep, breakpoints: Breakpoints },
    /// Abandon the program being debugged.
    DebugStop,
    /// Evaluate one entry typed into the shell, in the namespace of the last program.
    Shell {
        source: String,
        #[serde(default)]
        files: Vec<SourceFile>,
    },
    /// One line of input, answering [`crate::Event::InputRequest`], without its line break.
    Input { text: String },
    /// End of input, answering [`crate::Event::InputRequest`].
    Eof,
    /// Raise `KeyboardInterrupt` in a program that waits for input. A program that is computing is
    /// interrupted through the host instead (in the browser: Pyodide's interrupt buffer).
    Interrupt,
    /// Forget the namespace.
    Reset,
    /// The names that fit before position `at` of `source`, a place counted in characters.
    /// Answered by [`crate::Event::Completions`]. Nothing of the program is run.
    Complete {
        /// Repeated in the answer, so that an answer to an earlier question can be told apart.
        id: u32,
        source: String,
        at: u32,
        /// The project's Python files, whose names can be completed too.
        #[serde(default)]
        files: Vec<SourceFile>,
    },
    /// What the function called with the `(` at position `paren` of `source` takes. Answered by
    /// [`crate::Event::Signature`]. Nothing of the program is run.
    Signature {
        id: u32,
        source: String,
        paren: u32,
        #[serde(default)]
        files: Vec<SourceFile>,
    },
    /// What the object inspector and the heap view show, answered by [`crate::Event::Inspected`].
    /// Taken while Python is idle and while it waits at a debug state.
    Inspect {
        /// The `id()` of the object to describe.
        object: Option<u64>,
        /// Also list the object's attributes, which runs its properties.
        attributes: bool,
        /// Also list the heap.
        heap: bool,
    },
}
