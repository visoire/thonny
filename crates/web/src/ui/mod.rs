//! The Thonny layout: toolbar on top, editor above the shell, variables, stack and assistant on
//! the right. Narrow screens get one column with a segment switcher below the editor.

mod editor;
mod icons;
mod panels;
mod shell;
mod toolbar;

use leptos::ev;
use leptos::prelude::*;
use thonny_app::keymap::Pressed;
use thonny_app::{Layout, LayoutClass, PanelId, Region, Theme, command_for};
use wasm_bindgen::JsCast;

use crate::ide::{Ide, MAX_FILE_BYTES};

#[component]
pub fn App() -> impl IntoView {
    let ide = Ide::new();

    let handle = window_event_listener(ev::keydown, move |event| {
        let (key, code) = (event.key(), event.code());
        let pressed = Pressed {
            key: &key,
            code: &code,
            ctrl: event.ctrl_key(),
            shift: event.shift_key(),
            alt: event.alt_key(),
            meta: event.meta_key(),
        };
        if let Some(command) = command_for(&pressed, ide.platform) {
            // Also when disabled: Ctrl+R must not reload the page and lose a running program.
            event.prevent_default();
            ide.execute(command);
        }
    });
    on_cleanup(move || handle.remove());

    Effect::new(move |_| {
        let (theme, language) = ide.settings.with(|settings| (settings.theme, settings.language));
        if let Some(root) = document().document_element() {
            let _ = match theme {
                Theme::System => root.remove_attribute("data-theme"),
                Theme::Light => root.set_attribute("data-theme", "light"),
                Theme::Dark => root.set_attribute("data-theme", "dark"),
            };
            let _ = root.set_attribute("lang", language.tag());
        }
    });

    let layout = Memo::new(move |_| {
        let debugging = ide.debug.with(|debug| debug.state.is_some());
        let failed = ide.exception.with(Option::is_some);
        ide.settings.with(|settings| Layout::new(settings, debugging, failed))
    });

    let open_file = move |event: ev::Event| {
        let input = event.target().and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok());
        let Some(input) = input else { return };
        let Some(file) = input.files().and_then(|files| files.get(0)) else { return };
        // So choosing the same file again fires another change.
        input.set_value("");
        if file.size() > MAX_FILE_BYTES {
            ide.report("The file is too large for the editor (more than 1 MB).");
            return;
        }
        let name = file.name();
        wasm_bindgen_futures::spawn_local(async move {
            let read = wasm_bindgen_futures::JsFuture::from(file.text()).await;
            match read.ok().and_then(|text| text.as_string()) {
                Some(text) => ide.open_file(name, &text),
                None => ide.report("The file could not be read."),
            }
        });
    };

    view! {
        <div class="app" style=move || format!("--code-size: {}px", ide.settings.with(|s| s.font_size))>
            <toolbar::Toolbar ide/>
            <input type="file" accept=".py,.txt,text/x-python" class="hidden" node_ref=ide.file_input on:change=open_file/>
            {move || ide.notice.get().map(|key| view! { <div class="notice" role="status">{ide.text(key)}</div> })}
            {move || ide.not_stored.get().then(|| view! {
                <div class="notice" role="alert">
                    {ide.text("Your program is not being kept in this browser. Use Save before you close the page.")}
                </div>
            })}
            {move || match ide.layout.get() {
                LayoutClass::Wide => wide(ide, layout).into_any(),
                LayoutClass::Narrow => narrow(ide, layout).into_any(),
            }}
            <toolbar::SymbolBar ide/>
            <toolbar::StatusBar ide/>
        </div>
    }
}

fn wide(ide: Ide, layout: Memo<Layout>) -> impl IntoView {
    let region = move |at: Region| {
        move || {
            layout
                .with(|layout| layout.in_region(at).collect::<Vec<_>>())
                .into_iter()
                .map(|panel| frame(ide, panel))
                .collect_view()
        }
    };
    let has_right = move || {
        layout.with(|l| {
            l.in_region(Region::RightTop).next().is_some() || l.in_region(Region::RightBottom).next().is_some()
        })
    };
    view! {
        <main class="workbench wide" class:no-right=move || !has_right()>
            <div class="column main-column">
                {frame(ide, PanelId::Editor)}
                {frame(ide, PanelId::Shell)}
            </div>
            <div class="column right-column">
                {region(Region::RightTop)}
                {region(Region::RightBottom)}
            </div>
        </main>
    }
}

fn narrow(ide: Ide, layout: Memo<Layout>) -> impl IntoView {
    let selected = Memo::new(move |_| {
        let tab = ide.tab.get();
        if layout.with(|layout| layout.contains(tab)) { tab } else { PanelId::Shell }
    });
    view! {
        <main class="workbench narrow">
            {frame(ide, PanelId::Editor)}
            <div class="segments" role="tablist">
                {move || {
                    layout
                        .with(|layout| layout.switchable().collect::<Vec<_>>())
                        .into_iter()
                        .map(|panel| view! {
                            <button
                                role="tab"
                                aria-selected=move || (selected.get() == panel).to_string()
                                on:click=move |_| ide.tab.set(panel)
                            >
                                {move || ide.text(panel.title())}
                            </button>
                        })
                        .collect_view()
                }}
            </div>
            {move || frame(ide, selected.get())}
        </main>
    }
}

fn frame(ide: Ide, panel: PanelId) -> impl IntoView {
    let body = match panel {
        PanelId::Editor => view! { <editor::Editor ide/> }.into_any(),
        PanelId::Shell => view! { <shell::Shell ide/> }.into_any(),
        PanelId::Variables => view! { <panels::Variables ide/> }.into_any(),
        PanelId::Stack => view! { <panels::Stack ide/> }.into_any(),
        PanelId::Assistant => view! { <panels::Assistant ide/> }.into_any(),
    };
    let class = format!("panel panel-{}", panel.title().to_lowercase());
    view! {
        <section class=class aria-label=move || ide.text(panel.title())>
            <h2 class="panel-header">
                <span class="panel-tab">
                    {move || if panel == PanelId::Editor { ide.filename.get() } else { ide.text(panel.title()) }}
                </span>
            </h2>
            {body}
        </section>
    }
}
