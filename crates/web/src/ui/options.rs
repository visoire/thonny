//! The options dialog: every setting in one place, also in simple mode, which has no menu. Each
//! change applies at once.

use leptos::ev;
use leptos::prelude::*;
use thonny_app::{CommandId, Language, Theme, UiMode};

use crate::ide::Ide;

/// What can be switched on and off, in the order of the View menu.
const SWITCHES: [CommandId; 10] = [
    CommandId::ToggleFiles,
    CommandId::ToggleVariables,
    CommandId::ToggleOutline,
    CommandId::ToggleStack,
    CommandId::ToggleAssistant,
    CommandId::ToggleHeap,
    CommandId::ToggleInspector,
    CommandId::TogglePlotter,
    CommandId::ToggleNameHighlight,
    CommandId::ToggleLocalHighlight,
];

/// A modal `<dialog>`: the browser traps the focus in it and closes it on Escape.
#[component]
pub fn Options(ide: Ide) -> impl IntoView {
    let language = move |event: ev::Event| {
        let tag = event_target_value(&event);
        if let Some(language) = Language::ALL.into_iter().find(|language| language.tag() == tag) {
            ide.settings.update(|settings| settings.language = language);
        }
    };
    let mode = move |mode: UiMode, label: &'static str, command: CommandId| {
        view! {
            <label>
                <input
                    type="radio"
                    name="mode"
                    prop:checked=move || ide.settings.with(|settings| settings.mode == mode)
                    on:change=move |_| ide.execute(command)
                />
                {move || ide.text(label)}
            </label>
        }
    };
    let theme = move |theme: Theme, label: &'static str| {
        view! {
            <label>
                <input
                    type="radio"
                    name="theme"
                    prop:checked=move || ide.settings.with(|settings| settings.theme == theme)
                    on:change=move |_| ide.settings.update(|settings| settings.theme = theme)
                />
                {move || ide.text(label)}
            </label>
        }
    };
    let size = move |command: CommandId, face: &'static str| {
        view! {
            <button
                type="button"
                aria-label=move || ide.text(command.label())
                title=move || ide.text(command.label())
                on:click=move |_| ide.execute(command)
            >
                {face}
            </button>
        }
    };
    let switches = SWITCHES
        .into_iter()
        .map(|command| {
            view! {
                <label>
                    <input
                        type="checkbox"
                        prop:checked=move || ide.settings.with(|settings| settings.is_checked(command) == Some(true))
                        on:change=move |_| ide.execute(command)
                    />
                    {move || ide.text(command.label())}
                </label>
            }
        })
        .collect_view();
    view! {
        <dialog class="options" node_ref=ide.options aria-labelledby="options-title">
            <h2 id="options-title">{move || ide.text("Options")}</h2>
            <label class="row">
                {move || ide.text("Language")}
                <select
                    prop:value=move || ide.settings.with(|settings| settings.language.tag())
                    on:change=language
                >
                    {Language::ALL
                        .into_iter()
                        .map(|language| view! {
                            <option
                                value=language.tag()
                                selected=move || ide.settings.with(|settings| settings.language == language)
                            >
                                {language.name()}
                            </option>
                        })
                        .collect_view()}
                </select>
            </label>
            <fieldset>
                <legend>{move || ide.text("Mode")}</legend>
                {mode(UiMode::Simple, "Simple", CommandId::SimpleMode)}
                {mode(UiMode::Regular, "Regular", CommandId::RegularMode)}
            </fieldset>
            <fieldset>
                <legend>{move || ide.text("Theme")}</legend>
                {theme(Theme::System, "Auto")}
                {theme(Theme::Light, "Light")}
                {theme(Theme::Dark, "Dark")}
            </fieldset>
            <div class="row" role="group" aria-label=move || ide.text("Font size")>
                <span>{move || ide.text("Font size")}</span>
                {size(CommandId::DecreaseFont, "−")}
                <output>{move || ide.settings.with(|settings| settings.font_size)}</output>
                {size(CommandId::IncreaseFont, "+")}
            </div>
            <fieldset class="switches">
                <legend>{move || ide.text("View")}</legend>
                {switches}
            </fieldset>
            // Closes the dialog without any code.
            <form method="dialog">
                <button class="options-close">{move || ide.text("Close")}</button>
            </form>
        </dialog>
    }
}
