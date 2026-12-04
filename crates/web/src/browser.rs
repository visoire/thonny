//! Small wrappers around browser APIs. Each does nothing where the API is missing.

use std::time::Duration;

use leptos::prelude::{set_timeout, window};
use thonny_app::Platform;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;

pub fn platform() -> Platform {
    let navigator = window().navigator();
    let agent = navigator.user_agent().unwrap_or_default();
    // iPadOS Safari calls itself a Mac; only the touch points tell them apart.
    if agent.contains("iPad") || (agent.contains("Macintosh") && navigator.max_touch_points() > 1) {
        Platform::IPad
    } else if agent.contains("Macintosh") {
        Platform::Mac
    } else {
        Platform::Desktop
    }
}

pub fn load(key: &str) -> Option<String> {
    window().local_storage().ok()??.get_item(key).ok()?
}

/// `false` when the browser refused, for example because storage is full or blocked.
pub fn store(key: &str, value: &str) -> bool {
    match window().local_storage() {
        Ok(Some(storage)) => storage.set_item(key, value).is_ok(),
        _ => false,
    }
}

/// Whether the page is open in the browser of an iPad or iPhone, not from the Home Screen. Only
/// Safari's engine there has `navigator.standalone`.
pub fn in_ios_browser_tab() -> bool {
    js_sys::Reflect::get(&window().navigator(), &JsValue::from_str("standalone"))
        .is_ok_and(|value| value.as_bool() == Some(false))
}

/// `SharedArrayBuffer` and blocking waits are only available to cross-origin isolated pages.
pub fn is_cross_origin_isolated() -> bool {
    js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("crossOriginIsolated"))
        .is_ok_and(|value| value.is_truthy())
}

/// The address of the app, without anything after `?` or `#`.
pub fn page_address() -> String {
    let location = window().location();
    format!("{}{}", location.origin().unwrap_or_default(), location.pathname().unwrap_or_default())
}

/// Takes the part after `#` out of the address bar, without a new entry in the history.
pub fn drop_fragment() {
    if let Ok(history) = window().history() {
        let _ = history.replace_state_with_url(&JsValue::NULL, "", Some(&page_address()));
    }
}

/// Starts writing `text` to the clipboard. `None` where a page may not.
pub fn copy(text: &str) -> Option<js_sys::Promise> {
    let navigator = window().navigator();
    // Absent on insecure origins.
    let present = js_sys::Reflect::get(&navigator, &JsValue::from_str("clipboard")).ok()?.is_truthy();
    present.then(|| navigator.clipboard().write_text(text))
}

/// The service worker that sees this page's requests, if there is one.
pub fn service_worker_in_charge() -> Option<web_sys::ServiceWorker> {
    let navigator = window().navigator();
    // Absent on insecure origins.
    if !js_sys::Reflect::has(&navigator, &JsValue::from_str("serviceWorker")).unwrap_or(false) {
        return None;
    }
    navigator.service_worker().controller()
}

/// Offers `text` as a file download.
pub fn download(filename: &str, text: &str) -> Result<(), JsValue> {
    let parts = js_sys::Array::of1(&JsValue::from_str(text));
    offer(filename, &web_sys::Blob::new_with_str_sequence(&parts)?)
}

/// Offers `bytes` as a file download.
pub fn download_bytes(filename: &str, bytes: &[u8]) -> Result<(), JsValue> {
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
    offer(filename, &web_sys::Blob::new_with_u8_array_sequence(&parts)?)
}

fn offer(filename: &str, blob: &web_sys::Blob) -> Result<(), JsValue> {
    let url = web_sys::Url::create_object_url_with_blob(blob)?;
    let anchor = leptos::prelude::document().create_element("a")?.dyn_into::<web_sys::HtmlAnchorElement>()?;
    anchor.set_href(&url);
    anchor.set_download(filename);
    anchor.click();
    // Some browsers read the file after `click` returns, so the address lives a while longer.
    set_timeout(
        move || {
            let _ = web_sys::Url::revoke_object_url(&url);
        },
        Duration::from_secs(60),
    );
    Ok(())
}

