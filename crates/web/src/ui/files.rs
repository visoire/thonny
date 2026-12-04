//! The Files panel, which shows the open files in their folders, and what the editor shows for a
//! file that is not text.

use leptos::prelude::*;
use thonny_app::call_view::Viewed;
use thonny_app::{CommandId, tr};

use crate::ide::Ide;

/// A file as the tree shows it: identity, whole name and, if it is not text, its size.
type Row = (u64, String, Option<usize>);

#[component]
pub fn Files(ide: Ide) -> impl IntoView {
    let rows = Memo::new(move |_| {
        ide.workspace.with(|open| {
            open.files().iter().map(|file| (file.id, file.name.clone(), file.binary_size())).collect::<Vec<Row>>()
        })
    });
    let action = move |command: CommandId, label: &'static str| {
        view! {
            <button
                class=format!("files-{}", command.name())
                disabled=move || !command.is_enabled(ide.command_status())
                on:click=move |_| ide.execute(command)
            >
                {move || ide.text(label)}
            </button>
        }
    };
    view! {
        <div class="panel-body files-panel">
            // They act on the file that is on screen, which the tree marks.
            <div class="files-actions">
                {action(CommandId::NewFile, "New")}
                {action(CommandId::OpenFile, "Open…")}
                {action(CommandId::RenameFile, "Rename…")}
                {action(CommandId::SaveFile, "Download")}
                {action(CommandId::CloseFile, "Delete")}
                {action(CommandId::DownloadAll, "Download all files (ZIP)")}
            </div>
            {move || {
                let mut rows = rows.get();
                rows.sort_by_key(|row| row.1.to_lowercase());
                tree(ide, &rows, 0)
            }}
            <p class="hint">
                {move || ide.text("To make a folder, give a file a name with /, for example data/values.csv.")}
            </p>
        </div>
    }
}

/// One folder's list: its folders first, then its files. `skip` is the length of the folder's path
/// in every name.
fn tree(ide: Ide, rows: &[Row], skip: usize) -> AnyView {
    let mut folders: Vec<(String, Vec<Row>)> = Vec::new();
    let mut files = Vec::new();
    for row in rows {
        match row.1[skip..].split_once('/') {
            Some((folder, _)) => match folders.iter_mut().find(|(name, _)| name == folder) {
                Some((_, inside)) => inside.push(row.clone()),
                None => folders.push((folder.to_owned(), vec![row.clone()])),
            },
            None => files.push(row.clone()),
        }
    }
    let folders = folders
        .into_iter()
        .map(|(name, inside)| {
            let deeper = skip + name.len() + 1;
            view! {
                <li>
                    <span class="folder-name">{name}"/"</span>
                    {tree(ide, &inside, deeper)}
                </li>
            }
        })
        .collect_view();
    let files = files
        .into_iter()
        .map(|(id, name, size)| {
            let chosen = move || ide.active_file.get() == id;
            view! {
                <li>
                    <button
                        class="tree-file"
                        title=name.clone()
                        aria-current=move || chosen().to_string()
                        on:click=move |_| {
                            ide.select_file(id);
                            ide.viewed.set(Viewed::Program);
                        }
                    >
                        <span>{name[skip..].to_owned()}</span>
                        {size.map(|size| view! { <span class="size">{move || bytes(ide, size)}</span> })}
                    </button>
                </li>
            }
        })
        .collect_view();
    view! { <ul class="tree">{folders}{files}</ul> }.into_any()
}

fn bytes(ide: Ide, size: usize) -> String {
    let language = ide.settings.with(|settings| settings.language);
    tr(language, "{} bytes").replace("{}", &size.to_string())
}

/// In place of the editor: there is nothing to type into.
#[component]
pub fn BinaryFile(ide: Ide) -> impl IntoView {
    let lost = move || ide.workspace.with(|open| open.active().data.is_none());
    view! {
        <div class="binary-file">
            <p class="binary-name">{move || ide.filename.get()}</p>
            <p>{move || ide.workspace.with(|open| open.active().binary_size()).map(|size| bytes(ide, size))}</p>
            <p>
                {move || ide.text(if lost() {
                    "The content of this file is no longer in this browser. Delete it or open it again."
                } else {
                    "This file is not text. Programs can read it, and you can download it."
                })}
            </p>
            <button disabled=lost on:click=move |_| ide.execute(CommandId::SaveFile)>
                {move || ide.text("Download")}
            </button>
        </div>
    }
}
