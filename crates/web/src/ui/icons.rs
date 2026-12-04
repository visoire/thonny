//! Line icons drawn for this project (MIT OR Apache-2.0) on a 24 by 24 grid. They take the colour
//! of the text around them; words next to them or in the tooltip carry the meaning.

use leptos::prelude::*;
use thonny_app::{CommandId, Theme};

#[derive(Clone, Copy)]
pub struct Icon {
    path: &'static str,
    filled: bool,
}

const fn line(path: &'static str) -> Icon {
    Icon { path, filled: false }
}

const fn solid(path: &'static str) -> Icon {
    Icon { path, filled: true }
}

pub const GLOBE: Icon =
    line("M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18 M3 12h18 M12 3c3.2 3 3.2 15 0 18 M12 3c-3.2 3-3.2 15 0 18");
pub const LAYOUT: Icon = line("M4 5h16v14H4Z M4 9h16 M10 9v10");
pub const SLIDERS: Icon = line("M4 7h10 M18 7h2 M16 5v4 M4 17h2 M10 17h10 M8 15v4");
pub const CHECK: Icon = line("M5 12.5l4.5 4.5L19 7.5");
pub const HELP: Icon =
    line("M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18 M9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.7.3-1 .9-1 1.7v.5 M12 17h.01");
pub const HIDE_KEYBOARD: Icon = line("M3 4h18v11H3Z M7 8h.01 M12 8h.01 M17 8h.01 M8 11.5h8 M9 18l3 3 3-3");

pub fn theme(theme: Theme) -> Icon {
    match theme {
        Theme::System => line("M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18 M12 3v18 M12 8h7 M12 12h9 M12 16h7"),
        Theme::Light => line(
            "M12 8a4 4 0 1 0 0 8a4 4 0 1 0 0-8 M12 2v2.5 M12 19.5V22 M2 12h2.5 M19.5 12H22 \
             M4.9 4.9l1.8 1.8 M17.3 17.3l1.8 1.8 M4.9 19.1l1.8-1.8 M17.3 6.7l1.8-1.8",
        ),
        Theme::Dark => line("M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5Z"),
    }
}

/// The icon of a toolbar button.
pub fn command(command: CommandId) -> Icon {
    use CommandId as C;
    match command {
        C::NewFile => line("M13 3H6v18h12V8Z M13 3v5h5 M12 11v6 M9 14h6"),
        C::OpenFile => line("M3 19V5h6l2 2.5h8V11 M3 19l3.5-8H22l-3.5 8Z"),
        C::SaveFile => line("M4 4h12l4 4v12H4Z M8 4v5h7V4 M8 20v-6h8v6"),
        C::Run => solid("M7 4.5v15l12.5-7.5Z"),
        C::DebugNicer => line(
            "M8 11a4 4 0 0 1 8 0v4a4 4 0 0 1-8 0Z M12 11v8 M9.5 7.5 7.5 4.5 M14.5 7.5l2-3 \
             M8 13H3.5 M16 13h4.5 M8.5 17l-3.5 2.5 M15.5 17l3.5 2.5",
        ),
        C::StopRestart => solid("M6 6h12v12H6Z"),
        C::StepOver => line("M4 13a8 8 0 0 1 15-3.5 M20 4v6h-6 M12 17.5a1.5 1.5 0 1 0 0 3a1.5 1.5 0 1 0 0-3"),
        C::StepInto => line("M12 3v11 M7.5 9.5 12 14l4.5-4.5 M12 17.5a1.5 1.5 0 1 0 0 3a1.5 1.5 0 1 0 0-3"),
        C::StepOut => line("M12 14V3 M7.5 7.5 12 3l4.5 4.5 M12 17.5a1.5 1.5 0 1 0 0 3a1.5 1.5 0 1 0 0-3"),
        C::Resume => line("M5 5v14 M10 5l10 7-10 7Z"),
        C::RunToCursor => line("M3 12h12 M10.5 7.5 15 12l-4.5 4.5 M20 4v16"),
        C::StepBack => line("M4 9h11a5 5 0 0 1 0 10H9 M8 5 4 9l4 4"),
        _ => line("M12 11a1 1 0 1 0 0 2a1 1 0 1 0 0-2"),
    }
}

pub fn draw(icon: Icon) -> impl IntoView {
    view! {
        <svg class="icon" class:filled=icon.filled viewBox="0 0 24 24" aria-hidden="true" focusable="false">
            <path d=icon.path></path>
        </svg>
    }
}
