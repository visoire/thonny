//! Where the contents of files that are not text are kept: the browser's origin private file system
//! (OPFS), or IndexedDB where a page cannot write that, as in older Safari. The texts of the other
//! files are not here: they stay in `localStorage`, which can still be written while the page is
//! being closed.
//!
//! OPFS is reached through `Reflect`, as web-sys has its writing side only as an unstable feature.

use std::collections::BTreeSet;

use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
use leptos::prelude::window;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{IdbDatabase, IdbObjectStore, IdbRequest, IdbTransactionMode};

const FOLDER: &str = "thonny-blobs";
/// The IndexedDB database and its one store.
const DATABASE: &str = "thonny-blobs";
const STORE: &str = "blobs";

/// Keeps `data` under `key`. `false` when the browser has no room or no place for it.
pub async fn put(key: &str, data: &[u8]) -> bool {
    write(key, data).await.is_ok() || put_in_database(key, data).await.is_ok()
}

pub async fn get(key: &str) -> Option<Vec<u8>> {
    // First: where it is there, OPFS could not be written and may hold an empty file.
    if let Ok(value) = ask(IdbTransactionMode::Readonly, |store| store.get(&key.into())).await
        && !value.is_undefined()
    {
        return Some(Uint8Array::new(&value).to_vec());
    }
    let folder = folder().await.ok()?;
    let handle = call(&folder, "getFileHandle", &[key.into()]).await.ok()?;
    let file = call(&handle, "getFile", &[]).await.ok()?;
    let buffer = call(&file, "arrayBuffer", &[]).await.ok()?;
    Some(Uint8Array::new(&buffer).to_vec())
}

pub async fn remove(key: &str) {
    let _ = ask(IdbTransactionMode::Readwrite, |store| store.delete(&key.into())).await;
    if let Ok(folder) = folder().await {
        // Fails when there is no such file, which is what is wanted.
        let _ = call(&folder, "removeEntry", &[key.into()]).await;
    }
}

/// Removes every content that no key of `wanted` names.
pub async fn keep_only(wanted: &BTreeSet<String>) {
    let mut unwanted = stored_names().await;
    if let Ok(keys) = ask(IdbTransactionMode::Readonly, IdbObjectStore::get_all_keys).await {
        unwanted.extend(Array::from(&keys).iter().filter_map(|key| key.as_string()));
    }
    for key in unwanted.iter().filter(|key| !wanted.contains(*key)) {
        remove(key).await;
    }
}

/// The names in the folder; none where the browser cannot list them.
async fn stored_names() -> Vec<String> {
    let mut names = Vec::new();
    let Ok(folder) = folder().await else { return names };
    let Ok(iterator) = method(&folder, "keys").and_then(|keys| keys.call0(&folder)) else { return names };
    while let Ok(step) = call(&iterator, "next", &[]).await {
        if Reflect::get(&step, &"done".into()).map_or(true, |done| done.is_truthy()) {
            break;
        }
        names.extend(Reflect::get(&step, &"value".into()).ok().and_then(|name| name.as_string()));
    }
    names
}

async fn write(key: &str, data: &[u8]) -> Result<(), JsValue> {
    let options = Object::new();
    Reflect::set(&options, &"create".into(), &true.into())?;
    let handle = call(&folder().await?, "getFileHandle", &[key.into(), options.into()]).await?;
    let stream = call(&handle, "createWritable", &[]).await?;
    call(&stream, "write", &[Uint8Array::from(data).into()]).await?;
    call(&stream, "close", &[]).await?;
    Ok(())
}

async fn folder() -> Result<JsValue, JsValue> {
    let storage = Reflect::get(&window().navigator(), &"storage".into())?;
    let root = call(&storage, "getDirectory", &[]).await?;
    let options = Object::new();
    Reflect::set(&options, &"create".into(), &true.into())?;
    call(&root, "getDirectoryHandle", &[FOLDER.into(), options.into()]).await
}

async fn put_in_database(key: &str, data: &[u8]) -> Result<(), JsValue> {
    let value = Uint8Array::from(data);
    ask(IdbTransactionMode::Readwrite, |store| store.put_with_key(&value, &key.into())).await?;
    Ok(())
}

/// One request to the database, answered once its transaction is complete.
async fn ask(
    mode: IdbTransactionMode,
    request: impl FnOnce(&IdbObjectStore) -> Result<IdbRequest, JsValue>,
) -> Result<JsValue, JsValue> {
    let database = database().await?;
    let transaction = database.transaction_with_str_and_mode(STORE, mode)?;
    let request = request(&transaction.object_store(STORE)?)?;
    // Only a complete transaction has written; a full disk aborts it.
    let complete = Promise::new(&mut |resolve, reject| {
        transaction.set_oncomplete(Some(&resolve));
        transaction.set_onerror(Some(&reject));
        transaction.set_onabort(Some(&reject));
    });
    let outcome = JsFuture::from(complete).await;
    database.close();
    outcome?;
    request.result()
}

async fn database() -> Result<IdbDatabase, JsValue> {
    let factory = window().indexed_db()?.ok_or(JsValue::NULL)?;
    let request = factory.open_with_u32(DATABASE, 1)?;
    let opening = request.clone();
    // Called the first time only, to make the store.
    let upgrade = Closure::once_into_js(move || {
        if let Ok(database) = opening.result().and_then(|result| result.dyn_into::<IdbDatabase>()) {
            let _ = database.create_object_store(STORE);
        }
    });
    request.set_onupgradeneeded(Some(upgrade.unchecked_ref()));
    let opened = Promise::new(&mut |resolve, reject| {
        request.set_onsuccess(Some(&resolve));
        request.set_onerror(Some(&reject));
    });
    JsFuture::from(opened).await?;
    request.result()?.dyn_into()
}

fn method(of: &JsValue, name: &str) -> Result<Function, JsValue> {
    Reflect::get(of, &name.into())?.dyn_into()
}

/// Calls a method and waits for its promise. An error where the browser has no such method.
async fn call(of: &JsValue, name: &str, arguments: &[JsValue]) -> Result<JsValue, JsValue> {
    let list = Array::new();
    for argument in arguments {
        list.push(argument);
    }
    let result = method(of, name)?.apply(of, &list)?;
    JsFuture::from(Promise::resolve(&result)).await
}
