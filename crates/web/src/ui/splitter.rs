//! The lines between panels that can be dragged, or moved with the arrow keys.

use leptos::ev;
use leptos::prelude::*;
use thonny_app::settings::{EDITOR_SHARE, EDITOR_SHARE_RANGE, SIDE_WIDTH_RANGE};
use wasm_bindgen::JsCast;

use crate::ide::Ide;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Split {
    /// Between the editor and the shell.
    Rows,
    /// Between the editor and the panels beside it.
    Side,
}

fn element(event: &web_sys::Event) -> Option<web_sys::Element> {
    event.current_target()?.dyn_into().ok()
}

/// The width the side panels have now.
fn side_width(splitter: &web_sys::Element) -> i32 {
    splitter.next_element_sibling().map_or(0, |side| side.get_bounding_client_rect().width().round() as i32)
}

#[component]
pub fn Splitter(ide: Ide, split: Split) -> impl IntoView {
    let rows = split == Split::Rows;
    let value = move || ide.settings.with(|s| if rows { u16::from(s.editor_share) } else { s.side_width });
    let reset = move || {
        ide.settings.update(|s| if rows { s.editor_share = EDITOR_SHARE } else { s.side_width = 0 });
    };
    let drag = move |event: ev::PointerEvent| {
        let Some(splitter) = element(&event) else { return };
        if !splitter.has_pointer_capture(event.pointer_id()) {
            return;
        }
        let Some(parent) = splitter.parent_element() else { return };
        let area = parent.get_bounding_client_rect();
        if rows {
            if area.height() > 0.0 {
                let share = (f64::from(event.client_y()) - area.top()) / area.height() * 100.0;
                ide.settings.update(|s| s.set_editor_share(share.round() as i32));
            }
        } else {
            let width = area.right() - f64::from(event.client_x());
            ide.settings.update(|s| s.set_side_width(width.round() as i32));
        }
    };
    let keys = move |event: ev::KeyboardEvent| {
        let step = match (rows, event.key().as_str()) {
            (true, "ArrowDown") | (false, "ArrowLeft") => 1,
            (true, "ArrowUp") | (false, "ArrowRight") => -1,
            (_, "Home") => {
                event.prevent_default();
                reset();
                return;
            }
            _ => return,
        };
        event.prevent_default();
        let Some(splitter) = element(&event) else { return };
        ide.settings.update(|s| {
            if rows {
                s.set_editor_share(i32::from(s.editor_share) + step * 5);
            } else {
                let now = if s.side_width == 0 { side_width(&splitter) } else { i32::from(s.side_width) };
                s.set_side_width(now + step * 24);
            }
        });
    };
    let (low, high) = if rows {
        (u16::from(*EDITOR_SHARE_RANGE.start()), u16::from(*EDITOR_SHARE_RANGE.end()))
    } else {
        (*SIDE_WIDTH_RANGE.start(), *SIDE_WIDTH_RANGE.end())
    };
    view! {
        <div
            class=if rows { "splitter rows" } else { "splitter side" }
            role="separator"
            tabindex="0"
            aria-orientation=if rows { "horizontal" } else { "vertical" }
            aria-label=move || ide.text(if rows { "Height of editor and shell" } else { "Width of the side panels" })
            aria-valuemin=low.to_string()
            aria-valuemax=high.to_string()
            aria-valuenow=move || Some(value()).filter(|value| *value > 0).map(|value| value.to_string())
            on:pointerdown=move |event: ev::PointerEvent| {
                // No text selection while dragging.
                event.prevent_default();
                if let Some(splitter) = element(&event) {
                    let _ = splitter.set_pointer_capture(event.pointer_id());
                }
            }
            on:pointermove=drag
            on:dblclick=move |_| reset()
            on:keydown=keys
        ></div>
    }
}
