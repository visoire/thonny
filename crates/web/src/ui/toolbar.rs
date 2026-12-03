use leptos::prelude::*;
use thonny_app::editing::SYMBOL_BAR;
use thonny_app::menu::{MENUS, MenuItem, toolbar};
use thonny_app::{CommandId, RuntimeStatus, Theme, UiMode, shortcuts};
use wasm_bindgen::JsCast;

use crate::ide::{Focus, Ide};

/// The glyph above a toolbar caption. The caption carries the meaning.
fn glyph(command: CommandId) -> &'static str {
    use CommandId as C;
    match command {
        C::NewFile => "＋",
        C::OpenFile => "📂",
        C::SaveFile => "💾",
        C::Run => "▶",
        C::DebugNicer => "🐞",
        C::StepOver => "↷",
        C::StepInto => "↓",
        C::StepOut => "↑",
        C::Resume => "⏵",
        C::StepBack => "↶",
        C::StopRestart => "■",
        _ => "•",
    }
}

/// Menu label plus shortcut, for tooltips and menus.
fn hint(ide: Ide, command: CommandId) -> String {
    let mut text = if command.is_implemented() {
        ide.text(command.label())
    } else {
        format!("{} ({})", ide.text(command.label()), ide.text("Planned, not built yet"))
    };
    if ide.settings.with(|settings| settings.is_checked(command)) == Some(true) {
        text.insert_str(0, "✓ ");
    }
    if command == CommandId::CycleTheme {
        text = format!("{text}: {}", theme_name(ide));
    }
    if let Some(chord) = shortcuts(command, ide.platform).first() {
        text.push_str("  ");
        text.push_str(&chord.label(ide.platform));
    }
    text
}

/// The chosen theme. The first click can lead to one that looks the same, so it is named.
fn theme_name(ide: Ide) -> String {
    ide.text(match ide.settings.with(|settings| settings.theme) {
        Theme::System => "Auto",
        Theme::Light => "Light",
        Theme::Dark => "Dark",
    })
}

#[component]
pub fn Toolbar(ide: Ide) -> impl IntoView {
    let mode = Memo::new(move |_| ide.settings.with(|settings| settings.mode));
    view! {
        <header>
            {move || (mode.get() == UiMode::Regular).then(|| view! { <MenuBar ide/> })}
            <div class="toolbar" role="toolbar" aria-label=move || ide.text("Toolbar")>
                {move || {
                    toolbar(mode.get())
                        .iter()
                        .map(|&command| view! {
                            <button
                                class=format!("tool tool-{}", command.name())
                                title=move || hint(ide, command)
                                disabled=move || !command.is_enabled(ide.command_status())
                                on:click=move |_| ide.execute(command)
                            >
                                <span class="glyph" aria-hidden="true">{glyph(command)}</span>
                                <span class="caption">{move || ide.text(command.caption())}</span>
                            </button>
                        })
                        .collect_view()
                }}
                <span class="spacer"></span>
                {move || (mode.get() == UiMode::Simple).then(|| view! {
                    <button class="link" on:click=move |_| ide.execute(CommandId::RegularMode)>
                        {move || ide.text(CommandId::RegularMode.label())}
                    </button>
                })}
                <button class="link" on:click=move |_| ide.execute(CommandId::CycleTheme)>
                    {move || format!("{}: {}", ide.text(CommandId::CycleTheme.caption()), theme_name(ide))}
                </button>
            </div>
        </header>
    }
}

#[component]
fn MenuBar(ide: Ide) -> impl IntoView {
    // Which menu is open.
    let open = RwSignal::new(None::<&'static str>);
    view! {
        <nav class="menubar" on:keydown=move |event| if event.key() == "Escape" { open.set(None) }>
            {MENUS
                .iter()
                .map(|menu| view! {
                    <div class="menu">
                        <button
                            aria-haspopup="true"
                            aria-expanded=move || (open.get() == Some(menu.title)).to_string()
                            on:click=move |_| {
                                let next = (open.get_untracked() != Some(menu.title)).then_some(menu.title);
                                open.set(next);
                            }
                        >
                            {move || ide.text(menu.title)}
                        </button>
                        {move || (open.get() == Some(menu.title)).then(|| view! {
                            <div class="menu-items">
                                {menu
                                    .items
                                    .iter()
                                    .map(|item| match *item {
                                        MenuItem::Separator => view! { <hr/> }.into_any(),
                                        MenuItem::Command(command) => view! {
                                            <button
                                                disabled=move || !command.is_enabled(ide.command_status())
                                                on:click=move |_| {
                                                    open.set(None);
                                                    ide.execute(command);
                                                }
                                            >
                                                {move || hint(ide, command)}
                                            </button>
                                        }
                                        .into_any(),
                                    })
                                    .collect_view()}
                            </div>
                        })}
                    </div>
                })
                .collect_view()}
            {move || open.get().map(|_| view! { <div class="menu-scrim" on:click=move |_| open.set(None)></div> })}
        </nav>
    }
}

/// Characters that are hard to reach on a tablet's on-screen keyboard.
#[component]
pub fn SymbolBar(ide: Ide) -> impl IntoView {
    // Off whenever the field it would type into cannot take text.
    let cannot_type = move || match ide.focus.get() {
        Focus::Editor => ide.status.get() == RuntimeStatus::Debugging,
        Focus::Shell => !ide.waiting_input.get() && ide.status.get() != RuntimeStatus::Idle,
    };
    view! {
        <div class="symbolbar" role="toolbar" aria-label=move || ide.text("Symbols")>
            {SYMBOL_BAR
                .iter()
                .map(|&symbol| view! {
                    <button
                        // Keeps the focus, and with it the on-screen keyboard, in the text field.
                        on:pointerdown=|event| event.prevent_default()
                        on:mousedown=|event| event.prevent_default()
                        on:click=move |_| ide.type_symbol(symbol)
                        disabled=cannot_type
                    >
                        {symbol}
                    </button>
                })
                .collect_view()}
            <button
                class="symbol-done"
                on:pointerdown=|event| event.prevent_default()
                on:click=|_| {
                    if let Some(active) = document().active_element()
                        && let Ok(active) = active.dyn_into::<web_sys::HtmlElement>()
                    {
                        let _ = active.blur();
                    }
                }
            >
                "⌄"
            </button>
        </div>
    }
}

#[component]
pub fn StatusBar(ide: Ide) -> impl IntoView {
    let text = move || {
        let key = match ide.status.get() {
            RuntimeStatus::Loading => "Loading Python…",
            RuntimeStatus::Unavailable => "Python is not available",
            RuntimeStatus::Idle => "Ready",
            RuntimeStatus::Running => "Running",
            RuntimeStatus::Debugging => "Debugging",
        };
        let mut text = ide.text(key);
        if ide.debug.with(|debug| debug.in_past) {
            text = format!("{text} · {}", ide.text("Looking at an earlier step"));
        }
        if ide.status.get() == RuntimeStatus::Debugging {
            text = format!("{text} · {}", ide.text("Stop to edit the program"));
        }
        text
    };
    view! {
        <footer class="statusbar">
            <span role="status">{text}</span>
            <span class="stage">
                {move || ide.text("Pre-alpha, partly usable · not a 1:1 copy of Thonny")}
                " " {env!("CARGO_PKG_VERSION")}
            </span>
        </footer>
    }
}
