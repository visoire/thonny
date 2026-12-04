//! The Thonny layout: toolbar on top, editor above the shell, variables, stack and assistant on
//! the right. Narrow screens get one column with a segment switcher below the editor.

mod about;
mod call_view;
mod editor;
mod files;
mod icons;
mod inspect;
mod options;
mod panels;
mod plot;
mod question;
mod shell;
mod splitter;
mod toolbar;
mod turtle;

pub(crate) use editor::is_python;
pub use question::Question;

use leptos::ev;
use leptos::prelude::*;
use thonny_app::keymap::Pressed;
use thonny_app::workspace::{MAX_BINARY_BYTES, MAX_BINARY_TOTAL};
use thonny_app::{CommandId, FileError, Layout, LayoutClass, PanelId, Region, Theme, command_for};
use wasm_bindgen::JsCast;

use crate::browser;
use crate::ide::Ide;

#[component]
pub fn App() -> impl IntoView {
    let ide = Ide::new();

    // Before the editor sees the key: the keymap in `thonny-app` decides, not CodeMirror's.
    browser::capture_keys(move |event| {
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
            // Ctrl+C copies when something is selected, and does nothing special while idle.
            if command == CommandId::Interrupt
                && (has_selection() || !command.is_enabled(untrack(|| ide.command_status())))
            {
                return;
            }
            // Also when disabled: Ctrl+R must not reload the page and lose a running program.
            event.prevent_default();
            event.stop_propagation();
            // Nothing happens behind an open dialog.
            let behind = [ide.about, ide.options]
                .iter()
                .any(|dialog| dialog.get_untracked().is_some_and(|dialog| dialog.open()));
            if !behind && !ide.question.is_open() {
                ide.execute(command);
            }
        }
    });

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
        let failed = ide.exception.with(Option::is_some) || ide.warnings.with(Option::is_some);
        let drawn = ide.drawn.get();
        ide.settings.with(|settings| Layout::new(settings, debugging, failed, drawn))
    });

    let open_file = move |event: ev::Event| {
        let input = event.target().and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok());
        let Some(input) = input else { return };
        let Some(list) = input.files() else { return };
        let chosen: Vec<_> = (0..list.length()).filter_map(|at| list.get(at)).collect();
        // So choosing the same file again fires another change.
        input.set_value("");
        wasm_bindgen_futures::spawn_local(async move {
            // One after the other, so the tabs keep the order of the choice.
            for file in chosen {
                // Before reading it: a ZIP may hold as much as all its files together.
                let zip = file.name().to_lowercase().ends_with(".zip");
                let largest = if zip { MAX_BINARY_TOTAL } else { MAX_BINARY_BYTES };
                if file.size() > largest as f64 {
                    ide.report_file(&file.name(), FileError::TooLarge.message());
                    continue;
                }
                match wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await {
                    Ok(buffer) => ide.open_file(file.name(), js_sys::Uint8Array::new(&buffer).to_vec()).await,
                    Err(_) => ide.report_file(&file.name(), "The file could not be read."),
                }
            }
        });
    };

    view! {
        <div class="app" style=move || format!("--code-size: {}px", ide.settings.with(|s| s.font_size))>
            <toolbar::Toolbar ide/>
            <input
                type="file"
                multiple
                class="hidden"
                node_ref=ide.file_input
                on:change=open_file
            />
            {move || ide.notice.get().map(|key| view! { <div class="notice" role="status">{ide.text(key)}</div> })}
            {move || ide.home_hint.get().then(|| view! {
                <div class="notice choice home-hint" role="status">
                    <span>{move || ide.text(
                        "Safari may delete the files kept here after some days without a visit. The app on the Home Screen (Share, then “Add to Home Screen”) is spared, but starts without your files: save them first.",
                    )}</span>
                    <button on:click=move |_| ide.close_home_hint()>{move || ide.text("OK")}</button>
                </div>
            })}
            {move || ide.not_stored.get().then(|| view! {
                <div class="notice" role="alert">
                    {ide.text("Your program is not being kept in this browser. Use Save before you close the page.")}
                </div>
            })}
            {move || ide.changed_elsewhere.get().then(|| view! {
                <div class="notice choice" role="alert">
                    <span>{move || ide.text(
                        "These files were changed in another tab. Until you choose, this tab does not keep your changes.",
                    )}</span>
                    <button on:click=move |_| ide.load_other_files()>
                        {move || ide.text("Load the other version")}
                    </button>
                    <button on:click=move |_| ide.keep_these_files()>
                        {move || ide.text("Keep this version")}
                    </button>
                </div>
            })}
            {move || match ide.layout.get() {
                LayoutClass::Wide => wide(ide, layout).into_any(),
                LayoutClass::Narrow => narrow(ide, layout).into_any(),
            }}
            <toolbar::SymbolBar ide/>
            <toolbar::StatusBar ide/>
            <about::About ide/>
            <options::Options ide/>
            <question::Ask ide/>
        </div>
    }
}

