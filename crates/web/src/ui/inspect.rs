//! The heap view and the object inspector.

use leptos::prelude::*;
use thonny_app::RuntimeStatus;
use thonny_app::inspector::format_id;
use thonny_protocol::{ObjectInfo, ValueInfo};

use super::panels;
use crate::ide::Ide;

/// A value in a table: in heap mode its id, else the value. With a panel to show it in, a button.
pub(super) fn value(ide: Ide, value: ValueInfo) -> AnyView {
    let (heap, inspector) = ide.settings.with(|settings| (settings.show_heap, settings.show_inspector));
    let shown = if heap { format_id(value.id) } else { value.repr };
    if !heap && !inspector {
        return shown.into_any();
    }
    let id = value.id;
    view! { <button class="value-link" on:click=move |_| ide.inspect(id)>{shown}</button> }.into_any()
}

/// Why there is nothing current to show, if so.
fn unavailable(ide: Ide) -> Option<&'static str> {
    if ide.debug.with(|debug| debug.in_past) {
        Some("Values of the past cannot be looked at.")
    } else if ide.status.get() == RuntimeStatus::Running || ide.waiting_input.get() {
        Some("Not while the program is running.")
    } else {
        None
    }
}

fn message(ide: Ide, key: &'static str) -> AnyView {
    view! { <p class="empty">{ide.text(key)}</p> }.into_any()
}

/// The values of the program's variables and of what was opened, by id.
#[component]
pub fn Heap(ide: Ide) -> impl IntoView {
    view! {
        <div class="panel-body">
            {move || {
                if let Some(key) = unavailable(ide) {
                    return message(ide, key);
                }
                let values = ide.heap.get().unwrap_or_default();
                view! {
                    <table class="variables">
                        <thead>
                            <tr>
                                <th scope="col">{ide.text("ID")}</th>
                                <th scope="col">{ide.text("Value")}</th>
                            </tr>
                        </thead>
                        <tbody>
                            {values
                                .into_iter()
                                .map(|value| {
                                    let id = value.id;
                                    view! {
                                        <tr title=format!("{}: {}", ide.text("Type"), value.type_name)>
                                            <th scope="row">
                                                <button class="value-link" on:click=move |_| ide.inspect(id)>
                                                    {format_id(id)}
                                                </button>
                                            </th>
                                            <td>{value.repr}</td>
                                        </tr>
                                    }
                                })
                                .collect_view()}
                        </tbody>
                    </table>
                }
                    .into_any()
            }}
        </div>
    }
}

#[component]
pub fn Inspector(ide: Ide) -> impl IntoView {
    view! {
        <div class="inspector-bar">
            <button
                aria-label=move || ide.text("Previous object")
                title=move || ide.text("Previous object")
                disabled=move || !ide.inspected.with(|view| view.history.can_back())
                on:click=move |_| ide.inspect_back()
            >
                "‹"
            </button>
            <button
                aria-label=move || ide.text("Next object")
                title=move || ide.text("Next object")
                disabled=move || !ide.inspected.with(|view| view.history.can_forward())
                on:click=move |_| ide.inspect_forward()
            >
                "›"
            </button>
            <span class="inspector-title">
                {move || {
                    ide.inspected.with(|view| {
                        let id = view.history.current()?;
                        let kind = view.object.as_ref().map(|object| object.full_type_name.clone());
                        Some(format!("{} @ {}", kind.unwrap_or_default(), format_id(id)))
                    })
                }}
            </span>
        </div>
        <div class="segments inspector-tabs" role="tablist">
            {tab(ide, "Data", false)}
            {tab(ide, "Attributes", true)}
        </div>
        <div class="panel-body">
            {move || {
                if let Some(key) = unavailable(ide) {
                    return message(ide, key);
                }
                let view = ide.inspected.get();
                if view.history.current().is_none() {
                    return message(ide, "Choose a value in Variables to look at it.");
                }
                match view.object {
                    _ if view.missing => message(ide, "No variable leads to this object any more."),
                    None => ().into_any(),
                    Some(object) if view.attributes => attributes(ide, object),
                    Some(object) => content(ide, object),
                }
            }}
        </div>
    }
}

