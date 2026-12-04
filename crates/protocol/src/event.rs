use serde::{Deserialize, Serialize};

use crate::{Draw, SourceFile, TextRange};

/// A Python value as shown in the Variables panel and the expression box.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValueInfo {
    /// CPython's `id()`: equal ids are the same object (heap view, aliasing).
    pub id: u64,
    pub type_name: String,
    /// `repr()`, shortened by the runtime.
    pub repr: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Variable {
    pub name: String,
    pub value: ValueInfo,
}

/// One sub-expression that has been evaluated inside the current root expression.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evaluation {
    pub range: TextRange,
    pub value: ValueInfo,
}

/// Where execution stands relative to the focused statement or expression. The `Again` variants
/// are the moment after all parts were evaluated and before the whole is applied, for example a call
/// whose arguments are ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepEvent {
    BeforeStatement,
    BeforeStatementAgain,
    AfterStatement,
    BeforeExpression,
    BeforeExpressionAgain,
    AfterExpression,
}

impl StepEvent {
    pub fn is_before(self) -> bool {
        !self.is_after()
    }

    pub fn is_after(self) -> bool {
        matches!(self, Self::AfterStatement | Self::AfterExpression)
    }

    pub fn is_statement(self) -> bool {
        matches!(self, Self::BeforeStatement | Self::BeforeStatementAgain | Self::AfterStatement)
    }

    pub fn is_expression(self) -> bool {
        !self.is_statement()
    }
}

/// One call on the stack of the program being debugged.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    /// Unique per call within a debug session; never reused.
    pub id: u64,
    pub code_name: String,
    pub filename: String,
    /// First line of the function or module this frame runs.
    pub first_line: u32,
    pub event: StepEvent,
    pub focus: TextRange,
    pub current_statement: Option<TextRange>,
    /// The outermost expression being evaluated: what the expression box covers.
    pub root_expression: Option<TextRange>,
    /// In the order they finished, so a later entry may contain earlier ones.
    pub evaluations: Vec<Evaluation>,
    /// `None` for module frames, whose locals are the globals.
    pub locals: Option<Vec<Variable>>,
    pub globals: Vec<Variable>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExceptionInfo {
    pub type_name: String,
    pub message: String,
    /// Where in the user's own files the error happened: a line, and the file it belongs to.
    pub line: Option<u32>,
    #[serde(default)]
    pub filename: Option<String>,
    /// The traceback as CPython formats it, without the runtime's own frames.
    pub traceback: String,
}

/// Everything about one moment of a debugged program.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DebugState {
    /// Outermost call first; the active call is last.
    pub stack: Vec<Frame>,
    /// `false` for states the stepping commands pass over (they still count for "step out").
    pub visible: bool,
    pub exception: Option<ExceptionInfo>,
    /// The program called `breakpoint()` here: show this, whatever command is running.
    #[serde(default)]
    pub breakpoint: bool,
}

impl DebugState {
    /// The active call.
    pub fn top(&self) -> Option<&Frame> {
        self.stack.last()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Ok,
    /// The program raised an exception it did not handle.
    Error,
    /// Stopped on request.
    Stopped,
}

/// One object, as the object inspector shows it. Long contents are cut short by the runtime.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectInfo {
    pub value: ValueInfo,
    pub full_type_name: String,
    /// Items of a collection, or characters of a text, before any were cut off.
    pub count: Option<u64>,
    /// The items of a list, tuple or set.
    pub elements: Option<Vec<ValueInfo>>,
    /// Whether the items have positions, as in a list.
    pub indexed: bool,
    /// The keys and values of a dictionary.
    pub entries: Option<Vec<(ValueInfo, ValueInfo)>>,
    /// The text of a string, or the content of a file open for reading.
    pub text: Option<String>,
    /// For a file: how many characters of `text` the program has read.
    pub read: Option<u64>,
    /// The source code of a function.
    pub source: Option<String>,
    /// More ways to write a number: a label and the text.
    pub details: Vec<(String, String)>,
    /// Only when asked for.
    pub attributes: Option<Vec<Variable>>,
}

/// The reply to [`crate::Command::Inspect`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inspection {
    /// The id that was asked for.
    pub object_id: Option<u64>,
    /// `None` when nothing was asked for, or no variable leads to that object any more.
    pub object: Option<Box<ObjectInfo>>,
    pub heap: Option<Vec<ValueInfo>>,
}

/// One name that could be typed at the caret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Completion {
    pub name: String,
    /// `variable`, `function`, `class`, `namespace` (a module), `keyword`, `method` or `property`.
    pub kind: String,
}

/// Something in a program that is probably a mistake, found by reading it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Warning {
    pub line: u32,
    /// The English text, which the IDE translates; `{}` stands for the subject.
    pub key: String,
    #[serde(default)]
    pub subject: Option<String>,
}

/// From the runtime to the IDE core.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    Ready {
        python_version: String,
        runtime_version: String,
    },
    Stdout {
        text: String,
    },
    Stderr {
        text: String,
    },
    /// The program waits for a line. The prompt was already written to stdout.
    InputRequest,
    /// The program waits at a state until [`crate::Command::DebugNext`].
    Debug(DebugState),
    /// Turtle graphics, in drawing order.
    Draw {
        ops: Vec<Draw>,
    },
    /// Sent before [`Event::Finished`] when the program created or changed files.
    Files {
        written: Vec<SourceFile>,
        /// Files that cannot be kept: not text, too large, too many or inside a folder.
        skipped: Vec<String>,
    },
    /// A run, debug session or shell entry ended.
    Finished {
        status: RunStatus,
        exception: Option<ExceptionInfo>,
        globals: Vec<Variable>,
    },
    Inspected(Inspection),
    /// The reply to [`crate::Command::Complete`].
    Completions {
        id: u32,
        /// What is already typed of the name, which a chosen completion replaces.
        prefix: String,
        items: Vec<Completion>,
    },
    /// The reply to [`crate::Command::Signature`].
    Signature {
        id: u32,
        /// Such as `range(start, stop)`; `None` when nothing is known about the call.
        label: Option<String>,
        /// The first paragraph of the documentation.
        doc: String,
    },
    /// Sent before a program runs, when reading it found something. A syntax error is not among
    /// these: running the program reports it.
    Warnings {
        filename: String,
        items: Vec<Warning>,
    },
    /// The runtime could not do what was asked. Not an error in the user's program.
    Error {
        message: String,
    },
}
