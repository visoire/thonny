//! Completions and call tips: asking Python and showing what it answers. When a question makes
//! sense is decided in `thonny_app::complete`; the answer is worked out by
//! `python/thonny_rt/analysis.py`.

use js_sys::{Array, Function, Promise};
use leptos::prelude::*;
use thonny_app::{RuntimeStatus, complete, editing};
use thonny_debugger::position::{byte_offset_of_utf16, utf16_offset};
use thonny_protocol::{Command, Completion, SourceFile};
use wasm_bindgen::JsValue;

use crate::codemirror::CodeEditor;
use crate::ide::Ide;
use crate::ui::is_python;

/// What the editor waits for: the question, where the caret was, and how to answer it.
#[derive(Clone)]
struct Wanted {
    id: u32,
    caret: u32,
    resolve: Function,
}

/// The call whose parameters are asked for or shown.
#[derive(Clone, Copy)]
struct Tip {
    id: u32,
    file: u64,
    /// The byte offset of its `(`.
    paren: usize,
}

#[derive(Clone, Copy)]
pub struct Help {
    questions: StoredValue<u32>,
    completion: StoredValue<Option<Wanted>, LocalStorage>,
    tip: StoredValue<Option<Tip>>,
    /// A `(` or `,` was just typed.
    pub tip_wanted: StoredValue<bool>,
}

impl Help {
    pub fn new() -> Self {
        Self {
            questions: StoredValue::new(0),
            completion: StoredValue::new_local(None),
            tip: StoredValue::new(None),
            tip_wanted: StoredValue::new(false),
        }
    }
}

impl Ide {
    /// Whether Python can be asked about the program on screen.
    pub fn can_complete(self) -> bool {
        self.status.get_untracked() == RuntimeStatus::Idle
            && !self.binary.get_untracked()
            && is_python(&self.filename.get_untracked())
    }

    /// Asks for completions at the caret, as the Complete command and Tab do.
    pub fn complete(self) {
        if self.can_complete()
            && let Some((editor, ..)) = self.on_screen()
        {
            editor.focus();
            // The editor then asks `completions_at`.
            editor.suggest();
        }
    }

    /// Tab in the editor: completes after a name or a dot, as in Thonny, and indents elsewhere.
    pub fn tab_in_editor(self) {
        let completes = self.can_complete()
            && self
                .on_screen()
                .is_some_and(|(_, code, start, end)| start == end && complete::tab_completes(&code, start));
        if completes {
            self.complete();
        } else {
            self.edit(editing::indent);
        }
    }

    /// The editor wants the completions at `caret`, in UTF-16 units: a promise of the place they
    /// start and their names, or `null`.
    pub fn completions_at(self, editor: &CodeEditor, caret: u32) -> JsValue {
        self.drop_completion();
        let Some(code) = editor.text() else { return JsValue::NULL };
        let at = byte_offset_of_utf16(&code, caret as usize);
        if !self.can_complete() || complete::in_text_or_comment(&code, at) {
            return JsValue::NULL;
        }
        let id = self.next_question();
        let mut resolve = None;
        let promise = Promise::new(&mut |answer, _| resolve = Some(answer));
        let Some(resolve) = resolve else { return JsValue::NULL };
        self.help.completion.set_value(Some(Wanted { id, caret, resolve }));
        let files = self.python_files();
        self.send(&Command::Complete { id, at: complete::characters(&code, at), source: code, files });
        promise.into()
    }

    pub fn take_completions(self, id: u32, prefix: &str, items: Vec<Completion>) {
        let Some(wanted) = self.help.completion.get_value().filter(|wanted| wanted.id == id) else { return };
        self.help.completion.set_value(None);
        let answer = if items.is_empty() {
            JsValue::NULL
        } else {
            let typed = u32::try_from(prefix.encode_utf16().count()).unwrap_or(0);
            let list = Array::new();
            list.push(&wanted.caret.saturating_sub(typed).into());
            for item in items {
                list.push(&item.name.into());
            }
            list.into()
        };
        let _ = wanted.resolve.call1(&JsValue::NULL, &answer);
    }

    /// Tells the editor that nothing is coming.
    pub fn drop_completion(self) {
        if let Some(wanted) = self.help.completion.get_value() {
            self.help.completion.set_value(None);
            let _ = wanted.resolve.call1(&JsValue::NULL, &JsValue::NULL);
        }
    }

    /// Asks what the call around the caret takes.
    pub fn ask_call_tip(self) {
        let Some((_, code, caret, _)) = self.on_screen() else { return };
        let Some(paren) = complete::open_call(&code, caret).filter(|_| self.can_complete()) else {
            self.hide_call_tip();
            return;
        };
        let id = self.next_question();
        self.help.tip.set_value(Some(Tip { id, file: self.active_file.get_untracked(), paren }));
        let files = self.python_files();
        self.send(&Command::Signature { id, paren: complete::characters(&code, paren), source: code, files });
    }

    /// After the text or the caret changed: asks for the tip of a call just begun, and takes the
    /// tip away once the caret has left its call.
    pub fn follow_call_tip(self) {
        let typed = self.help.tip_wanted.get_value();
        self.help.tip_wanted.set_value(false);
        let shown = self.help.tip.get_value();
        if !typed && shown.is_none() {
            return;
        }
        let Some((_, code, caret, _)) = self.on_screen() else { return };
        let call = complete::open_call(&code, caret);
        let same = shown.is_some_and(|tip| tip.file == self.active_file.get_untracked() && Some(tip.paren) == call);
        if same {
            return;
        }
        if typed && call.is_some() {
            self.ask_call_tip();
        } else {
            self.hide_call_tip();
        }
    }

    pub fn take_signature(self, id: u32, label: Option<String>, doc: &str) {
        let Some(tip) = self.help.tip.get_value().filter(|tip| tip.id == id) else { return };
        let Some((editor, code, ..)) = self.on_screen() else { return };
        if tip.file != self.active_file.get_untracked() || tip.paren > code.len() {
            return;
        }
        // The record stays when nothing is known, so that the next comma does not ask again.
        let shown = label.and_then(|label| tip_element(&label, doc));
        editor.tip(u32::try_from(utf16_offset(&code, tip.paren)).unwrap_or(0), shown);
    }

    pub fn hide_call_tip(self) {
        if self.help.tip.get_value().is_none() {
            return;
        }
        self.help.tip.set_value(None);
        if let Some((editor, ..)) = self.on_screen() {
            editor.tip(0, None);
        }
    }

    fn next_question(self) -> u32 {
        let id = self.help.questions.get_value().wrapping_add(1);
        self.help.questions.set_value(id);
        id
    }

    /// The project's Python files, which the program on screen can import.
    fn python_files(self) -> Vec<SourceFile> {
        let mut files = self.workspace.with_untracked(|open| open.sources());
        files.retain(|file| file.name.ends_with(".py"));
        files
    }
}

fn tip_element(label: &str, doc: &str) -> Option<web_sys::Element> {
    let element = |tag: &str, class: &str, text: &str| {
        let element = document().create_element(tag).ok()?;
        element.set_class_name(class);
        element.set_text_content(Some(text));
        Some(element)
    };
    let tip = element("div", "call-tip", "")?;
    // Read out by screen readers, as it appears without being asked for.
    tip.set_attribute("role", "status").ok()?;
    let called = element("code", "", label)?;
    tip.append_child(&called).ok()?;
    if !doc.is_empty() {
        let about = element("div", "call-doc", doc)?;
        tip.append_child(&about).ok()?;
    }
    Some(tip)
}
