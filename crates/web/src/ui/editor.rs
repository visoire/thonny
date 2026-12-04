//! The editor panel: the file tabs, the find bar, and what CodeMirror is given to show: text,
//! colours, breakpoints, the marked place and the expression box. The rules stay in `thonny-app`.

use leptos::ev;
use leptos::prelude::*;
use thonny_app::call_view::{Viewed, editor_frame};
use thonny_app::highlight::{tokens, utf16_spans};
use thonny_app::names;
use thonny_app::search::matches;
use thonny_app::{CommandId, RuntimeStatus, editing};
use thonny_debugger::position::{byte_offset, byte_offset_of_utf16, utf16_offset};
use thonny_debugger::{SegmentKind, expression_box};
use thonny_protocol::Frame;

use crate::codemirror::colour_of;
use crate::ide::Ide;

/// Longer programs stay uncoloured, so that typing in them stays quick.
const COLOUR_UP_TO_BYTES: usize = 200_000;

/// The frame whose place is marked in the editor, when one runs the file on screen.
fn active_frame(ide: Ide) -> Option<Frame> {
    let filename = ide.filename.get();
    ide.debug.with(|debug| editor_frame(&debug.state.as_ref()?.stack, &filename).cloned())
}

/// One tab per open file.
#[component]
pub fn FileTabs(ide: Ide) -> impl IntoView {
    let tabs = Memo::new(move |_| {
        ide.workspace.with(|files| files.files().iter().map(|file| (file.id, file.name.clone())).collect::<Vec<_>>())
    });
    let can_close = move || CommandId::CloseFile.is_enabled(ide.command_status());
    view! {
        <div class="panel-header file-tabs" role="group" aria-label=move || ide.text("Open files")>
            <For each=move || tabs.get() key=Clone::clone let:tab>
                {
                    let (id, name) = tab;
                    let chosen = move || ide.active_file.get() == id;
                    let closing = {
                        let name = name.clone();
                        move || format!("{}: {name}", ide.text("Close"))
                    };
                    view! {
                        <span class="file-tab" class:active=chosen>
                            <button
                                class="file-name"
                                aria-current=move || chosen().to_string()
                                on:click=move |_| {
                                    ide.select_file(id);
                                    ide.viewed.set(Viewed::Program);
                                }
                            >
                                {name}
                            </button>
                            <button
                                class="file-close"
                                aria-label=closing.clone()
                                title=closing
                                disabled=move || !can_close()
                                on:click=move |_| ide.close_file(id)
                            >
                                "×"
                            </button>
                        </span>
                    }
                }
            </For>
        </div>
    }
}

/// Find and replace, above the text.
#[component]
pub fn FindBar(ide: Ide) -> impl IntoView {
    let search = ide.search;
    let count = move || {
        let needle = search.needle.get();
        if needle.is_empty() {
            return String::new();
        }
        let found = ide.code.with(|code| matches(code, &needle, search.case_sensitive.get()));
        if found.is_empty() {
            return ide.text("Not found");
        }
        let file = ide.active_file.get();
        let at = search.current.get().and_then(|(of, start, _)| {
            (of == file).then(|| found.iter().position(|range| range.start == start)).flatten()
        });
        match at {
            Some(at) => format!("{}/{}", at + 1, found.len()),
            None => found.len().to_string(),
        }
    };
    let locked = move || !CommandId::ToggleComment.is_enabled(ide.command_status());
    let keys = move |event: ev::KeyboardEvent| match event.key().as_str() {
        "Escape" => {
            event.prevent_default();
            ide.close_search();
        }
        "Enter" if !event.is_composing() => {
            event.prevent_default();
            ide.find(!event.shift_key());
        }
        _ => {}
    };
    let field = move |value: RwSignal<String>, label: &'static str, node: NodeRef<leptos::html::Input>| {
        view! {
            <input
                node_ref=node
                type="text"
                aria-label=move || ide.text(label)
                placeholder=move || ide.text(label)
                spellcheck="false"
                {..leptos::attr::custom::custom_attribute("autocorrect", "off")}
                autocapitalize="off"
                autocomplete="off"
                prop:value=move || value.get()
                on:input=move |event| {
                    value.set(event_target_value(&event));
                    search.current.set(None);
                }
                on:keydown=keys
            />
        }
    };
    view! {
        <div class="find-bar" role="search" on:keydown=move |event: ev::KeyboardEvent| {
            if event.key() == "Escape" {
                ide.close_search();
            }
        }>
            <div class="find-row">
                {field(search.needle, "Find", search.field)}
                <output class="find-count" aria-live="polite">{count}</output>
                <button on:click=move |_| ide.find(false)>{move || ide.text("Previous")}</button>
                <button on:click=move |_| ide.find(true)>{move || ide.text("Next")}</button>
                <button
                    class="find-close"
                    aria-label=move || ide.text("Close")
                    title=move || ide.text("Close")
                    on:click=move |_| ide.close_search()
                >
                    "×"
                </button>
            </div>
            <div class="find-row">
                {field(search.replacement, "Replace with", NodeRef::new())}
                <button disabled=locked on:click=move |_| ide.replace()>{move || ide.text("Replace")}</button>
                <button disabled=locked on:click=move |_| ide.replace_all()>{move || ide.text("Replace all")}</button>
                <label>
                    <input
                        type="checkbox"
                        prop:checked=move || search.case_sensitive.get()
                        on:change=move |event| {
                            search.case_sensitive.set(event_target_checked(&event));
                            search.current.set(None);
                        }
                    />
                    {move || ide.text("Case sensitive")}
                </label>
            </div>
        </div>
    }
}

