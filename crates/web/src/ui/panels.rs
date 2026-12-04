//! Variables, outline, stack and assistant.

use leptos::prelude::*;
use thonny_app::assist::explain;
use thonny_app::outline::outline;
use thonny_app::{Workspace, tr};
use thonny_protocol::{ExceptionInfo, Variable, Warning};

use super::inspect;
use crate::ide::Ide;

pub(super) fn table(ide: Ide, variables: Vec<Variable>) -> impl IntoView {
    view! {
        <table class="variables">
            <thead>
                <tr>
                    <th scope="col">{ide.text("Name")}</th>
                    <th scope="col">
                        {ide.text(if ide.settings.with(|settings| settings.show_heap) { "Value ID" } else { "Value" })}
                    </th>
                </tr>
            </thead>
            <tbody>
                {variables
                    .into_iter()
                    .map(|variable| {
                        let title = format!("{}: {}", ide.text("Type"), variable.value.type_name);
                        view! {
                            <tr title=title>
                                <th scope="row">{variable.name}</th>
                                <td>{inspect::value(ide, variable.value)}</td>
                            </tr>
                        }
                    })
                    .collect_view()}
            </tbody>
        </table>
    }
}

/// The globals: of the program being debugged, else as the last program left them.
#[component]
pub fn Variables(ide: Ide) -> impl IntoView {
    view! {
        <div class="panel-body">
            {move || {
                let debugged = ide.debug.with(|debug| {
                    debug.state.as_ref().and_then(|state| state.top()).map(|frame| frame.globals.clone())
                });
                let variables = debugged.unwrap_or_else(|| ide.globals.get());
                if variables.is_empty() {
                    view! { <p class="empty">{ide.text("No variables yet")}</p> }.into_any()
                } else {
                    table(ide, variables).into_any()
                }
            }}
        </div>
    }
}

/// One card per active call, each with its own local variables.
#[component]
pub fn Stack(ide: Ide) -> impl IntoView {
    view! {
        <div class="panel-body">
            {move || {
                let frames = ide.debug.with(|debug| debug.state.as_ref().map(|state| state.stack.clone()));
                match frames {
                    None => view! { <p class="empty">{ide.text("No call is active")}</p> }.into_any(),
                    Some(frames) => frames
                        .into_iter()
                        .rev()
                        .map(|frame| view! {
                            <div class="call">
                                <h3>
                                    <button on:click=move |_| ide.view_call(frame.id)>
                                        {frame.code_name} " · " {frame.filename} ":" {frame.focus.line}
                                    </button>
                                </h3>
                                {frame.locals.map(|locals| table(ide, locals))}
                            </div>
                        })
                        .collect_view()
                        .into_any(),
                }
            }}
        </div>
    }
}

/// The classes and functions of the file in the editor; choosing one goes there.
#[component]
pub fn Outline(ide: Ide) -> impl IntoView {
    let found = Memo::new(move |_| {
        let python = ide.filename.with(|name| name.ends_with(".py") || name.ends_with(".pyw"));
        if python { ide.code.with(|code| outline(code)) } else { Vec::new() }
    });
    view! {
        <div class="panel-body">
            {move || {
                let items = found.get();
                if items.is_empty() {
                    return view! { <p class="empty">{ide.text("No definitions yet")}</p> }.into_any();
                }
                view! {
                    <ul class="outline">
                        {items
                            .into_iter()
                            .map(|item| {
                                let line = item.line;
                                view! {
                                    <li style=format!("--depth: {}", item.depth)>
                                        <button on:click=move |_| ide.go_to(&ide.filename.get_untracked(), line)>
                                            <span class="kind">{if item.is_class { "class" } else { "def" }}</span>
                                            {item.name}
                                        </button>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                }
                    .into_any()
            }}
        </div>
    }
}

/// What may have caused the error, in the user's language.
fn hints(ide: Ide, error: &ExceptionInfo) -> AnyView {
    let files = ide.workspace.with_untracked(Workspace::sources);
    let found = explain(&error.type_name, &error.message, &files);
    if found.is_empty() {
        return view! { <p class="empty">{ide.text("There is no explanation for this error yet.")}</p> }.into_any();
    }
    view! {
        <ul class="hints">
            {found
                .into_iter()
                .map(|hint| {
                    let text = ide.text(hint.key);
                    view! { <li>{match hint.subject { Some(subject) => text.replace("{}", &subject), None => text }}</li> }
                })
                .collect_view()}
        </ul>
    }
    .into_any()
}

/// Whether there is a file to go to: an error at the shell's prompt names none.
pub(super) fn is_open(ide: Ide, name: &str) -> bool {
    ide.workspace.with(|files| files.files().iter().any(|file| file.name == name))
}

/// What reading the program found before it ran, with the line each is on.
fn warnings(ide: Ide, filename: &str, found: Vec<Warning>) -> AnyView {
    // The keys come from Python, so they are not `'static` as `Ide::text` wants them.
    let language = ide.settings.with(|settings| settings.language);
    let items = found
        .into_iter()
        .map(|warning| {
            let text = tr(language, &warning.key).to_owned();
            let text = match warning.subject {
                Some(subject) => text.replace("{}", &subject),
                None => text,
            };
            let (file, line) = (filename.to_owned(), warning.line);
            let shown = format!("{file}:{line}");
            view! {
                <li>
                    <button class="link" disabled=!is_open(ide, &file) on:click=move |_| ide.go_to(&file, line)>
                        {shown}
                    </button>
                    " "
                    {text}
                </li>
            }
        })
        .collect_view();
    view! {
        <div class="warning-report">
            <h3>{ide.text("Warnings")}</h3>
            <ul class="hints">{items}</ul>
        </div>
    }
    .into_any()
}

/// The error as Python reports it with hints about it, and the warnings.
#[component]
pub fn Assistant(ide: Ide) -> impl IntoView {
    view! {
        <div class="panel-body">
            {move || {
                let live = ide.debug.with(|debug| debug.state.as_ref().and_then(|state| state.exception.clone()));
                let failed = live.or_else(|| ide.exception.get());
                let warned = ide.warnings.get();
                if failed.is_none() && warned.is_none() {
                    return view! { <p class="empty">{ide.text("No errors")}</p> }.into_any();
                }
                let report = failed.map(|error| {
                        let advice = hints(ide, &error);
                        view! {
                            <div class="error-report">
                                <h3>{error.type_name}</h3>
                                <p>{error.message}</p>
                                {error.filename.zip(error.line).filter(|(file, _)| is_open(ide, file)).map(|(file, line)| {
                                    let shown = format!("{file}:{line}");
                                    view! {
                                        <p>
                                            <button class="link" on:click=move |_| ide.go_to(&file, line)>{shown}</button>
                                        </p>
                                    }
                                })}
                                {advice}
                            </div>
                        }
                        .into_any()
                });
                let warned = warned.map(|(filename, found)| warnings(ide, &filename, found));
                view! { {report} {warned} }.into_any()
            }}
        </div>
    }
}
