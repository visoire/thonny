//! The bars: title with menus, tool buttons, the tablet's symbol row and the status line.

use leptos::ev;
use leptos::prelude::*;
use thonny_app::editing::SYMBOL_BAR;
use thonny_app::menu::{LANGUAGE_MENU, MENUS, Menu, MenuItem, toolbar};
use thonny_app::{CommandId, Language, RuntimeStatus, Theme, UiMode, shortcuts};
use wasm_bindgen::JsCast;

use super::icons;
use crate::ide::{Focus, Ide};

/// The command's name, saying so when the feature is only planned.
fn label(ide: Ide, command: CommandId) -> String {
    if command.is_implemented() {
        ide.text(command.label())
    } else {
        format!("{} ({})", ide.text(command.label()), ide.text("Planned, not built yet"))
    }
}

fn shortcut(ide: Ide, command: CommandId) -> Option<String> {
    shortcuts(command, ide.platform).first().map(|chord| chord.label(ide.platform))
}

fn tooltip(ide: Ide, command: CommandId) -> String {
    let name = label(ide, command);
    match shortcut(ide, command) {
        Some(keys) => format!("{name}  {keys}"),
        None => name,
    }
}

fn theme_key(theme: Theme) -> &'static str {
    match theme {
        Theme::System => "Auto",
        Theme::Light => "Light",
        Theme::Dark => "Dark",
    }
}

/// Which menu is open, by title.
type OpenMenu = RwSignal<Option<&'static str>>;

#[component]
pub fn Toolbar(ide: Ide) -> impl IntoView {
    let mode = Memo::new(move |_| ide.settings.with(|settings| settings.mode));
    let theme = Memo::new(move |_| ide.settings.with(|settings| settings.theme));
    let language = Memo::new(move |_| ide.settings.with(|settings| settings.language));
    let open: OpenMenu = RwSignal::new(None);

    let menubar = move || {
        (mode.get() == UiMode::Regular).then(|| {
            view! {
                <nav class="menubar">
                    {MENUS
                        .iter()
                        .map(|menu| {
                            let name = move || ide.text(menu.title);
                            dropdown(ide, menu, open, "menu", name, view! { {name} }.into_any())
                        })
                        .collect_view()}
                </nav>
            }
        })
    };
    let theme_label = move || format!("{}: {}", ide.text("Theme"), ide.text(theme_key(theme.get())));
    let language_face = view! {
        {icons::draw(icons::GLOBE)}
        <span class="top-label">{move || language.get().name()}</span>
    }
    .into_any();

    view! {
        <header class="top" on:keydown=move |event: ev::KeyboardEvent| if event.key() == "Escape" { open.set(None) }>
            <div class="titlebar">
                <img class="logo" src="icons/icon.svg" alt="" width="22" height="22"/>
                <span class="brand">"Thonny"</span>
                <span class="badge">"pre-alpha"</span>
                {menubar}
                <span class="spacer"></span>
                {move || (mode.get() == UiMode::Simple).then(|| view! {
                    <button
                        class="top-button mode-switch"
                        title=move || ide.text(CommandId::RegularMode.label())
                        on:click=move |_| ide.execute(CommandId::RegularMode)
                    >
                        {icons::draw(icons::LAYOUT)}
                        <span class="top-label">{move || ide.text(CommandId::RegularMode.label())}</span>
                    </button>
                })}
                <button
                    class="top-button options-open"
                    title=move || ide.text(CommandId::Options.label())
                    aria-label=move || ide.text(CommandId::Options.label())
                    on:click=move |_| ide.execute(CommandId::Options)
                >
                    {icons::draw(icons::SLIDERS)}
                </button>
                <button
                    class="top-button about-open"
                    title=move || ide.text(CommandId::About.label())
                    aria-label=move || ide.text(CommandId::About.label())
                    on:click=move |_| ide.execute(CommandId::About)
                >
                    {icons::draw(icons::HELP)}
                </button>
                <button
                    class="top-button theme-toggle"
                    title=theme_label
                    aria-label=theme_label
                    on:click=move |_| ide.execute(CommandId::CycleTheme)
                >
                    {move || icons::draw(icons::theme(theme.get()))}
                </button>
                {dropdown(
                    ide,
                    &LANGUAGE_MENU,
                    open,
                    "menu align-right language-menu",
                    move || format!("{}: {}", ide.text("Language"), language.get().name()),
                    language_face,
                )}
            </div>
            <div
                class="toolbar"
                class:simple=move || mode.get() == UiMode::Simple
                role="toolbar"
                aria-label=move || ide.text("Toolbar")
            >
                {move || {
                    toolbar(mode.get())
                        .iter()
                        .map(|group| view! {
                            <div class="tool-group" role="group" aria-label=move || ide.text(group.title)>
                                <div class="tool-row">
                                    {group.commands.iter().map(|&command| tool(ide, command)).collect_view()}
                                </div>
                                <span class="group-label" aria-hidden="true">{move || ide.text(group.title)}</span>
                            </div>
                        })
                        .collect_view()
                }}
            </div>
            {move || open.get().map(|_| view! { <div class="menu-scrim" on:click=move |_| open.set(None)></div> })}
        </header>
    }
}

