//! While debugging: the chain of active calls, and the view of one of them over the editor, as the
//! window Thonny opens for each call. The rules are in `thonny_app::call_view`.

use leptos::html;
use leptos::prelude::*;
use thonny_app::call_view::{CallLine, Part, call_lines, editor_frame, has_calls, shown_call};
use thonny_debugger::{ExpressionBox, SegmentKind};
use thonny_protocol::Frame;
use wasm_bindgen::JsCast;

use super::panels;
use crate::codemirror::class_of;
use crate::ide::Ide;

fn stack(ide: Ide) -> Vec<Frame> {
    ide.debug.with(|debug| debug.state.as_ref().map(|state| state.stack.clone()).unwrap_or_default())
}

/// One button per active call, the outermost first.
#[component]
pub fn CallBar(ide: Ide) -> impl IntoView {
    let calls = Memo::new(move |_| {
        let stack = stack(ide);
        if !has_calls(&stack) {
            return Vec::new();
        }
        stack
            .into_iter()
            .map(|frame| {
                let module = frame.locals.is_none();
                (frame.id, module, if module { frame.filename } else { frame.code_name })
            })
            .collect::<Vec<_>>()
    });
    // The one on screen: a call in its own view, or the module level code the editor shows.
    let chosen = Memo::new(move |_| {
        let stack = stack(ide);
        match shown_call(&stack, ide.viewed.get()) {
            Some(call) => Some(call.id),
            None => {
                editor_frame(&stack, &ide.filename.get()).filter(|frame| frame.locals.is_none()).map(|frame| frame.id)
            }
        }
    });
    let bar = NodeRef::<html::Ol>::new();
    // A long chain scrolls; the chosen call stays on screen.
    Effect::new(move |_| {
        calls.track();
        chosen.track();
        request_animation_frame(move || {
            let Some(Some(list)) = bar.try_get_untracked() else { return };
            let Ok(Some(button)) = list.query_selector("[aria-current=true]") else { return };
            let Ok(button) = button.dyn_into::<web_sys::HtmlElement>() else { return };
            let (left, width) = (button.offset_left(), list.client_width());
            if left < list.scroll_left() || left + button.offset_width() > list.scroll_left() + width {
                list.set_scroll_left(left + button.offset_width() - width);
            }
        });
    });
    view! {
        {move || {
            let calls = calls.get();
            (!calls.is_empty()).then(|| view! {
                <nav class="call-bar" aria-label=move || ide.text("Active calls")>
                    <ol node_ref=bar>
                        {calls
                            .into_iter()
                            .map(|(id, module, name)| view! {
                                <li>
                                    <button
                                        class:module=module
                                        aria-current=move || (chosen.get() == Some(id)).to_string()
                                        on:click=move |_| ide.view_call(id)
                                    >
                                        {name}
                                    </button>
                                </li>
                            })
                            .collect_view()}
                    </ol>
                </nav>
            })
        }}
    }
}

fn expression_box(found: ExpressionBox) -> impl IntoView {
    view! {
        <span class="expression-box" role="status">
            {found
                .segments
                .into_iter()
                .map(|segment| {
                    let value = segment.kind == SegmentKind::Value;
                    view! { <span class:value=value class:focused=segment.focused>{segment.text}</span> }
                })
                .collect_view()}
        </span>
    }
}

fn is_marked(part: &Part) -> bool {
    matches!(part, Part::Code { focused: true, .. })
}

fn part(part: &Part) -> AnyView {
    match part {
        Part::Code { text, kind, .. } => view! { <span class=class_of(*kind)>{text.clone()}</span> }.into_any(),
        Part::Box(found) => expression_box(found.clone()).into_any(),
    }
}

fn line(line: CallLine, after: bool) -> impl IntoView {
    view! {
        <div class="call-line">
            <span class="number">{line.number}</span>
            <code>
                // One mark around the whole of what is marked, not one around each word.
                {line
                    .parts
                    .chunk_by(|a, b| is_marked(a) == is_marked(b))
                    .map(|run| {
                        let shown = run.iter().map(part).collect_view();
                        if run.first().is_some_and(is_marked) {
                            view! { <mark class:after=after>{shown}</mark> }.into_any()
                        } else {
                            shown.into_any()
                        }
                    })
                    .collect_view()}
            </code>
        </div>
    }
}

/// The function of the chosen call, where Python is in it, and its local variables.
#[component]
pub fn CallView(ide: Ide) -> impl IntoView {
    let call = Memo::new(move |_| shown_call(&stack(ide), ide.viewed.get()).cloned());
    let source = NodeRef::<html::Div>::new();
    // Keeps the marked place on screen, without scrolling anything but the source.
    Effect::new(move |_| {
        call.track();
        request_animation_frame(move || {
            let Some(Some(list)) = source.try_get_untracked() else { return };
            let Ok(Some(place)) = list.query_selector("mark, .expression-box") else { return };
            let Ok(place) = place.dyn_into::<web_sys::HtmlElement>() else { return };
            let (top, height) = (place.offset_top(), list.client_height());
            if top < list.scroll_top() || top + place.offset_height() > list.scroll_top() + height {
                list.set_scroll_top(top - height / 2);
            }
        });
    });
    view! {
        {move || {
            call.with(Option::is_some).then(|| view! {
                <div class="call-view">
                    <div
                        class="call-source"
                        tabindex="0"
                        role="region"
                        aria-label=move || call.with(|call| call.as_ref().map(|call| call.code_name.clone()))
                        node_ref=source
                    >
                        {move || {
                            call.get().map(|call| {
                                let text = ide.debugged_source(&call.filename).unwrap_or_default();
                                let after = call.event.is_after();
                                call_lines(&text, &call).into_iter().map(|shown| line(shown, after)).collect_view()
                            })
                        }}
                    </div>
                    <div class="call-locals" tabindex="0" role="region" aria-label=move || ide.text("Local variables")>
                        <h3>{move || ide.text("Local variables")}</h3>
                        {move || {
                            let variables = call.get().and_then(|call| call.locals).unwrap_or_default();
                            if variables.is_empty() {
                                view! { <p class="empty">{ide.text("No variables yet")}</p> }.into_any()
                            } else {
                                panels::table(ide, variables).into_any()
                            }
                        }}
                    </div>
                </div>
            })
        }}
    }
}