/// Python files and files without an ending are coloured and typed as Python; data files are not.
pub(crate) fn is_python(name: &str) -> bool {
    name.ends_with(".py") || name.ends_with(".pyw") || !name.contains('.')
}

/// The UTF-16 position of a byte offset, as the editor counts.
fn units(code: &str, at: usize) -> u32 {
    u32::try_from(utf16_offset(code, at)).unwrap_or(u32::MAX)
}

/// The part of the program to mark: the match found, the focus of the debug step, or the line of
/// an error. With it, whether to bring it into view.
fn marked_place(ide: Ide, code: &str, name: &str) -> (usize, usize, &'static str, bool) {
    let file = ide.active_file.get();
    let found = ide
        .search
        .current
        .get()
        .filter(|(of, start, end)| *of == file && start < end && code.get(*start..*end).is_some());
    let frame = active_frame(ide);
    let failed_line = ide.exception.with(|exception| {
        exception.as_ref().filter(|error| error.filename.as_deref() == Some(name)).and_then(|error| error.line)
    });
    if let Some((_, start, end)) = found {
        return (start, end, "focus found", true);
    }
    if let Some(frame) = frame {
        let start = byte_offset(code, frame.focus.line, frame.focus.col);
        let end = byte_offset(code, frame.focus.end_line, frame.focus.end_col);
        let class = if frame.event.is_after() { "focus after" } else { "focus" };
        return start.zip(end).map_or((0, 0, "", false), |(start, end)| (start, end, class, true));
    }
    failed_line
        .and_then(|line| {
            let start = byte_offset(code, line, 0)?;
            let end = code[start..].find('\n').map_or(code.len(), |at| start + at);
            Some((start, end, "focus error", false))
        })
        .unwrap_or((0, 0, "", false))
}

/// The box that shows how Python works through an expression, and where in the file it belongs.
fn expression(ide: Ide) -> Option<(u32, web_sys::Element)> {
    let frame = active_frame(ide)?;
    let source = ide.debugged_source(&frame.filename)?;
    let shown = expression_box(&source, &frame)?;
    let start = byte_offset(&source, shown.range.line, shown.range.col)?;
    let element = |tag: &str, class: &str| {
        let element = document().create_element(tag).ok()?;
        element.set_class_name(class);
        Some(element)
    };
    let content = element("div", "expression-box")?;
    content.set_attribute("role", "status").ok()?;
    for segment in shown.segments {
        let class = match (segment.kind, segment.focused) {
            (SegmentKind::Value, true) => "value focused",
            (SegmentKind::Value, false) => "value",
            (SegmentKind::Code, true) => "focused",
            (SegmentKind::Code, false) => "",
        };
        let part = element("span", class)?;
        part.set_text_content(Some(&segment.text));
        content.append_child(&part).ok()?;
    }
    Some((units(&source, start), content))
}

/// Adds `places`, which must be in order, as the editor counts them, each with `kind`.
fn name_spans(code: &str, places: &[std::ops::Range<usize>], kind: u32, spans: &mut Vec<u32>) {
    let (mut byte, mut units) = (0, 0);
    let mut up_to = |at: usize| {
        units += code.get(byte..at).map_or(0, |part| part.encode_utf16().count());
        byte = at;
        u32::try_from(units).unwrap_or(u32::MAX)
    };
    for place in places {
        spans.extend([up_to(place.start), up_to(place.end), kind]);
    }
}

