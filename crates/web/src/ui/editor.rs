//! A plain text area with line numbers, the focus highlight and the expression box laid under and
//! over it. Phase 1 replaces the text area with CodeMirror 6; the rules stay in `thonny-app`.

use leptos::ev;
use leptos::prelude::*;
use thonny_app::highlight::{Token, TokenKind, tokens};
use thonny_app::search::matches;
use thonny_app::{CommandId, RuntimeStatus, editing};
use thonny_debugger::position::byte_offset;
use thonny_debugger::{SegmentKind, expression_box};
use thonny_protocol::Frame;
use wasm_bindgen::JsCast;

use crate::ide::{Focus, Ide};

const TAB_WIDTH: usize = 4;
/// Longer programs stay uncoloured, so that typing in them stays quick.
const COLOUR_UP_TO_BYTES: usize = 40_000;

fn token_class(kind: TokenKind) -> Option<&'static str> {
    Some(match kind {
        TokenKind::Plain => return None,
        TokenKind::Keyword => "tok-keyword",
        TokenKind::Builtin => "tok-builtin",
        TokenKind::Definition => "tok-definition",
        TokenKind::Number => "tok-number",
        TokenKind::Text => "tok-text",
        TokenKind::Comment => "tok-comment",
        TokenKind::Decorator => "tok-decorator",
    })
}

/// The coloured pieces of `code` between two byte offsets.
fn pieces(code: &str, tokens: &[Token], from: usize, to: usize) -> impl IntoView + use<> {
    tokens
        .iter()
        .filter(|token| token.start < to && token.end > from)
        .map(|token| {
            let text = code[token.start.max(from)..token.end.min(to)].to_owned();
            match token_class(token.kind) {
                Some(class) => view! { <span class=class>{text}</span> }.into_any(),
                None => text.into_any(),
            }
        })
        .collect_view()
}

/// The active frame, when it runs the program in the editor.
fn active_frame(ide: Ide) -> Option<Frame> {
    let filename = ide.filename.get();
    ide.debug.with(|debug| {
        debug.state.as_ref().and_then(|state| state.top()).filter(|frame| frame.filename == filename).cloned()
    })
}