/// Why a program cannot wait for the page here, and what helps. Pages from plain `http://` on
/// another machine get neither shared memory nor a service worker, so reloading would not help.
pub fn cannot_wait_message() -> &'static str {
    if window().is_secure_context() {
        "input() and debugging need cross-origin isolation. Reload the page once."
    } else {
        "input() and debugging need HTTPS or localhost. This page was loaded without it."
    }
}

/// Installs `sw.js`. It provides offline use and, on hosts that cannot send headers, the
/// cross-origin isolation, which takes effect after one reload.
pub fn register_service_worker() {
    let navigator = window().navigator();
    // Absent on insecure origins.
    if !js_sys::Reflect::has(&navigator, &JsValue::from_str("serviceWorker")).unwrap_or(false) {
        return;
    }
    let container = navigator.service_worker();
    let registration = container.register("sw.js");
    wasm_bindgen_futures::spawn_local(async move {
        if wasm_bindgen_futures::JsFuture::from(registration).await.is_err() || is_cross_origin_isolated() {
            return;
        }
        let Ok(ready) = container.ready() else { return };
        if wasm_bindgen_futures::JsFuture::from(ready).await.is_err() {
            return;
        }
        // Reload once per tab, never in a loop.
        const FLAG: &str = "thonny.isolation-reload";
        if let Ok(Some(session)) = window().session_storage()
            && session.get_item(FLAG).ok().flatten().is_none()
            && session.set_item(FLAG, "1").is_ok()
        {
            let _ = window().location().reload();
        }
    });
}

/// Asks the service worker to keep every file of the app, for use without a server. Called once
/// Python has loaded, so that its large files come from the browser's cache.
pub fn keep_for_offline() {
    let navigator = window().navigator();
    if !js_sys::Reflect::has(&navigator, &JsValue::from_str("serviceWorker")).unwrap_or(false) {
        return;
    }
    let Ok(ready) = navigator.service_worker().ready() else { return };
    wasm_bindgen_futures::spawn_local(async move {
        let Ok(registration) = wasm_bindgen_futures::JsFuture::from(ready).await else { return };
        let Ok(registration) = registration.dyn_into::<web_sys::ServiceWorkerRegistration>() else { return };
        if let Some(worker) = registration.active() {
            let _ = worker.post_message(&JsValue::from_str("keep"));
        }
    });
}

/// Keeps `--visible-height` at the height left by an on-screen keyboard, and calls `resized`
/// with the layout width now and after every change.
pub fn watch_viewport(resized: impl Fn(f64) + 'static) {
    let update = move || {
        let width = window().inner_width().ok().and_then(|value| value.as_f64()).unwrap_or(1200.0);
        let height = window()
            .visual_viewport()
            .map(|viewport| viewport.height())
            .or_else(|| window().inner_height().ok().and_then(|value| value.as_f64()));
        if let Some(height) = height
            && let Some(root) = leptos::prelude::document().document_element()
            && let Ok(root) = root.dyn_into::<web_sys::HtmlElement>()
        {
            let _ = root.style().set_property("--visible-height", &format!("{height}px"));
        }
        resized(width);
    };
    update();
    let listener = Closure::<dyn Fn()>::new(update);
    let callback = listener.as_ref().unchecked_ref();
    let _ = window().add_event_listener_with_callback("resize", callback);
    if let Some(viewport) = window().visual_viewport() {
        let _ = viewport.add_event_listener_with_callback("resize", callback);
    }
    // Lives as long as the page.
    listener.forget();
}

/// Hears every key before the element it is typed into does. The listener lives as long as the
/// page.
pub fn capture_keys(pressed: impl Fn(web_sys::KeyboardEvent) + 'static) {
    let listener = Closure::<dyn Fn(web_sys::KeyboardEvent)>::new(pressed);
    let callback = listener.as_ref().unchecked_ref();
    let _ = window().add_event_listener_with_callback_and_bool("keydown", callback, true);
    listener.forget();
}