#[component]
pub fn Editor(ide: Ide) -> impl IntoView {
    // A new component per file; the editor keeps the state of the files not on screen.
    let file = ide.active_file.get_untracked();
    let host = NodeRef::<leptos::html::Div>::new();
    let mounted = RwSignal::new(false);
    // `true` while this component is for the file on screen: the others are about to go.
    let current = move || mounted.get() && ide.active_file.get() == file;
    let language = move || ide.settings.with(|settings| settings.language);
    let read_only = Memo::new(move |_| ide.status.get() == RuntimeStatus::Debugging);

    Effect::new(move |_| {
        let Some(parent) = host.get() else { return };
        if mounted.get_untracked() {
            return;
        }
        let name = ide.filename.get_untracked();
        ide.code_editor().mount(
            &parent,
            file as f64,
            &ide.code.get_untracked(),
            is_python(&name),
            &untrack(|| ide.text("Program code")),
            read_only.get_untracked(),
        );
        let caret = ide.code_editor().selection().get(0).as_f64().unwrap_or_default();
        ide.caret.set(caret as u32);
        mounted.set(true);
    });
    on_cleanup(move || {
        if mounted.try_get_untracked() == Some(true) {
            // They belong to this file, and its state is kept without them.
            ide.hide_call_tip();
            ide.drop_completion();
            let open = ide.workspace.with_untracked(|files| files.files().iter().any(|open| open.id == file));
            ide.code_editor().unmount(open);
        }
    });

    Effect::new(move |_| {
        language();
        let (read_only, name) = (read_only.get(), ide.filename.get());
        if current() {
            ide.code_editor().configure(is_python(&name), &untrack(|| ide.text("Program code")), read_only);
        }
    });

    // The text first, as everything else refers to places in it.
    Effect::new(move |_| {
        if !current() {
            return;
        }
        let editor = ide.code_editor();
        let code = ide.code.get();
        // Changed elsewhere than in the editor: a file was opened over it, or a program wrote it.
        if let Some(shown) = editor.text().filter(|shown| *shown != code) {
            let (removed, added) = editing::difference(&shown, &code);
            editor.change(units(&shown, removed.start), units(&shown, removed.end), added, 0, 0, true);
        }

        let name = ide.filename.get();
        let colours = if is_python(&name) && code.len() <= COLOUR_UP_TO_BYTES { tokens(&code) } else { Vec::new() };
        let spans: Vec<u32> =
            utf16_spans(&code, &colours).into_iter().flat_map(|(from, to, kind)| [from, to, colour_of(kind)]).collect();
        editor.colours(&spans);

        let lines = ide.breakpoints.with(|set| set.iter().copied().collect::<Vec<_>>());
        editor.breakpoints(&lines);

        let (start, end, class, reveal) = marked_place(ide, &code, &name);
        editor.mark(units(&code, start), units(&code, end), class);
        if reveal {
            editor.reveal(units(&code, start));
        }
    });

    // The names like the one at the caret, and the local variables.
    Effect::new(move |_| {
        if !current() {
            return;
        }
        ide.code.track();
        let caret = ide.caret.get();
        let (matching, local) = ide.settings.with(|settings| (settings.highlight_names, settings.highlight_locals));
        // As in Thonny, the name at the caret is not looked for while a program runs.
        let busy = matches!(ide.status.get(), RuntimeStatus::Running | RuntimeStatus::Debugging);
        let python = is_python(&ide.filename.get());
        let editor = ide.code_editor();
        // The text as the editor holds it, so that no mark can lie past its end.
        let Some(code) = editor.text() else { return };
        let mut spans = Vec::new();
        if python && local {
            name_spans(&code, &names::locals(&code), 1, &mut spans);
        }
        if python && matching && !busy {
            let at = byte_offset_of_utf16(&code, caret as usize);
            name_spans(&code, &names::references(&code, at), 0, &mut spans);
        }
        editor.names(&spans);
    });

    // The parameters of the call being typed.
    Effect::new(move |_| {
        if !current() {
            return;
        }
        ide.code.track();
        ide.caret.track();
        ide.follow_call_tip();
    });

    Effect::new(move |_| {
        if !current() {
            return;
        }
        let editor = ide.code_editor();
        // Not past the end, should the editor hold less than what is being debugged.
        let length = ide.code.with_untracked(|code| units(code, code.len()));
        match expression(ide) {
            Some((pos, content)) => editor.show_box(pos.min(length), Some(content)),
            None => editor.show_box(0, None),
        }
    });

    view! { <div class="editor" node_ref=host></div> }
}
