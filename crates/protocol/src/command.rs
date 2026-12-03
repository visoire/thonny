use serde::{Deserialize, Serialize};

/// How a debug session instruments the program.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DebugMode {
    /// Statement and sub-expression stepping.
    #[default]
    Nicer,
    /// Line stepping. The runtime does not implement it yet and answers with [`crate::Event::Error`].
    Faster,
}

/// A text file of the user's project, named without folders.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceFile {
    pub name: String,
    pub text: String,
}

/// From the IDE core to the runtime.
///
/// Step into, over, out, back and run to cursor are not commands: the core records every debug
/// state and decides which to show, so the runtime only ever advances by one state.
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
    },
    /// Go on to the next debug state.
    DebugNext,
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
}