fn tab(ide: Ide, title: &'static str, attributes: bool) -> impl IntoView {
    view! {
        <button
            role="tab"
            aria-selected=move || (ide.inspected.with(|view| view.attributes) == attributes).to_string()
            on:click=move |_| ide.show_attributes(attributes)
        >
            {move || ide.text(title)}
        </button>
    }
}

fn attributes(ide: Ide, object: ObjectInfo) -> AnyView {
    // Absent until Python has answered the question that includes them.
    match object.attributes {
        None => ().into_any(),
        Some(found) => panels::table(ide, found).into_any(),
    }
}

/// The line under a list or text that says how long it is, and whether all of it is there.
fn length(ide: Ide, key: &'static str, count: Option<u64>, shown: usize) -> Option<impl IntoView> {
    let count = count?;
    let cut = (shown as u64) < count;
    Some(view! {
        <p class="inspector-note">
            {ide.text(key).replace("{}", &count.to_string())}
            {cut.then(|| format!(" — {}", ide.text("Only the beginning is shown.")))}
        </p>
    })
}

fn content(ide: Ide, object: ObjectInfo) -> AnyView {
    let heap = ide.settings.with(|settings| settings.show_heap);
    if let Some(elements) = object.elements {
        let shown = elements.len();
        let indexed = object.indexed;
        return view! {
            <table class="variables">
                <thead>
                    <tr>
                        {indexed.then(|| view! { <th scope="col">{ide.text("Index")}</th> })}
                        <th scope="col">{ide.text(if heap { "Value ID" } else { "Value" })}</th>
                    </tr>
                </thead>
                <tbody>
                    {elements
                        .into_iter()
                        .enumerate()
                        .map(|(index, element)| view! {
                            <tr>
                                {indexed.then(|| view! { <th scope="row">{index}</th> })}
                                <td>{value_button(ide, element)}</td>
                            </tr>
                        })
                        .collect_view()}
                </tbody>
            </table>
            {length(ide, "Items: {}", object.count, shown)}
        }
        .into_any();
    }
    if let Some(entries) = object.entries {
        let shown = entries.len();
        return view! {
            <table class="variables">
                <thead>
                    <tr>
                        <th scope="col">{ide.text("Key")}</th>
                        <th scope="col">{ide.text(if heap { "Value ID" } else { "Value" })}</th>
                    </tr>
                </thead>
                <tbody>
                    {entries
                        .into_iter()
                        .map(|(key, item)| view! {
                            <tr>
                                <th scope="row">{value_button(ide, key)}</th>
                                <td>{value_button(ide, item)}</td>
                            </tr>
                        })
                        .collect_view()}
                </tbody>
            </table>
            {length(ide, "Items: {}", object.count, shown)}
        }
        .into_any();
    }
    if let Some(source) = object.source {
        return view! { <pre class="inspector-text">{source}</pre> }.into_any();
    }
    if let Some(text) = object.text {
        let shown = text.chars().count();
        let read = object.read.map(|read| ide.text("Read so far: {} characters").replace("{}", &read.to_string()));
        return view! {
            <pre class="inspector-text">{text}</pre>
            {read.map(|line| view! { <p class="inspector-note">{line}</p> })}
            {length(ide, "Length: {}", object.count, shown)}
        }
        .into_any();
    }
    view! {
        <pre class="inspector-text">{object.value.repr}</pre>
        <dl class="inspector-details">
            {object
                .details
                .into_iter()
                .map(|(label, text)| {
                    let label = match label.as_str() {
                        "ratio" => ide.text("As a fraction"),
                        "exact" => ide.text("Exact value"),
                        _ => label,
                    };
                    view! {
                        <dt>{label}</dt>
                        <dd>{text}</dd>
                    }
                })
                .collect_view()}
        </dl>
    }
    .into_any()
}

/// Inside the inspector every value leads on, also without heap mode.
fn value_button(ide: Ide, item: ValueInfo) -> AnyView {
    let heap = ide.settings.with(|settings| settings.show_heap);
    let id = item.id;
    let shown = if heap { format_id(id) } else { item.repr };
    view! { <button class="value-link" on:click=move |_| ide.inspect(id)>{shown}</button> }.into_any()
}