/// Columns on screen before byte offset `offset` of its line.
fn screen_column(source: &str, offset: usize) -> usize {
    let line = source[..offset].rsplit('\n').next().unwrap_or("");
    line.chars().fold(0, |column, c| if c == '\t' { (column / TAB_WIDTH + 1) * TAB_WIDTH } else { column + 1 })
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
                                on:click=move |_| ide.select_file(id)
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

#[component]
pub fn Editor(ide: Ide) -> impl IntoView {
    let scroll = RwSignal::new((0, 0));
    // Return to where this file was left.
    if let Some(place) = ide.place() {
        request_animation_frame(move || {
            if let Some(area) = ide.editor.get_untracked() {
                let _ = area.set_selection_range(place.start, place.end);
                area.set_scroll_left(place.left);
                area.set_scroll_top(place.top);
                // The panel may be gone by now, so setting must not panic.
                let _ = scroll.try_set((area.scroll_left(), area.scroll_top()));
            }
        });
    }
    // After Escape the next Tab leaves the editor, so the keyboard is never trapped.
    let tab_leaves = StoredValue::new(false);
    let lines = Memo::new(move |_| ide.code.with(|code| code.matches('\n').count() + 1));
    let debugging = move || ide.status.get() == RuntimeStatus::Debugging;
    let shift_content = move || {
        let (x, y) = scroll.get();
        format!("translate({}px, {}px)", -x, -y)
    };

    // The coloured program under the text area, split around the focus of the current debug step.
    let highlight = move || {
        let code = ide.code.get();
        let name = ide.filename.get();
        let failed_line = ide.exception.with(|exception| {
            exception.as_ref().filter(|error| error.filename.as_deref() == Some(&name)).and_then(|error| error.line)
        });
        let file = ide.active_file.get();
        let found = ide
            .search
            .current
            .get()
            .filter(|(of, start, end)| *of == file && start < end && code.get(*start..*end).is_some());
        let range = match active_frame(ide) {
            _ if found.is_some() => found.map(|(_, start, end)| (start, end, "focus found")),
            Some(frame) => {
                let start = byte_offset(&code, frame.focus.line, frame.focus.col);
                let end = byte_offset(&code, frame.focus.end_line, frame.focus.end_col);
                let class = if frame.event.is_after() { "focus after" } else { "focus" };
                start.zip(end).map(|(start, end)| (start, end, class))
            }
            None => failed_line.and_then(|line| {
                let start = byte_offset(&code, line, 0)?;
                let end = code[start..].find('\n').map_or(code.len(), |at| start + at);
                Some((start, end, "focus error"))
            }),
        };
        // Data files are not Python and stay uncoloured.
        let python = name.ends_with(".py") || name.ends_with(".pyw") || !name.contains('.');
        let colours = if python && code.len() <= COLOUR_UP_TO_BYTES {
            tokens(&code)
        } else {
            vec![Token { start: 0, end: code.len(), kind: TokenKind::Plain }]
        };
        match range {
            Some((start, end, class)) if start <= end => view! {
                {pieces(&code, &colours, 0, start)}
                <mark class=class>{pieces(&code, &colours, start, end)}</mark>
                {pieces(&code, &colours, end, code.len())}
            }
            .into_any(),
            _ => pieces(&code, &colours, 0, code.len()).into_any(),
        }
    };

    let expression = move || {
        let frame = active_frame(ide)?;
        let source = ide.debugged_source(&frame.filename)?;
        let shown = expression_box(&source, &frame)?;
        let start = byte_offset(&source, shown.range.line, shown.range.col)?;
        let top = shown.range.line - 1;
        let left = screen_column(&source, start);
        let segments = shown
            .segments
            .into_iter()
            .map(|segment| {
                let class = match (segment.kind, segment.focused) {
                    (SegmentKind::Value, true) => "value focused",
                    (SegmentKind::Value, false) => "value",
                    (SegmentKind::Code, true) => "focused",
                    (SegmentKind::Code, false) => "",
                };
                view! { <span class=class>{segment.text}</span> }
            })
            .collect_view();
        Some(view! {
            <div
                class="expression-box"
                role="status"
                style:top=format!("calc(var(--editor-pad) + {top} * var(--line-height))")
                style:left=format!("calc(var(--editor-pad) + {left}ch - 3px)")
            >
                {segments}
            </div>
        })
    };

    let keydown = move |event: ev::KeyboardEvent| {
        let plain = !(event.ctrl_key() || event.alt_key() || event.meta_key()) && !event.is_composing();
        match event.key().as_str() {
            "Escape" => tab_leaves.set_value(true),
            "Tab" if plain && !tab_leaves.get_value() && !untrack(debugging) => {
                event.prevent_default();
                if event.shift_key() {
                    ide.edit(editing::dedent);
                } else {
                    ide.edit(editing::indent);
                }
            }
            "Enter" if plain => {
                event.prevent_default();
                ide.edit(editing::newline);
                tab_leaves.set_value(false);
            }
            "Shift" | "Tab" => {}
            _ => tab_leaves.set_value(false),
        }
    };

    // Bring the marked match, or the part the debugger has reached, into view.
    let marked = NodeRef::<leptos::html::Pre>::new();
    Effect::new(move |_| {
        let found = ide.search.current.get().is_some();
        let stepped = active_frame(ide).is_some();
        if !found && !stepped {
            return;
        }
        request_animation_frame(move || {
            let Some(Some(pre)) = marked.try_get_untracked() else { return };
            let Some(area) = ide.editor.get_untracked() else { return };
            // Every kind of mark carries this class.
            let Ok(Some(mark)) = pre.query_selector("mark.focus") else { return };
            let Ok(mark) = mark.dyn_into::<web_sys::HtmlElement>() else { return };
            let reveal = |at: i32, size: i32, seen: i32, view: i32| {
                (at < seen || at + size > seen + view).then(|| (at - view / 2).max(0))
            };
            if let Some(top) = reveal(mark.offset_top(), mark.offset_height(), area.scroll_top(), area.client_height())
            {
                area.set_scroll_top(top);
            }
            if let Some(left) = reveal(mark.offset_left(), mark.offset_width(), area.scroll_left(), area.client_width())
            {
                area.set_scroll_left(left);
            }
        });
    });

    view! {
        <div class="editor">
            <div class="gutter">
                <div class="gutter-lines" style:transform=move || format!("translateY({}px)", -scroll.get().1)>
                    {move || {
                        (1..=lines.get())
                            .map(|line| {
                                let line = u32::try_from(line).unwrap_or(u32::MAX);
                                let marked = move || ide.breakpoints.with(|set| set.contains(&line));
                                view! {
                                    <button
                                        class="line-number"
                                        class:breakpoint=marked
                                        aria-pressed=move || marked().to_string()
                                        aria-label=move || format!("{} {line}", ide.text("Breakpoint on line"))
                                        on:click=move |_| ide.toggle_breakpoint(line)
                                    >
                                        {line}
                                    </button>
                                }
                            })
                            .collect_view()
                    }}
                </div>
            </div>
            <div class="code-area">
                <div class="under" aria-hidden="true">
                    <pre class="highlight" node_ref=marked style:transform=shift_content>{highlight}</pre>
                </div>
                <textarea
                    node_ref=ide.editor
                    aria-label=move || ide.text("Program code")
                    wrap="off"
                    spellcheck="false"
                    {..leptos::attr::custom::custom_attribute("autocorrect", "off")}
                    autocapitalize="off"
                    autocomplete="off"
                    readonly=debugging
                    prop:value=move || ide.code.get()
                    on:input=move |event| {
                        ide.set_code(event_target_value(&event));
                        ide.exception.set(None);
                        // The marked place has moved.
                        ide.search.current.set(None);
                    }
                    on:keydown=keydown
                    on:focus=move |_| ide.focus.set(Focus::Editor)
                    on:scroll=move |_| {
                        if let Some(area) = ide.editor.get_untracked() {
                            scroll.set((area.scroll_left(), area.scroll_top()));
                        }
                    }
                ></textarea>
                <div class="over">
                    <div style:transform=shift_content>{expression}</div>
                </div>
            </div>
        </div>
    }
}
