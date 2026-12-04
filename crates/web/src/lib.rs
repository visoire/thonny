//! The browser shell. It draws what `thonny-app` and `thonny-debugger` decide, and carries
//! protocol messages to the Pyodide worker.

mod blobs;
mod browser;
mod codemirror;
mod completion;
mod ide;
mod inspect;
mod runtime;
mod ui;

use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    browser::register_service_worker();
    leptos::mount::mount_to_body(ui::App);
}
