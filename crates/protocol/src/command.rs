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

/// From the IDE core to the runtime.
///
/// Step into, over, out, back and run to cursor are not commands: the core records every debug
/// state and decides which to show, so the runtime only ever advances by one state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    /// Run a program in a fresh namespace.
    Run { source: String, filename: String },
    /// Run a program under the debugger. The runtime stops at every state until told to go on.
    Debug {
        source: String,
        filename: String,
        #[serde(default)]
        mode: DebugMode,
    },
    /// Go on to the next debug state.
    DebugNext,
    /// Abandon the program being debugged.
    DebugStop,
    /// Evaluate one entry typed into the shell, in the namespace of the last program.
    Shell { source: String },
    /// One line of input, answering [`crate::Event::InputRequest`], without its line break.
    Input { text: String },
    /// End of input, answering [`crate::Event::InputRequest`].
    Eof,
    /// Forget the namespace.
    Reset,
}
