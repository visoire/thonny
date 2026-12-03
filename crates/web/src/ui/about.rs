//! What this is, what it keeps, its licences and the keyboard shortcuts of this device.

use leptos::prelude::*;
use thonny_app::{CommandId, shortcuts};

use crate::ide::Ide;

/// A modal `<dialog>`: the browser traps the focus in it and closes it on Escape.
#[component]
pub fn About(ide: Ide) -> impl IntoView {
    let keys = move || {
        CommandId::ALL
            .iter()
            .filter(|command| command.is_implemented())
            .filter_map(|&command| {
                let chords: Vec<_> =
                    shortcuts(command, ide.platform).iter().map(|chord| chord.label(ide.platform)).collect();
                (!chords.is_empty()).then(|| {
                    view! {
                        <tr>
                            <th scope="row">{move || ide.text(command.label())}</th>
                            <td>{chords.into_iter().map(|chord| view! { <kbd>{chord}</kbd> }).collect_view()}</td>
                        </tr>
                    }
                })
            })
            .collect_view()
    };
    view! {
        <dialog class="about" node_ref=ide.about aria-labelledby="about-title">
            <h2 id="about-title">{move || ide.text("About Thonny Web")}</h2>
            <p>{env!("CARGO_PKG_VERSION")} " · " {move || ide.text("Pre-alpha, partly usable · not a 1:1 copy of Thonny")}</p>
            <p>{move || ide.text("An independent re-implementation, not made or endorsed by the Thonny project.")}</p>
            <p>{move || ide.text("Your files stay in this browser. Nothing is sent anywhere.")}</p>
            <p>
                {move || {
                    ide.text(
                        "Licence MIT or Apache-2.0. Parts are ported from Thonny (MIT). Python runs through Pyodide (MPL-2.0).",
                    )
                }}
            </p>
            // Followed only when clicked, in a new tab, so that the running program stays.
            <p>
                <a href="https://github.com/visoire/thonny" target="_blank" rel="noopener noreferrer">
                    {move || ide.text("Source code and licences")}
                </a>
            </p>
            <h3>{move || ide.text("Keyboard shortcuts")}</h3>
            <table>
                <tbody>{keys}</tbody>
            </table>
            // Closes the dialog without any code.
            <form method="dialog">
                <button class="about-close">{move || ide.text("Close")}</button>
            </form>
        </dialog>
    }
}
