//! Messages between the IDE core and the Python runtime (`python/thonny_rt`).
//!
//! Every message is one JSON object carrying the protocol version `v` and a `type` tag. Natively the
//! messages travel as JSON lines over stdio; in the browser as strings through `postMessage` and a
//! `SharedArrayBuffer`. The Python side mirrors these types by hand, so a change here is a change in
//! `python/thonny_rt` too, and [`PROTOCOL_VERSION`] moves when old messages stop being readable.

mod command;
mod draw;
mod event;
mod range;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub use command::{Breakpoints, Command, DebugMode, FastStep, SourceFile};
pub use draw::{Draw, TurtleLook};
pub use event::{
    Completion, DebugState, Evaluation, Event, ExceptionInfo, Frame, Inspection, ObjectInfo, RunStatus, StepEvent,
    ValueInfo, Variable, Warning,
};
pub use range::TextRange;

/// The version both sides send. Mirrored by `PROTOCOL_VERSION` in `python/thonny_rt/__init__.py`.
pub const PROTOCOL_VERSION: u32 = 5;

#[derive(Serialize, Deserialize)]
struct Envelope<T> {
    v: u32,
    #[serde(flatten)]
    body: T,
}

#[derive(Deserialize)]
struct VersionOnly {
    v: u32,
}

/// Why a message could not be read or written.
#[derive(Debug)]
pub enum ProtocolError {
    /// The peer speaks another protocol version.
    Version { found: u32 },
    /// Not a message of the expected kind.
    Json(serde_json::Error),
}

impl std::fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Version { found } => {
                write!(f, "protocol version {found}, expected {PROTOCOL_VERSION}")
            }
            Self::Json(error) => write!(f, "malformed protocol message: {error}"),
        }
    }
}

impl std::error::Error for ProtocolError {}

/// Writes `body` as one line of JSON, without the line break.
pub fn encode<T: Serialize>(body: &T) -> Result<String, ProtocolError> {
    serde_json::to_string(&Envelope { v: PROTOCOL_VERSION, body }).map_err(ProtocolError::Json)
}

/// Reads one message. The version is checked first, so a newer peer is reported as such.
pub fn decode<T: DeserializeOwned>(line: &str) -> Result<T, ProtocolError> {
    let VersionOnly { v } = serde_json::from_str(line).map_err(ProtocolError::Json)?;
    if v != PROTOCOL_VERSION {
        return Err(ProtocolError::Version { found: v });
    }
    serde_json::from_str::<Envelope<T>>(line).map(|envelope| envelope.body).map_err(ProtocolError::Json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_and_events_survive_a_round_trip() {
        let command = Command::Debug {
            source: "x = 1\n".into(),
            filename: "main.py".into(),
            mode: DebugMode::Nicer,
            files: vec![SourceFile::text("daten.txt", "ä\n"), SourceFile::binary("bild/a.bin", &[0xff, 0])],
            breakpoints: Breakpoints::from([("main.py".into(), [1].into())]),
        };
        assert_eq!(decode::<Command>(&encode(&command).unwrap()).unwrap(), command);

        let range = TextRange { line: 1, col: 0, end_line: 1, end_col: 5 };
        let value = ValueInfo { id: u64::MAX, type_name: "int".into(), repr: "1".into() };
        let event = Event::Debug(DebugState {
            stack: vec![Frame {
                id: 1,
                code_name: "<module>".into(),
                filename: "main.py".into(),
                first_line: 1,
                event: StepEvent::AfterExpression,
                focus: range,
                current_statement: Some(range),
                root_expression: Some(range),
                evaluations: vec![Evaluation { range, value: value.clone() }],
                locals: None,
                globals: vec![Variable { name: "x".into(), value }],
            }],
            visible: true,
            exception: None,
            breakpoint: true,
        });
        assert_eq!(decode::<Event>(&encode(&event).unwrap()).unwrap(), event);
    }

    #[test]
    fn questions_about_a_program_and_their_answers_are_read_as_python_writes_them() {
        let command = Command::Complete { id: 3, source: "pri".into(), at: 3, files: Vec::new() };
        assert_eq!(decode::<Command>(&encode(&command).unwrap()).unwrap(), command);
        let command = Command::Signature { id: 4, source: "f(".into(), paren: 1, files: Vec::new() };
        assert_eq!(decode::<Command>(&encode(&command).unwrap()).unwrap(), command);

        let line = r#"{"v":5,"type":"completions","id":3,"prefix":"pri","items":[{"name":"print","kind":"function"}]}"#;
        let items = vec![Completion { name: "print".into(), kind: "function".into() }];
        assert_eq!(decode::<Event>(line).unwrap(), Event::Completions { id: 3, prefix: "pri".into(), items });
        let line = r#"{"v":5,"type":"signature","id":4,"label":null,"doc":""}"#;
        assert_eq!(decode::<Event>(line).unwrap(), Event::Signature { id: 4, label: None, doc: String::new() });
        let line = r#"{"v":5,"type":"warnings","filename":"a.py","items":[{"line":2,"key":"{}","subject":null}]}"#;
        let items = vec![Warning { line: 2, key: "{}".into(), subject: None }];
        assert_eq!(decode::<Event>(line).unwrap(), Event::Warnings { filename: "a.py".into(), items });
    }

    #[test]
    fn another_version_is_reported_as_a_version_error() {
        let line = r#"{"v":999,"type":"something_new"}"#;
        assert!(matches!(decode::<Command>(line), Err(ProtocolError::Version { found: 999 })));
    }
}
