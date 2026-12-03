//! A plain text area with line numbers, the focus highlight and the expression box laid under and
//! over it. Phase 1 replaces the text area with CodeMirror 6; the rules stay in `thonny-app`.

use leptos::ev;
use leptos::prelude::*;
use thonny_app::highlight::{Token, TokenKind, tokens};
use thonny_app::{RuntimeStatus, editing};
use thonny_debugger::position::byte_offset;
use thonny_debugger::{SegmentKind, expression_box};
use thonny_protocol::Frame;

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

#[component]
pub fn Editor(ide: Ide) -> impl IntoView {
    let scroll = RwSignal::new((0, 0));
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
        let failed_line = ide.exception.with(|exception| exception.as_ref().and_then(|e| e.line));
        let range = match active_frame(ide) {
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
        let colours = if code.len() <= COLOUR_UP_TO_BYTES {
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
        let source = ide.debug.with(|debug| debug.source.clone());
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
                    <pre class="highlight" style:transform=shift_content>{highlight}</pre>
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
                        ide.code.set(event_target_value(&event));
                        ide.exception.set(None);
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
