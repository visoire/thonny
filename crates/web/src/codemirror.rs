//! The code editor, CodeMirror 6, reached through `web/editor-bridge.js`. The bridge only passes
//! things on; what a key does and what is marked is decided here and in `thonny-app`.

use leptos::prelude::*;
use thonny_app::RuntimeStatus;
use thonny_app::highlight::TokenKind;
use thonny_app::{complete, editing};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::ide::{Focus, Ide};

#[wasm_bindgen(raw_module = "./editor-bridge.js")]
extern "C" {
    #[derive(Clone)]
    pub type CodeEditor;

    #[wasm_bindgen(js_name = createEditor)]
    fn create_editor(
        classes: &js_sys::Array,
        changed: &js_sys::Function,
        pressed: &js_sys::Function,
        typed: &js_sys::Function,
        gutter: &js_sys::Function,
        focused: &js_sys::Function,
        moved: &js_sys::Function,
        completions: &js_sys::Function,
    ) -> CodeEditor;

    #[wasm_bindgen(method)]
    pub fn mount(
        this: &CodeEditor,
        parent: &web_sys::Element,
        file: f64,
        text: &str,
        python: bool,
        label: &str,
        read_only: bool,
    );
    #[wasm_bindgen(method)]
    pub fn unmount(this: &CodeEditor, keep: bool);
    #[wasm_bindgen(method)]
    pub fn configure(this: &CodeEditor, python: bool, label: &str, read_only: bool);
    /// `None` while no editor is on screen.
    #[wasm_bindgen(method)]
    pub fn text(this: &CodeEditor) -> Option<String>;
    #[wasm_bindgen(method)]
    pub fn selection(this: &CodeEditor) -> js_sys::Array;
    #[wasm_bindgen(method)]
    pub fn change(
        this: &CodeEditor,
        from: u32,
        to: u32,
        insert: &str,
        select_from: u32,
        select_to: u32,
        from_app: bool,
    );
    #[wasm_bindgen(method)]
    pub fn select(this: &CodeEditor, from: u32, to: u32);
    #[wasm_bindgen(method)]
    pub fn reveal(this: &CodeEditor, pos: u32);
    #[wasm_bindgen(method)]
    pub fn focus(this: &CodeEditor);
    #[wasm_bindgen(method)]
    pub fn undo(this: &CodeEditor);
    #[wasm_bindgen(method)]
    pub fn redo(this: &CodeEditor);
    #[wasm_bindgen(method, js_name = selectAll)]
    pub fn select_all(this: &CodeEditor);
    #[wasm_bindgen(method)]
    pub fn breakpoints(this: &CodeEditor, lines: &[u32]);
    #[wasm_bindgen(method)]
    pub fn colours(this: &CodeEditor, spans: &[u32]);
    #[wasm_bindgen(method)]
    pub fn mark(this: &CodeEditor, from: u32, to: u32, class: &str);
    #[wasm_bindgen(method)]
    pub fn names(this: &CodeEditor, spans: &[u32]);
    #[wasm_bindgen(method, js_name = "box")]
    pub fn show_box(this: &CodeEditor, pos: u32, content: Option<web_sys::Element>);
    /// The call tip above the line of `pos`.
    #[wasm_bindgen(method)]
    pub fn tip(this: &CodeEditor, pos: u32, content: Option<web_sys::Element>);
    /// Opens the list of completions, which asks the `completions` callback.
    #[wasm_bindgen(method)]
    pub fn suggest(this: &CodeEditor);
}

/// The CSS classes of the colour kinds, in the order of `TokenKind`.
const CLASSES: [&str; 8] =
    ["", "tok-keyword", "tok-builtin", "tok-definition", "tok-number", "tok-text", "tok-comment", "tok-decorator"];

/// The number under which the bridge knows the class of a kind.
pub fn colour_of(kind: TokenKind) -> u32 {
    match kind {
        TokenKind::Plain => 0,
        TokenKind::Keyword => 1,
        TokenKind::Builtin => 2,
        TokenKind::Definition => 3,
        TokenKind::Number => 4,
        TokenKind::Text => 5,
        TokenKind::Comment => 6,
        TokenKind::Decorator => 7,
    }
}

pub fn class_of(kind: TokenKind) -> &'static str {
    CLASSES.get(colour_of(kind) as usize).copied().unwrap_or_default()
}

/// A function for JavaScript. It lives as long as the page, as the editor does.
fn function<T: ?Sized + wasm_bindgen::closure::WasmClosure>(closure: Closure<T>) -> js_sys::Function {
    closure.into_js_value().unchecked_into()
}

/// Makes the one editor of the app and connects it to the state.
pub fn create(ide: Ide) -> CodeEditor {
    let classes = CLASSES.iter().map(|class| wasm_bindgen::JsValue::from_str(class)).collect::<js_sys::Array>();
    // Nothing reactive may be made here: it would belong to the file on screen and go with it.
    let tab_leaves = ide.tab_leaves;
    let changed = Closure::<dyn Fn(String)>::new(move |text: String| {
        let begins_argument = ide.code.with_untracked(|before| {
            let (removed, added) = editing::difference(before, &text);
            removed.is_empty() && complete::begins_argument(added)
        });
        if begins_argument {
            ide.help.tip_wanted.set_value(true);
        }
        ide.set_code(text);
        ide.exception.set(None);
        ide.warnings.set(None);
        // The marked place has moved.
        ide.search.current.set(None);
    });
    let pressed = Closure::<dyn Fn(String)>::new(move |key: String| match key.as_str() {
        "Escape" => {
            ide.hide_call_tip();
            tab_leaves.set_value(true);
        }
        "Shift" | "Tab" => {}
        _ => tab_leaves.set_value(false),
    });
    let typed = Closure::<dyn Fn(String) -> bool>::new(move |name: String| {
        let debugging = ide.status.get_untracked() == RuntimeStatus::Debugging;
        if name == "Enter" {
            ide.edit(editing::newline);
            tab_leaves.set_value(false);
            return true;
        }
        // Not handled: the browser then moves the focus.
        if tab_leaves.get_value() || debugging {
            return false;
        }
        if name == "Shift-Tab" {
            ide.edit(editing::dedent);
        } else {
            ide.tab_in_editor();
        }
        true
    });
    let gutter = Closure::<dyn Fn(u32)>::new(move |line| ide.toggle_breakpoint(line));
    let focused = Closure::<dyn Fn()>::new(move || ide.focus.set(Focus::Editor));
    let moved = Closure::<dyn Fn(u32)>::new(move |caret| ide.caret.set(caret));
    let completions = Closure::<dyn Fn(u32) -> wasm_bindgen::JsValue>::new(move |caret| {
        ide.editor_made().map_or(wasm_bindgen::JsValue::NULL, |editor| ide.completions_at(&editor, caret))
    });
    create_editor(
        &classes,
        &function(changed),
        &function(pressed),
        &function(typed),
        &function(gutter),
        &function(focused),
        &function(moved),
        &function(completions),
    )
}