/// Whether text is selected, in the page or in the focused field.
fn has_selection() -> bool {
    if window().get_selection().ok().flatten().is_some_and(|selection| !selection.is_collapsed()) {
        return true;
    }
    let Some(active) = document().active_element() else { return false };
    let differs = |start: Result<Option<u32>, wasm_bindgen::JsValue>,
                   end: Result<Option<u32>, wasm_bindgen::JsValue>| {
        matches!((start, end), (Ok(Some(start)), Ok(Some(end))) if start != end)
    };
    if let Some(area) = active.dyn_ref::<web_sys::HtmlTextAreaElement>() {
        return differs(area.selection_start(), area.selection_end());
    }
    active
        .dyn_ref::<web_sys::HtmlInputElement>()
        .is_some_and(|input| differs(input.selection_start(), input.selection_end()))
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
        <main
            class="workbench wide"
            class:no-right=move || !has_right()
            style=move || {
                ide.settings.with(|settings| {
                    let side = match settings.side_width {
                        0 => String::new(),
                        width => format!("--side-width: {width}px;"),
                    };
                    format!("--editor-share: {};{side}", settings.editor_share)
                })
            }
        >
            <div class="column main-column">
                {frame(ide, PanelId::Editor)}
                <splitter::Splitter ide split=splitter::Split::Rows/>
                {frame(ide, PanelId::Shell)}
            </div>
            <splitter::Splitter ide split=splitter::Split::Side/>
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
        // A new component per file; the editor keeps one undo history for each.
        PanelId::Editor => {
            let editor = move || {
                ide.active_file.track();
                if ide.binary.get() {
                    view! { <files::BinaryFile ide/> }.into_any()
                } else {
                    view! { <editor::Editor ide/> }.into_any()
                }
            };
            view! {
                <call_view::CallBar ide/>
                <div class="code-area">
                    {editor}
                    <call_view::CallView ide/>
                </div>
            }
            .into_any()
        }
        PanelId::Shell => {
            // A memo, so that another setting does not make the plot anew.
            let plotting = Memo::new(move |_| ide.settings.with(|settings| settings.show_plotter));
            view! {
                <div class="shell-area">
                    <shell::Shell ide/>
                    {move || plotting.get().then(|| view! { <plot::Plotter ide/> })}
                </div>
            }
            .into_any()
        }
        PanelId::Turtle => view! { <turtle::Turtle ide/> }.into_any(),
        PanelId::Files => view! { <files::Files ide/> }.into_any(),
        PanelId::Variables => view! { <panels::Variables ide/> }.into_any(),
        PanelId::Outline => view! { <panels::Outline ide/> }.into_any(),
        PanelId::Stack => view! { <panels::Stack ide/> }.into_any(),
        PanelId::Assistant => view! { <panels::Assistant ide/> }.into_any(),
        PanelId::Heap => view! { <inspect::Heap ide/> }.into_any(),
        PanelId::Inspector => view! { <inspect::Inspector ide/> }.into_any(),
    };
    // "Turtle graphics" becomes "panel-turtle".
    let name = panel.title().split(' ').next().unwrap_or_default().to_lowercase();
    let class = format!("panel panel-{name}");
    let header =
        if panel == PanelId::Editor {
            let find_bar = move || ide.search.open.get().then(|| view! { <editor::FindBar ide/> });
            view! { <editor::FileTabs ide/> {find_bar} }.into_any()
        } else {
            // The drawing stays after the program ended, until it is closed or the next run.
            let close = (panel == PanelId::Turtle).then(|| view! {
            <button class="panel-close" on:click=move |_| ide.close_drawing()>{move || ide.text("Close")}</button>
        });
            view! {
                <h2 class="panel-header">
                    <span class="panel-tab">{move || ide.text(panel.title())}</span>
                    {close}
                </h2>
            }
            .into_any()
        };
    view! {
        <section class=class aria-label=move || ide.text(panel.title())>
            {header}
            {body}
        </section>
    }
}