fn tool(ide: Ide, command: CommandId) -> impl IntoView {
    view! {
        <button
            class=format!("tool tool-{}", command.name())
            title=move || tooltip(ide, command)
            disabled=move || !command.is_enabled(ide.command_status())
            on:click=move |_| ide.execute(command)
        >
            {icons::draw(icons::command(command))}
            <span class="caption">{move || ide.text(command.caption())}</span>
        </button>
    }
}

fn dropdown(
    ide: Ide,
    menu: &'static Menu,
    open: OpenMenu,
    class: &'static str,
    name: impl Fn() -> String + Copy + Send + Sync + 'static,
    face: AnyView,
) -> impl IntoView {
    let is_open = move || open.get() == Some(menu.title);
    view! {
        <div class=class>
            <button
                class="menu-button"
                aria-haspopup="true"
                aria-expanded=move || is_open().to_string()
                aria-label=name
                on:click=move |_| {
                    let next = (open.get_untracked() != Some(menu.title)).then_some(menu.title);
                    open.set(next);
                }
            >
                {face}
            </button>
            {move || is_open().then(|| view! {
                <div class="menu-items">
                    {menu.items.iter().map(|&item| entries(ide, item, open)).collect_view()}
                </div>
            })}
        </div>
    }
}

/// One line of a menu: a mark when chosen, the text, and the shortcut at the end.
fn entry(
    checked: impl Fn() -> Option<bool> + Copy + Send + Sync + 'static,
    text: impl Fn() -> String + Send + Sync + 'static,
    keys: Option<String>,
    disabled: impl Fn() -> bool + Send + Sync + 'static,
    open: OpenMenu,
    chosen: impl Fn() + 'static,
) -> impl IntoView {
    view! {
        <button
            class="menu-item"
            aria-pressed=move || checked().map(|on| on.to_string())
            disabled=disabled
            on:click=move |_| {
                open.set(None);
                chosen();
            }
        >
            <span class="check">{move || (checked() == Some(true)).then(|| icons::draw(icons::CHECK))}</span>
            <span class="label">{text}</span>
            {keys.map(|keys| view! { <kbd>{keys}</kbd> })}
        </button>
    }
}

fn entries(ide: Ide, item: MenuItem, open: OpenMenu) -> AnyView {
    match item {
        MenuItem::Separator => view! { <hr/> }.into_any(),
        MenuItem::Command(command) => entry(
            move || ide.settings.with(|settings| settings.is_checked(command)),
            move || label(ide, command),
            shortcut(ide, command),
            move || !command.is_enabled(ide.command_status()),
            open,
            move || ide.execute(command),
        )
        .into_any(),
        MenuItem::Themes => [Theme::System, Theme::Light, Theme::Dark]
            .into_iter()
            .map(|theme| {
                entry(
                    move || Some(ide.settings.with(|settings| settings.theme == theme)),
                    move || format!("{}: {}", ide.text("Theme"), ide.text(theme_key(theme))),
                    None,
                    || false,
                    open,
                    move || ide.settings.update(|settings| settings.theme = theme),
                )
            })
            .collect_view()
            .into_any(),
        MenuItem::Languages => Language::ALL
            .into_iter()
            .map(|language| {
                entry(
                    move || Some(ide.settings.with(|settings| settings.language == language)),
                    move || language.name().to_owned(),
                    None,
                    || false,
                    open,
                    move || ide.settings.update(|settings| settings.language = language),
                )
            })
            .collect_view()
            .into_any(),
    }
}

/// Characters that are hard to reach on a tablet's on-screen keyboard.
#[component]
pub fn SymbolBar(ide: Ide) -> impl IntoView {
    // Off whenever the field it would type into cannot take text.
    let cannot_type = move || match ide.focus.get() {
        Focus::Editor => ide.status.get() == RuntimeStatus::Debugging || ide.binary.get(),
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
                aria-label=move || ide.text("Hide keyboard")
                title=move || ide.text("Hide keyboard")
                on:pointerdown=|event| event.prevent_default()
                on:click=|_| {
                    if let Some(active) = document().active_element()
                        && let Ok(active) = active.dyn_into::<web_sys::HtmlElement>()
                    {
                        let _ = active.blur();
                    }
                }
            >
                {icons::draw(icons::HIDE_KEYBOARD)}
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
    let state = move || match ide.status.get() {
        RuntimeStatus::Idle => "state good",
        RuntimeStatus::Unavailable => "state bad",
        _ => "state busy",
    };
    // Refused by the browser, or held back until the user decides between two tabs' files.
    let unsaved = move || ide.not_stored.get() || ide.changed_elsewhere.get();
    view! {
        <footer class="statusbar">
            <span class=state>
                <span class="dot" aria-hidden="true"></span>
                <span role="status">{text}</span>
            </span>
            <span class="stage">
                {move || ide.text("Pre-alpha, partly usable · not a 1:1 copy of Thonny")}
                " " {env!("CARGO_PKG_VERSION")}
            </span>
            <span class=move || if unsaved() { "saved bad" } else { "saved good" }>
                <span class="dot" aria-hidden="true"></span>
                {move || ide.text(if unsaved() { "Not saved" } else { "Saved in this browser" })}
            </span>
        </footer>
    }
}
