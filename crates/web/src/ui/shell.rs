use leptos::ev;
use leptos::prelude::*;
use thonny_app::{RuntimeStatus, ShellStream, editing};
use thonny_debugger::position::byte_offset_of_utf16;

use crate::ide::{Focus, Ide};

#[component]
pub fn Shell(ide: Ide) -> impl IntoView {
    let typed = RwSignal::new(String::new());
    let history = StoredValue::new(Vec::<String>::new());
    let position = StoredValue::new(0usize);
    let output = NodeRef::<leptos::html::Div>::new();

    // Follow the output.
    Effect::new(move |_| {
        ide.shell.track();
        ide.waiting_input.track();
        request_animation_frame(move || {
            // The panel may be gone by now: `output` belongs to it, so reading it must not panic.
            if let Some(Some(area)) = output.try_get_untracked() {
                area.set_scroll_top(area.scroll_height());
            }
        });
    });

    // A program asking for input gets the keyboard. Waiting for the next frame, because the field
    // is still disabled, or not yet there, when the request arrives.
    Effect::new(move |_| {
        if ide.waiting_input.get() {
            request_animation_frame(move || {
                if let Some(input) = ide.shell_input.get_untracked() {
                    let _ = input.focus();
                }
            });
        }
    });

    let accepts_input = move || ide.waiting_input.get() || ide.status.get() == RuntimeStatus::Idle;

    let submit = move || {
        let text = typed.get_untracked();
        if !text.trim().is_empty() {
            history.update_value(|history| history.push(text.trim_end().to_owned()));
        }
        position.set_value(history.with_value(Vec::len));
        typed.set(String::new());
        ide.submit_shell(text);
    };

    let keydown = move |event: ev::KeyboardEvent| {
        if event.is_composing() || event.ctrl_key() || event.meta_key() || event.alt_key() {
            return;
        }
        let Some(field) = ide.shell_input.get_untracked() else { return };
        let value = field.value();
        let caret = byte_offset_of_utf16(&value, field.selection_start().ok().flatten().unwrap_or(0) as usize);
        match event.key().as_str() {
            "Enter" => {
                event.prevent_default();
                let waiting = ide.waiting_input.get_untracked();
                // Shift+Enter always starts a new line; Enter does while something is still open.
                let at_end = value[caret..].trim().is_empty();
                if !waiting && (event.shift_key() || !(at_end && editing::is_complete(&value))) {
                    let edit = editing::newline(&value, caret, caret);
                    typed.set(edit.text.clone());
                    field.set_value(&edit.text);
                    let at = edit.text[..edit.start].encode_utf16().count() as u32;
                    let _ = field.set_selection_range(at, at);
                } else {
                    submit();
                }
            }
            // The arrows move within several lines and recall history at the first and last.
            key @ ("ArrowUp" | "ArrowDown") => {
                let step: isize = if key == "ArrowUp" { -1 } else { 1 };
                let more = if step < 0 { &value[..caret] } else { &value[caret..] };
                if more.contains('\n') || event.shift_key() {
                    return;
                }
                event.prevent_default();
                history.with_value(|history| {
                    let next = position.get_value().saturating_add_signed(step).min(history.len());
                    position.set_value(next);
                    typed.set(history.get(next).cloned().unwrap_or_default());
                });
            }
            _ => {}
        }
    };

    let rows = move || typed.with(|text| text.matches('\n').count() + 1).min(8).to_string();
    view! {
        <div class="shell" on:click=move |_| {
            // Clicking into the output goes to the prompt, unless text is being selected.
            let selecting = window().get_selection().ok().flatten().is_some_and(|s| !s.is_collapsed());
            if !selecting && let Some(input) = ide.shell_input.get_untracked() {
                let _ = input.focus();
            }
        }>
            <div class="shell-output" node_ref=output role="log" aria-live="polite">
                {move || ide.shell.with(|log| log.is_trimmed()).then(|| view! {
                    <div class="system">{ide.text("(older output was removed)")}</div>
                })}
                <For
                    each=move || ide.shell.with(|log| log.chunks().cloned().collect::<Vec<_>>())
                    key=|chunk| (chunk.id, chunk.text.len())
                    children=|chunk| {
                        let class = match chunk.stream {
                            ShellStream::Out => "out",
                            ShellStream::Err => "err",
                            ShellStream::Echo => "echo",
                            ShellStream::System => "system",
                        };
                        view! { <span class=class>{chunk.text}</span> }
                    }
                />
            </div>
            <div class="shell-line" class:waiting=move || ide.waiting_input.get()>
                <span class="prompt" aria-hidden="true">
                    {move || if ide.waiting_input.get() { "…" } else { ">>>" }}
                </span>
                <textarea
                    node_ref=ide.shell_input
                    rows=rows
                    wrap="off"
                    aria-label=move || ide.text("Shell input")
                    spellcheck="false"
                    {..leptos::attr::custom::custom_attribute("autocorrect", "off")}
                    autocapitalize="off"
                    autocomplete="off"
                    enterkeyhint="send"
                    disabled=move || !accepts_input()
                    prop:value=move || typed.get()
                    on:input=move |event| typed.set(event_target_value(&event))
                    on:keydown=keydown
                    on:focus=move |_| ide.focus.set(Focus::Shell)
                ></textarea>
            </div>
        </div>
    }
}
