//! Variables, stack and assistant.

use leptos::prelude::*;
use thonny_protocol::Variable;

use crate::ide::Ide;

fn table(ide: Ide, variables: Vec<Variable>) -> impl IntoView {
    view! {
        <table class="variables">
            <thead>
                <tr>
                    <th scope="col">{ide.text("Name")}</th>
                    <th scope="col">{ide.text("Value")}</th>
                </tr>
            </thead>
            <tbody>
                {variables
                    .into_iter()
                    .map(|variable| view! {
                        <tr title=format!("{}: {}", ide.text("Type"), variable.value.type_name)>
                            <th scope="row">{variable.name}</th>
                            <td>{variable.value.repr}</td>
                        </tr>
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
                                <h3>{frame.code_name} " · " {frame.focus.line}</h3>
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

/// Shows the error as Python reports it. Explaining it is the job of `thonny-assist`, not built.
#[component]
pub fn Assistant(ide: Ide) -> impl IntoView {
    view! {
        <div class="panel-body">
            {move || {
                let live = ide.debug.with(|debug| debug.state.as_ref().and_then(|state| state.exception.clone()));
                match live.or_else(|| ide.exception.get()) {
                    None => view! { <p class="empty">{ide.text("No errors")}</p> }.into_any(),
                    Some(error) => view! {
                        <div class="error-report">
                            <h3>{error.type_name}</h3>
                            <p>{error.message}</p>
                            <p class="empty">{ide.text("Explanations of errors are not built yet.")}</p>
                        </div>
                    }
                    .into_any(),
                }
            }}
        </div>
    }
}
