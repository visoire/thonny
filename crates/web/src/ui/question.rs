//! The one dialog that asks for a yes or a line of text. The browser's own `confirm` and `prompt`
//! are blocked in some embedded pages and look foreign in an installed app.

use std::future::Future;

use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;

use crate::ide::Ide;

#[derive(Clone, Copy)]
pub struct Question {
    dialog: NodeRef<html::Dialog>,
    field: NodeRef<html::Input>,
    cancel: NodeRef<html::Button>,
    text: RwSignal<String>,
    /// The translation key of the button that accepts.
    accept: RwSignal<&'static str>,
    /// Ends the wait for the answer.
    answered: StoredValue<Option<js_sys::Function>, LocalStorage>,
}

impl Question {
    pub fn new() -> Self {
        Self {
            dialog: NodeRef::new(),
            field: NodeRef::new(),
            cancel: NodeRef::new(),
            text: RwSignal::new(String::new()),
            accept: RwSignal::new("OK"),
            answered: StoredValue::new_local(None),
        }
    }

    pub fn is_open(self) -> bool {
        self.dialog.get_untracked().is_some_and(|dialog| dialog.open())
    }

    /// Asks for a line of text, starting with `value`. `None` when the user cancels.
    pub fn line(self, text: String, value: &str) -> impl Future<Output = Option<String>> + use<> {
        let answer = self.show(text, "OK", Some(value));
        async move { wait(answer).await.and_then(|answer| answer.as_string()) }
    }

    /// Asks whether to go on. `accept` names what happens then.
    pub fn confirm(self, text: String, accept: &'static str) -> impl Future<Output = bool> + use<> {
        let answer = self.show(text, accept, None);
        async move { wait(answer).await.is_some_and(|answer| answer.as_string().is_some()) }
    }

    /// Opens the dialog at once: a tablet shows its keyboard only for focus given in the tap.
    fn show(self, text: String, accept: &'static str, value: Option<&str>) -> Option<js_sys::Promise> {
        let dialog = self.dialog.get_untracked()?;
        let field = self.field.get_untracked()?;
        if dialog.open() {
            return None;
        }
        self.text.set(text);
        self.accept.set(accept);
        field.set_hidden(value.is_none());
        field.set_value(value.unwrap_or_default());
        // Escape leaves the value as it is, so it must not still say yes from last time.
        dialog.set_return_value("");
        let promise = js_sys::Promise::new(&mut |resolve, _| self.answered.set_value(Some(resolve)));
        dialog.show_modal().ok()?;
        if value.is_some() {
            let _ = field.focus();
            field.select();
        } else if let Some(cancel) = self.cancel.get_untracked() {
            // Enter must not close or replace a file by accident.
            let _ = cancel.focus();
        }
        Some(promise)
    }

    fn closed(self) {
        let accepted = self.dialog.get_untracked().is_some_and(|dialog| dialog.return_value() == "ok");
        let field = self.field.get_untracked();
        let answer = match field.filter(|_| accepted) {
            Some(field) => JsValue::from_str(&field.value()),
            None => JsValue::NULL,
        };
        if let Some(resolve) = self.answered.try_update_value(Option::take).flatten() {
            let _ = resolve.call1(&JsValue::NULL, &answer);
        }
    }

    fn dismiss(self) {
        if let Some(dialog) = self.dialog.get_untracked() {
            dialog.close_with_return_value("cancel");
        }
    }
}

async fn wait(answer: Option<js_sys::Promise>) -> Option<JsValue> {
    JsFuture::from(answer?).await.ok()
}

#[component]
pub fn Ask(ide: Ide) -> impl IntoView {
    let question = ide.question;
    view! {
        <dialog
            class="ask"
            node_ref=question.dialog
            aria-labelledby="ask-text"
            on:close=move |_| question.closed()
        >
            <form method="dialog">
                <label id="ask-text" for="ask-field">{move || question.text.get()}</label>
                <input
                    id="ask-field"
                    type="text"
                    node_ref=question.field
                    spellcheck="false"
                    autocapitalize="off"
                    autocomplete="off"
                    {..leptos::attr::custom::custom_attribute("autocorrect", "off")}
                    enterkeyhint="done"
                />
                <div class="ask-buttons">
                    <button type="button" node_ref=question.cancel on:click=move |_| question.dismiss()>
                        {move || ide.text("Cancel")}
                    </button>
                    // The only submit button, so Enter in the field means this one.
                    <button type="submit" value="ok" class="accept">{move || ide.text(question.accept.get())}</button>
                </div>
            </form>
        </dialog>
    }
}
