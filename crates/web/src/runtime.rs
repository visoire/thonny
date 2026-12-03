//! The page's end of the Pyodide worker (`web/worker-bootstrap.js`).
//!
//! An idle worker takes commands by `postMessage`. A busy one cannot receive messages, so answers
//! to a running program (input, the next debug step) go into a `SharedArrayBuffer` it waits on:
//! two `i32` words (state, length), then the UTF-8 JSON. A second buffer of one word is Pyodide's
//! interrupt buffer: writing 2 (SIGINT) into it raises `KeyboardInterrupt` in the running program.

use thonny_protocol::{Command, Event, decode, encode};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

use crate::browser;

/// Largest answer, mirrored in `worker-bootstrap.js`.
const ANSWER_BYTES: u32 = 256 * 1024;
const HEADER_BYTES: u32 = 8;

/// What the worker reports.
pub enum Message {
    Event(Event),
    /// Pyodide is not on the server.
    Unavailable(String),
    /// The worker itself failed.
    Broken(String),
}

struct Answers {
    header: js_sys::Int32Array,
    body: js_sys::Uint8Array,
}

pub struct Runtime {
    worker: web_sys::Worker,
    answers: Option<Answers>,
    interrupt: Option<js_sys::Int32Array>,
    _on_message: Closure<dyn Fn(web_sys::MessageEvent)>,
    _on_error: Closure<dyn Fn(web_sys::ErrorEvent)>,
}

impl Runtime {
    pub fn start(report: impl Fn(Message) + Clone + 'static) -> Result<Self, JsValue> {
        let options = web_sys::WorkerOptions::new();
        options.set_type(web_sys::WorkerType::Module);
        let worker = web_sys::Worker::new_with_options("worker-bootstrap.js", &options)?;

        let on_event = report.clone();
        let on_message = Closure::<dyn Fn(web_sys::MessageEvent)>::new(move |event: web_sys::MessageEvent| {
            if let Some(message) = parse(&event.data()) {
                on_event(message);
            }
        });
        worker.set_onmessage(Some(on_message.as_ref().unchecked_ref()));

        let on_error = Closure::<dyn Fn(web_sys::ErrorEvent)>::new(move |event: web_sys::ErrorEvent| {
            report(Message::Broken(event.message()));
        });
        worker.set_onerror(Some(on_error.as_ref().unchecked_ref()));

        let init = js_sys::Object::new();
        set(&init, "kind", &JsValue::from_str("init"))?;
        let answers = if browser::is_cross_origin_isolated() {
            let buffer = js_sys::SharedArrayBuffer::new(HEADER_BYTES + ANSWER_BYTES);
            set(&init, "buffer", &buffer)?;
            Some(Answers {
                header: js_sys::Int32Array::new_with_byte_offset_and_length(&buffer, 0, 2),
                body: js_sys::Uint8Array::new_with_byte_offset(&buffer, HEADER_BYTES),
            })
        } else {
            None
        };
        let interrupt = if answers.is_some() {
            let buffer = js_sys::SharedArrayBuffer::new(4);
            set(&init, "interrupt", &buffer)?;
            Some(js_sys::Int32Array::new(&buffer))
        } else {
            None
        };
        worker.post_message(&init)?;

        Ok(Self { worker, answers, interrupt, _on_message: on_message, _on_error: on_error })
    }

    /// Whether a running program can wait for the page.
    pub fn can_block(&self) -> bool {
        self.answers.is_some()
    }

    /// Gives a command to the idle worker.
    pub fn send(&self, command: &Command) -> Result<(), JsValue> {
        let json = encode(command).map_err(|error| JsValue::from_str(&error.to_string()))?;
        let message = js_sys::Object::new();
        set(&message, "kind", &JsValue::from_str("command"))?;
        set(&message, "json", &JsValue::from_str(&json))?;
        // An interrupt left over from before must not stop the new command.
        if let Some(interrupt) = &self.interrupt {
            js_sys::Atomics::store(interrupt, 0, 0)?;
        }
        self.worker.post_message(&message)
    }

    /// Raises `KeyboardInterrupt` in the computing program.
    pub fn interrupt(&self) -> Result<(), JsValue> {
        let Some(interrupt) = &self.interrupt else {
            return Err(JsValue::from_str("the page is not cross-origin isolated"));
        };
        js_sys::Atomics::store(interrupt, 0, 2)?;
        Ok(())
    }

    /// Answers the program the worker is running.
    pub fn answer(&self, command: &Command) -> Result<(), JsValue> {
        let Some(answers) = &self.answers else {
            return Err(JsValue::from_str("the page is not cross-origin isolated"));
        };
        let json = encode(command).map_err(|error| JsValue::from_str(&error.to_string()))?;
        let length = u32::try_from(json.len()).ok().filter(|length| *length <= ANSWER_BYTES);
        let Some(length) = length else {
            return Err(JsValue::from_str("the input is too long"));
        };
        if js_sys::Atomics::load(&answers.header, 0)? != 0 {
            return Err(JsValue::from_str("the program has not read the previous answer"));
        }
        answers.body.subarray(0, length).copy_from(json.as_bytes());
        js_sys::Atomics::store(&answers.header, 1, length as i32)?;
        js_sys::Atomics::store(&answers.header, 0, 1)?;
        js_sys::Atomics::notify(&answers.header, 0)?;
        Ok(())
    }
}

impl Drop for Runtime {
    /// Stopping a program means ending its worker.
    fn drop(&mut self) {
        self.worker.set_onmessage(None);
        self.worker.set_onerror(None);
        self.worker.terminate();
    }
}

fn set(object: &js_sys::Object, key: &str, value: &JsValue) -> Result<(), JsValue> {
    js_sys::Reflect::set(object, &JsValue::from_str(key), value).map(|_| ())
}

fn parse(data: &JsValue) -> Option<Message> {
    let field = |name: &str| js_sys::Reflect::get(data, &JsValue::from_str(name)).ok()?.as_string();
    match field("kind")?.as_str() {
        "event" => Some(match decode::<Event>(&field("json")?) {
            Ok(event) => Message::Event(event),
            Err(error) => Message::Broken(error.to_string()),
        }),
        "unavailable" => Some(Message::Unavailable(field("reason").unwrap_or_default())),
        "broken" => Some(Message::Broken(field("reason").unwrap_or_default())),
        _ => None,
    }
}
